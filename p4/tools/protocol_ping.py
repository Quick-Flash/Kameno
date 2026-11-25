#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Minimal Supren protocol client: Hello + GetAllTelemetry over a serial
port (USB CDC-ACM) or TCP, to check a device's protocol link.

    protocol_ping.py /dev/ttyACM0          # USB (needs pyserial)
    protocol_ping.py tcp:192.168.1.50      # Wi-Fi, port 5155
    protocol_ping.py /dev/ttyACM0 ls /PHOTOS   # also list an SD directory
    protocol_ping.py /dev/ttyACM0 settings     # schema + values (GUI load path)
    protocol_ping.py /dev/ttyACM0 settings slide_seconds=12   # Set, Sync, re-read

Frame: COBS([msg_type, seq, len_lo, len_hi, payload..., crc16_le]) + 0x00,
CRC-16/CCITT-FALSE; payloads are postcard (varint integers).
"""
import socket
import sys
import time

HELLO_REQ, HELLO_RESP = 0x01, 0x02
GET_ALL_TELEMETRY_REQ, VALUE_CHUNK, GET_ALL_DONE, ERROR = 0x71, 0x72, 0x73, 0xFF
FILE_LIST_REQ, FILE_ENTRY, FILE_LIST_DONE = 0xB0, 0xB1, 0xB2
GET_SCHEMA_REQ, ENTITY_INFO, SCHEMA_DONE, GROUP_INFO = 0x10, 0x11, 0x12, 0x13
SET_REQ, SET_RESP, SYNC_REQ, SYNC_RESP = 0x40, 0x41, 0x90, 0x91
GET_ALL_SETTINGS_REQ, GET_ALL_INSTANCES_REQ, INSTANCE_CONTEXT = 0x70, 0x76, 0x77
FLAG_UTF8 = 0x01
TELEMETRY_NAMES = {0x8001: "uptime_ms", 0x8002: "frames", 0x8005: "cpu0_load_x10", 0x8006: "cpu1_load_x10"}


def crc16(data):
    crc = 0xFFFF
    for b in data:
        crc ^= b << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) if crc & 0x8000 else (crc << 1)
            crc &= 0xFFFF
    return crc


def cobs_encode(data):
    out, block = bytearray(), bytearray()
    for b in data:
        if b == 0:
            out += bytes([len(block) + 1]) + block
            block = bytearray()
        else:
            block.append(b)
            if len(block) == 254:
                out += bytes([255]) + block
                block = bytearray()
    out += bytes([len(block) + 1]) + block
    return bytes(out)


def cobs_decode(data):
    out, i = bytearray(), 0
    while i < len(data):
        code = data[i]
        out += data[i + 1:i + code]
        i += code
        if code != 0xFF and i < len(data):
            out.append(0)
    return bytes(out)


def frame(msg_type, seq, payload=b""):
    body = bytes([msg_type, seq, len(payload) & 0xFF, len(payload) >> 8]) + payload
    return cobs_encode(body + crc16(body).to_bytes(2, "little")) + b"\x00"


def parse(raw):
    data = cobs_decode(raw)
    body, crc = data[:-2], int.from_bytes(data[-2:], "little")
    if crc16(body) != crc:
        raise ValueError("bad CRC")
    return body[0], body[1], body[4:4 + (body[2] | body[3] << 8)]


def encode_varint(value):
    out = bytearray()
    while True:
        b = value & 0x7F
        value >>= 7
        out.append(b | (0x80 if value else 0))
        if not value:
            return bytes(out)


def list_dir(link, path):
    start = 0
    while True:
        p = path.encode()
        link.send(frame(FILE_LIST_REQ, 3, encode_varint(len(p)) + p + encode_varint(start)))
        while True:
            t, seq, payload = link.recv_frame()
            if t == FILE_ENTRY:
                i = 0
                index, i = varint(payload, i)
                is_dir = payload[i] != 0
                i += 1
                size, i = varint(payload, i)
                n, i = varint(payload, i)
                name = payload[i:i + n].decode(errors="replace")
                print(f"  {name}{'/' if is_dir else ''}  {'' if is_dir else size}")
            elif t == FILE_LIST_DONE:
                i = 0
                total, i = varint(payload, i)
                has_more = payload[i] != 0
                i += 1
                nxt, i = varint(payload, i)
                break
            elif t == ERROR:
                sys.exit(f"device error: {payload.hex()}")
        if not has_more:
            return
        start = nxt


def varint(buf, i):
    value, shift = 0, 0
    while True:
        b = buf[i]
        i += 1
        value |= (b & 0x7F) << shift
        shift += 7
        if not b & 0x80:
            return value, i


def stream(link, msg_type, seq, done):
    """Send a request and collect its frames up to `done`."""
    link.send(frame(msg_type, seq))
    frames = []
    while True:
        t, _, payload = link.recv_frame()
        if t == ERROR:
            sys.exit(f"device error on 0x{msg_type:02x}: {payload.hex()}")
        frames.append((t, payload))
        if t == done:
            return frames


def value_items(payload):
    i = 0
    while i < len(payload):
        ident, i = varint(payload, i)
        n, i = varint(payload, i)
        yield ident, payload[i:i + n]
        i += n


def show(entity, raw):
    if entity["flags"] & FLAG_UTF8:
        return raw.split(b"\0")[0].decode(errors="replace")
    return str(int.from_bytes(raw, "little"))


def settings(link, assignments):
    """The GUI's load sequence (schema, values, instances), then optional Sets."""
    groups, entities = {}, {}
    for t, p in stream(link, GET_SCHEMA_REQ, 10, SCHEMA_DONE):
        if t == GROUP_INFO:
            n, i = varint(p, 1)
            groups[p[0]] = p[i:i + n].decode()
        elif t == ENTITY_INFO:
            ident, i = varint(p, 0)
            flags, group = p[i], p[i + 1]
            _, i = varint(p, i + 2)  # field_offset
            i += 16  # constraints
            n, i = varint(p, i)
            entities[ident] = {"name": p[i:i + n].decode(), "flags": flags, "group": group}
    values = {}
    for t, p in stream(link, GET_ALL_SETTINGS_REQ, 11, GET_ALL_DONE):
        if t == VALUE_CHUNK:
            values.update(value_items(p))
    instances = 0
    for t, p in stream(link, GET_ALL_INSTANCES_REQ, 12, GET_ALL_DONE):
        instances += t == INSTANCE_CONTEXT
    print(f"Settings: {len(entities)} entities in {len(groups)} groups, "
          f"{len(values)} values, {instances} instance blocks")
    by_name = {e["name"]: (ident, e) for ident, e in entities.items()}
    for ident, e in sorted(entities.items()):
        if ident in values:
            print(f"  {groups.get(e['group'], e['group'])}.{e['name']} = {show(e, values[ident])}")
    if not assignments:
        return
    for seq, item in enumerate(assignments, 20):
        name, text = item.split("=", 1)
        if name not in by_name:
            sys.exit(f"no setting named {name}")
        ident, e = by_name[name]
        width = len(values[ident])
        raw = int(text).to_bytes(width, "little")
        link.send(frame(SET_REQ, seq & 0xFF, encode_varint(ident) + encode_varint(len(raw)) + raw))
        t, _, p = link.recv_frame()
        if t != SET_RESP:
            sys.exit(f"Set {name} failed: 0x{t:02x} {p.hex()}")
    link.send(frame(SYNC_REQ, 40))
    t, _, p = link.recv_frame(timeout=10)
    if t != SYNC_RESP:
        sys.exit(f"Sync failed: 0x{t:02x} {p.hex()}")
    print(f"Synced (queue {p[0]})")
    after = {}
    for t, p in stream(link, GET_ALL_SETTINGS_REQ, 41, GET_ALL_DONE):
        if t == VALUE_CHUNK:
            after.update(value_items(p))
    for item in assignments:
        name, text = item.split("=", 1)
        ident, e = by_name[name]
        got = show(e, after[ident])
        print(f"  {name} = {got}{'' if got == text else '  (MISMATCH, wanted ' + text + ')'}")


class Link:
    def __init__(self, target):
        if target.startswith("tcp:"):
            host = target[4:]
            port = 5155
            if ":" in host:
                host, port = host.rsplit(":", 1)
            self.sock = socket.create_connection((host, int(port)), timeout=3)
            self.ser = None
        else:
            import serial  # pyserial
            self.ser = serial.Serial(target, 115200, timeout=0.2)
            self.sock = None
        self.buf = bytearray()

    def send(self, data):
        (self.sock.sendall if self.sock else self.ser.write)(data)

    def recv_frame(self, timeout=3.0):
        end = time.time() + timeout
        while time.time() < end:
            if 0 in self.buf:
                i = self.buf.index(0)
                raw, self.buf = bytes(self.buf[:i]), self.buf[i + 1:]
                if raw:
                    return parse(raw)
                continue
            try:
                chunk = self.sock.recv(512) if self.sock else self.ser.read(512)
            except socket.timeout:
                chunk = b""
            self.buf += chunk
        raise TimeoutError("no response")


def main():
    link = Link(sys.argv[1] if len(sys.argv) > 1 else "/dev/ttyACM0")
    link.send(frame(HELLO_REQ, 1))
    t, seq, payload = link.recv_frame()
    if t != HELLO_RESP:
        sys.exit(f"unexpected reply 0x{t:02x}")
    i = 0
    fields = []
    for _ in range(4):
        v, i = varint(payload, i)
        fields.append(v)
    print(f"Hello: protocol v{fields[0]}, device 0x{fields[1]:08x}, firmware {fields[2]}, schema 0x{fields[3]:08x}")

    link.send(frame(GET_ALL_TELEMETRY_REQ, 2))
    while True:
        t, seq, payload = link.recv_frame()
        if t == VALUE_CHUNK:
            i = 0
            while i < len(payload):
                ident, i = varint(payload, i)
                n, i = varint(payload, i)
                value = int.from_bytes(payload[i:i + n], "little")
                i += n
                print(f"  {TELEMETRY_NAMES.get(ident, hex(ident))} = {value}")
        elif t == GET_ALL_DONE:
            print("Telemetry done")
            break
        elif t == ERROR:
            sys.exit(f"device error: {payload.hex()}")

    if len(sys.argv) > 3 and sys.argv[2] == "ls":
        print(f"{sys.argv[3]}:")
        list_dir(link, sys.argv[3])
    elif len(sys.argv) > 2 and sys.argv[2] == "settings":
        settings(link, sys.argv[3:])


if __name__ == "__main__":
    main()
