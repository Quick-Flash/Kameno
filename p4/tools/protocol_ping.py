#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Minimal Supren protocol client: Hello + GetAllTelemetry over a serial
port (USB CDC-ACM) or TCP, to check a device's protocol link.

    protocol_ping.py /dev/ttyACM0          # USB (needs pyserial)
    protocol_ping.py tcp:192.168.1.50      # Wi-Fi, port 5155
    protocol_ping.py /dev/ttyACM0 ls /PHOTOS   # also list an SD directory

Frame: COBS([msg_type, seq, len_lo, len_hi, payload..., crc16_le]) + 0x00,
CRC-16/CCITT-FALSE; payloads are postcard (varint integers).
"""
import socket
import sys
import time

HELLO_REQ, HELLO_RESP = 0x01, 0x02
GET_ALL_TELEMETRY_REQ, VALUE_CHUNK, GET_ALL_DONE, ERROR = 0x71, 0x72, 0x73, 0xFF
FILE_LIST_REQ, FILE_ENTRY, FILE_LIST_DONE = 0xB0, 0xB1, 0xB2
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


if __name__ == "__main__":
    main()
