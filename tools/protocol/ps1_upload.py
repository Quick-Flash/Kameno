#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Send a PS1 game (a .cue and the one .bin it names) to a frame built with
the `ps1` feature.

    ps1_upload.py game.cue /dev/serial/by-id/usb-Kameno_Kameno_HS_P4HS-if00  # USB-A HS (fast)
    ps1_upload.py game.cue /dev/serial/by-id/usb-Espressif_USB_JTAG_serial_debug_unit_...
    ps1_upload.py game.cue 192.168.1.50                                     # over Wi-Fi

The image is stored as `.img`, as the frame takes a `.bin` for an update, and
the sheet is rewritten to name it.
"""
import http.client
import io
import os
import re
import select
import sys
import termios
import time
import urllib.parse

from protocol_ping import (FILE_UPLOAD_REQ, FILE_UPLOAD_RESP, HELLO_REQ, HELLO_RESP, encode_varint, frame,
                           parse)

CHUNK = 64 * 1024


class Progress:
    def __init__(self, name, total):
        self.name, self.total, self.sent, self.start, self.shown = name, total, 0, time.time(), 0

    def add(self, n):
        self.sent += n
        now = time.time()
        if now - self.shown >= 2 or self.sent == self.total:
            self.shown = now
            rate = self.sent / 1024 / max(now - self.start, 1e-3)
            left = (self.total - self.sent) / 1024 / max(rate, 1)
            print(f"  {self.name}: {self.sent >> 20}/{self.total >> 20} MiB, {rate:.0f} KiB/s, {left:.0f} s left",
                  flush=True)


class Usb:
    def __init__(self, path):
        self.fd = os.open(path, os.O_RDWR | os.O_NOCTTY)
        mode = termios.tcgetattr(self.fd)
        mode[0] = mode[1] = mode[3] = 0
        mode[2] = termios.CS8 | termios.CREAD | termios.CLOCAL
        termios.tcsetattr(self.fd, termios.TCSANOW, mode)
        termios.tcflush(self.fd, termios.TCIOFLUSH)
        # Boot messages may wait on the port with no end: they swallow the
        # first answer, so ask until one comes through.
        for _ in range(5):
            self.write(b"\0" + frame(HELLO_REQ, 0))
            if self.answer(HELLO_RESP, 1):
                return
        sys.exit("no answer from the frame")

    def write(self, data):
        view = memoryview(data)
        while view:
            if not select.select([], [self.fd], [], 10)[1]:
                sys.exit("the frame stopped taking data")
            view = view[os.write(self.fd, view):]

    def answer(self, wanted=FILE_UPLOAD_RESP, timeout=30):
        buf, end = b"", time.time() + timeout
        while time.time() < end:
            if select.select([self.fd], [], [], 0.2)[0]:
                buf += os.read(self.fd, 512)
            *frames, buf = buf.split(b"\0")
            for raw in frames:
                try:
                    kind, _, payload = parse(raw)
                except ValueError:
                    continue
                if kind == wanted:
                    return True
                if kind == 0xFF and wanted == FILE_UPLOAD_RESP:
                    sys.exit(f"the frame refused: {payload.hex()}")
        return False

    def send(self, name, data, size):
        coded = name.encode()
        body = encode_varint(len(coded)) + coded + encode_varint(size) + encode_varint(0) + encode_varint(0)
        # A leading zero ends whatever was half sent before.
        self.write(b"\0" + frame(FILE_UPLOAD_REQ, 1, body))
        if not self.answer():
            sys.exit("no answer from the frame")
        progress = Progress(name, size)
        while chunk := data.read(CHUNK):
            self.write(chunk)
            progress.add(len(chunk))
        if not self.answer():
            sys.exit("the frame did not confirm the file")


class Wifi:
    def __init__(self, host):
        self.host = host

    def send(self, name, data, size):
        progress = Progress(name, size)

        def chunks():
            while chunk := data.read(CHUNK):
                yield chunk
                progress.add(len(chunk))

        link = http.client.HTTPConnection(self.host, timeout=20)
        link.request("POST", "/upload?name=" + urllib.parse.quote(name), chunks(), {"Content-Length": str(size)})
        reply = link.getresponse()
        if reply.status != 200:
            sys.exit(f"the frame refused: {reply.status} {reply.read().decode(errors='replace')}")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    cue_path, target = sys.argv[1:]
    cue = open(cue_path, encoding="utf-8", errors="replace").read()
    files = re.findall(r'^\s*FILE\s+"([^"]+)"', cue, re.MULTILINE)
    if len(files) != 1:
        sys.exit("need a sheet with one .bin (chdman and most dumps of one file write that)")
    image = os.path.join(os.path.dirname(cue_path) or ".", files[0])
    # The frame's file-name rules: letters, digits and `.-_ `, at most 64.
    stem = os.path.splitext(os.path.basename(cue_path))[0]
    stem = re.sub(r" +", " ", re.sub(r"[^A-Za-z0-9._ -]", "", stem)).strip(" .")[:56]
    link = Usb(target) if target.startswith("/dev/") else Wifi(target)
    with open(image, "rb") as data:
        link.send(stem + ".img", data, os.path.getsize(image))
    sheet = cue.replace(f'"{files[0]}"', f'"{stem}.img"').encode()
    # The sheet last: the game is listed once its image is there.
    link.send(stem + ".cue", io.BytesIO(sheet), len(sheet))
    print(f"Sent {stem}")


if __name__ == "__main__":
    main()
