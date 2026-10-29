#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# The generated images embed board artwork from the Adafruit Fritzing parts
# library (CC BY-SA 3.0). The images in docs/wiring/ are derivative works and
# are released under CC BY-SA 3.0; see docs/wiring/README.md.

"""Render the annotated wiring figures in docs/wiring/ from Fritzing board art.

Usage: python3 tools/docs/wiring_diagrams.py
Needs network access once (parts are cached in target/wiring-parts/) and
rsvg-convert for PNG output.
"""

import base64
import io
import subprocess
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / "target/wiring-parts"
OUT = ROOT / "docs/wiring"
LIBRARY = "adafruit/Fritzing-Library"
COMMIT = "c7bbe2d58a78ebc7b3499351c0f77356cd701c96"

# Colors by subsystem; reused by the legend in each figure.
POWER = "#d62728"
GROUND = "#222222"
DISPLAY = "#1f77b4"
I2C_SDA = "#2ca02c"
I2C_SCL = "#17becf"
INTERRUPT = "#8c564b"
SD = "#ff7f0e"
I2S = "#e377c2"
RADIO = "#9467bd"
ELRS = "#bcbd22"
STICKS = "#7f7f7f"

# Board art and pad centres as fractions of art width/height, measured from
# each part's breadboard view (connector bounding boxes, or pad circles where
# Fritzing maps a name to another connector).
BOARDS = {
    "feather": {
        "part": "Adafruit Feather RP2350",
        "aspect": 2.1308,
        "pads": {
            # Top header, left to right.
            "BAT": (0.341, 0.113), "EN": (0.389, 0.113), "USB": (0.438, 0.113),
            "7": (0.487, 0.113), "4": (0.536, 0.113), "11": (0.585, 0.113),
            "10": (0.634, 0.113), "9": (0.683, 0.113), "6": (0.731, 0.113),
            "5": (0.780, 0.113), "SCL": (0.829, 0.113), "SDA": (0.878, 0.113),
            # Bottom header, left to right.
            "RST": (0.145, 0.948), "3V3": (0.194, 0.948), "GND": (0.292, 0.948),
            "A0": (0.341, 0.948), "A1": (0.389, 0.948), "A2": (0.438, 0.948),
            "A3": (0.487, 0.948), "24": (0.536, 0.948), "25": (0.585, 0.948),
            "SCK": (0.634, 0.948), "MO": (0.683, 0.948), "MI": (0.731, 0.948),
            "RX": (0.780, 0.948), "TX": (0.829, 0.948), "PCS": (0.878, 0.948),
        },
    },
    "bff": {
        "part": "Adafruit Audio BFF",
        "aspect": 0.775,
        "pads": {
            "5V": (0.013, 0.211), "G": (0.013, 0.322), "3V3": (0.013, 0.433),
            "MO": (0.013, 0.545), "MI": (0.013, 0.656), "SCK": (0.013, 0.767),
            "R": (0.013, 0.878),
            "A0": (0.985, 0.211), "A1": (0.985, 0.322), "A2": (0.985, 0.433),
            "A3": (0.985, 0.545), "SDA": (0.985, 0.656), "SCL": (0.985, 0.767),
            "T": (0.985, 0.878),
        },
    },
    "hstx": {
        "part": "Adafruit FPC Breakout - Pi 5 DSI - RP2350 HSTX",
        "aspect": 3.5,
        "pads": {
            "GND": (0.043, 0.800), "D0-": (0.100, 0.800), "D0+": (0.157, 0.800),
            "D1-": (0.214, 0.800), "D1+": (0.271, 0.800), "CK-": (0.329, 0.800),
            "CK+": (0.386, 0.800), "D2-": (0.443, 0.800), "D2+": (0.500, 0.800),
            "D3-": (0.557, 0.800), "D3+": (0.614, 0.800), "GND2": (0.671, 0.800),
            "IO0": (0.729, 0.800), "IO1": (0.786, 0.800), "SCL": (0.843, 0.800),
            "SDA": (0.900, 0.800), "3V3": (0.957, 0.800),
        },
    },
    # Header pads, not the STEMMA QT plugs. Bottom-row labels alternate above
    # and below the row: VIN, GND, SCL, SDA are adjacent pads.
    "ads": {
        "part": "Adafruit ADS7830 8-Channel 8-Bit ADC",
        "aspect": 1.8086,
        "pads": {
            "VIN": (0.223, 0.857), "GND": (0.302, 0.857), "SCL": (0.381, 0.857),
            "SDA": (0.460, 0.857), "A0": (0.776, 0.143),
        },
    },
    "mcp": {
        "part": "Adafruit MCP23017 STEMMA QT",
        "aspect": 2.5319,
        "pads": {
            "VIN": (0.161, 0.857), "GND": (0.217, 0.857), "SCL": (0.274, 0.857),
            "SDA": (0.330, 0.857), "INTA": (0.161, 0.143), "INTB": (0.217, 0.143),
        },
    },
    "display": {
        "part": "Adafruit 2.0 inch 240x320 IPS TFT",
        "aspect": 0.6022,
        "pads": {
            "VIN": (0.143, 0.957), "3Vo": (0.214, 0.957), "GND": (0.286, 0.957),
            "SCK": (0.357, 0.957), "MISO": (0.429, 0.957), "MOSI": (0.500, 0.957),
            "CS": (0.571, 0.957), "RST": (0.643, 0.957), "D/C": (0.714, 0.957),
            "SDCS": (0.786, 0.957), "BL": (0.857, 0.957),
        },
    },
}


def art(part):
    """Breadboard SVG text for a Fritzing part, cached under target/."""
    CACHE.mkdir(parents=True, exist_ok=True)
    cached = CACHE / f"{part}.svg"
    if not cached.exists():
        path = urllib.parse.quote(f"parts/{part}.fzpz")
        url = f"https://raw.githubusercontent.com/{LIBRARY}/{COMMIT}/{path}"
        data = urllib.request.urlopen(url, timeout=60).read()
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            name = next(n for n in archive.namelist() if n.startswith("svg.breadboard."))
            cached.write_bytes(archive.read(name))
    return cached.read_bytes()


def esc(text):
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


class Figure:
    def __init__(self, width, height, title):
        self.width, self.height = width, height
        self.under = []  # board art and boxes
        self.wires = []
        self.over = []  # labels
        self.text(width / 2, 34, title, size=24, weight="bold", anchor="middle")

    def board(self, key, x, y, width, rotate=False):
        """Place board art with its top-left at (x, y). `rotate` turns it 90
        degrees clockwise, so the art's bottom edge faces left."""
        info = BOARDS[key]
        height = width / info["aspect"]
        # rsvg rasterises an embedded SVG at its small native size and then
        # stretches it, so render the art at the drawn size (x2) first.
        png = subprocess.run(["rsvg-convert", "-w", str(round(width * 2)), "-h", str(round(height * 2))],
                             input=art(info["part"]), capture_output=True, check=True).stdout
        data = base64.b64encode(png).decode()
        image = (f'<image x="0" y="0" width="{width}" height="{height}" '
                 f'preserveAspectRatio="none" href="data:image/png;base64,{data}"/>')
        if rotate:
            self.under.append(f'<g transform="translate({x + height},{y}) rotate(90)">{image}</g>')
            return {name: (x + height - fy * height, y + fx * width)
                    for name, (fx, fy) in info["pads"].items()}
        self.under.append(f'<g transform="translate({x},{y})">{image}</g>')
        return {name: (x + fx * width, y + fy * height) for name, (fx, fy) in info["pads"].items()}

    def route(self, points, color, width=4.5, dots=True, dashed=False):
        """Right-angled wire through `points`, for bus and rail drawings."""
        path = " ".join(f"{px},{py}" for px, py in points)
        dash = ' stroke-dasharray="12 8"' if dashed else ""
        self.wires.append(f'<polyline points="{path}" fill="none" stroke="#fff" stroke-width="{width + 3.5}" '
                          f'stroke-linejoin="round" stroke-linecap="round"/>'
                          f'<polyline points="{path}" fill="none" stroke="{color}" stroke-width="{width}" '
                          f'stroke-linejoin="round" stroke-linecap="round"{dash}/>')
        if dots:
            for px, py in (points[0], points[-1]):
                self.over.append(f'<circle cx="{px}" cy="{py}" r="6" fill="{color}" stroke="#fff" stroke-width="2"/>')

    def rm2_back(self, x, y, scale=1.0):
        """Back of the Pimoroni RM2 breakout, drawn from its published layout.
        Pins are labelled on this side; returns pad centres."""
        w, h = 300 * scale, 420 * scale
        self.under.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{18 * scale}" fill="#141414"/>')
        left = ["3V3", "WL_ON", "CS", "DAT", "CLK", "GND"]
        right = ["3V3 ", "BL_ON", "GPIO2", "GPIO1", "GPIO0", "GND "]
        pads = {}
        for index, (a, b) in enumerate(zip(left, right)):
            py = y + (90 + index * 42) * scale
            for name, px, anchor, tx in ((a, x + 28 * scale, "start", x + 52 * scale),
                                         (b, x + w - 28 * scale, "end", x + w - 52 * scale)):
                pads[name.strip() if name.strip() not in pads else name] = (px, py)
                self.under.append(f'<circle cx="{px}" cy="{py}" r="{11 * scale}" fill="#c9a227"/>'
                                  f'<circle cx="{px}" cy="{py}" r="{5 * scale}" fill="#141414"/>')
                label = name.strip().replace("_", " ").replace("GND", "-")
                self.under.append(f'<text x="{tx}" y="{py + 6 * scale}" font-size="{19 * scale}" '
                                  f'font-weight="bold" fill="#fff" text-anchor="{anchor}">{esc(label)}</text>')
        # Factory link between WL_ON and BL_ON across the top edge.
        wl, bl = pads["WL_ON"], pads["BL_ON"]
        link_y = y + 30 * scale
        self.under.append(f'<polyline points="{wl[0] + 80 * scale},{wl[1] - 6 * scale} {x + w / 2 - 14 * scale},{link_y + 10 * scale} '
                          f'{x + w / 2 + 14 * scale},{link_y + 10 * scale} {bl[0] - 84 * scale},{bl[1] - 6 * scale}" '
                          f'fill="none" stroke="#e8e8e8" stroke-width="{3 * scale}"/>'
                          f'<rect x="{x + w / 2 - 14 * scale}" y="{link_y}" width="{28 * scale}" height="{20 * scale}" '
                          f'rx="{4 * scale}" fill="#c9a227"/>')
        self.under.append(f'<text x="{x + w / 2}" y="{y + h - 42 * scale}" font-size="{24 * scale}" font-weight="bold" '
                          f'fill="#fff" text-anchor="middle">RM2 BREAKOUT</text>'
                          f'<text x="{x + w / 2}" y="{y + h - 16 * scale}" font-size="{15 * scale}" fill="#bbb" '
                          f'text-anchor="middle">back (pin labels side)</text>')
        pads["LINK"] = (x + w / 2, link_y + 10 * scale)
        return pads

    def rm2_front(self, x, y, scale=1.0):
        """Top (module) side of the RM2 breakout. Pads mirror the back; their
        names are only printed on the back, so they are added here. Returns
        pad centres."""
        w, h = 300 * scale, 420 * scale
        self.under.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{18 * scale}" fill="#141414"/>'
                          f'<rect x="{x + 70 * scale}" y="{y + 10 * scale}" width="{160 * scale}" height="{46 * scale}" '
                          f'rx="{4 * scale}" fill="#d8d8d8" stroke="#888"/>'
                          f'<rect x="{x + 105 * scale}" y="{y + 70 * scale}" width="{90 * scale}" height="{330 * scale}" '
                          f'rx="{6 * scale}" fill="#2e8b57"/>'
                          f'<rect x="{x + 112 * scale}" y="{y + 80 * scale}" width="{76 * scale}" height="{170 * scale}" '
                          f'rx="{4 * scale}" fill="#c0c0c0" stroke="#999"/>')
        self.text(x + w / 2, y + 170 * scale, "RM2", size=20 * scale, weight="bold", anchor="middle", color="#555")
        self.text(x + w / 2, y + 40 * scale, "connector", size=13 * scale, anchor="middle", color="#444")
        left = ["3V3", "BL_ON", "GPIO2", "GPIO1", "GPIO0", "GND"]
        right = ["3V3", "WL_ON", "CS", "DAT", "CLK", "GND"]
        pads = {}
        for index, (a, b) in enumerate(zip(left, right)):
            py = y + (90 + index * 42) * scale
            for name, px, tx, anchor, side in ((a, x + 28 * scale, x + 46 * scale, "start", "L"),
                                               (b, x + w - 28 * scale, x + w - 46 * scale, "end", "R")):
                pads[f"{side}{name}"] = (px, py)
                self.under.append(f'<circle cx="{px}" cy="{py}" r="{11 * scale}" fill="#c9a227"/>'
                                  f'<circle cx="{px}" cy="{py}" r="{5 * scale}" fill="#141414"/>')
                self.text(tx, py + 5, name.replace("_", " "), size=13 * scale, weight="bold", anchor=anchor,
                          color="#fff")
        return pads

    def box(self, x, y, width, height, title, pads, side="top", color="#555"):
        """Plain module outline for parts without CC artwork; returns pad points."""
        self.under.append(
            f'<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="10" '
            f'fill="#f7f7f7" stroke="{color}" stroke-width="3"/>'
        )
        self.text(x + width / 2, y + height / 2 + 6, title, size=17, weight="bold", anchor="middle")
        points = {}
        step = width / (len(pads) + 1)
        for index, name in enumerate(pads, start=1):
            px = x + index * step
            py = y if side == "top" else y + height
            points[name] = (px, py)
            self.under.append(f'<circle cx="{px}" cy="{py}" r="7" fill="#c9a227" stroke="#333"/>')
            dy = 26 if side == "top" else -16
            self.text(px, py + dy, name, size=13, weight="bold", anchor="middle")
        return points

    def wire(self, a, b, color, out_a=(0, 1), out_b=(0, -1), reach=90, label=None, at=0.5, reach_b=None, rotate=0, anchor="middle"):
        (ax, ay), (bx, by) = a, b
        c1 = (ax + out_a[0] * reach, ay + out_a[1] * reach)
        reach_b = reach if reach_b is None else reach_b
        c2 = (bx + out_b[0] * reach_b, by + out_b[1] * reach_b)
        self.wires.append(
            f'<path d="M{ax},{ay} C{c1[0]},{c1[1]} {c2[0]},{c2[1]} {bx},{by}" fill="none" '
            f'stroke="#ffffff" stroke-width="8" stroke-linecap="round"/>'
            f'<path d="M{ax},{ay} C{c1[0]},{c1[1]} {c2[0]},{c2[1]} {bx},{by}" fill="none" '
            f'stroke="{color}" stroke-width="4.5" stroke-linecap="round"/>'
        )
        for px, py in (a, b):
            self.over.append(f'<circle cx="{px}" cy="{py}" r="6" fill="{color}" stroke="#fff" stroke-width="2"/>')
        if label:
            t, u = at, 1 - at
            mx = u**3 * ax + 3 * u * u * t * c1[0] + 3 * u * t * t * c2[0] + t**3 * bx
            my = u**3 * ay + 3 * u * u * t * c1[1] + 3 * u * t * t * c2[1] + t**3 * by
            self.tag(mx, my, label, color, rotate=rotate, anchor=anchor)

    def tag(self, x, y, label, color, rotate=0, anchor="middle"):
        width = 8.2 * len(label) + 14
        if anchor == "start":
            x0 = 0
        elif anchor == "end":
            x0 = -width
        else:
            x0 = -width / 2
        self.over.append(
            f'<g transform="translate({x},{y}) rotate({rotate})">'
            f'<rect x="{x0}" y="-13" width="{width}" height="26" rx="6" fill="#fff" '
            f'stroke="{color}" stroke-width="2.5"/>'
            f'<text x="{x0 + width / 2}" y="5" font-size="14" font-weight="bold" '
            f'text-anchor="middle" fill="#111">{esc(label)}</text></g>'
        )

    def text(self, x, y, text, size=15, weight="normal", anchor="start", color="#111"):
        self.over.append(
            f'<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" '
            f'text-anchor="{anchor}" fill="{color}">{esc(text)}</text>'
        )

    def legend(self, x, y, items):
        for index, (color, label) in enumerate(items):
            yy = y + index * 26
            self.over.append(f'<rect x="{x}" y="{yy - 12}" width="34" height="8" rx="3" fill="{color}"/>')
            self.text(x + 44, yy - 3, label, size=14)

    def save(self, name):
        svg = (
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.width}" height="{self.height}" '
            f'viewBox="0 0 {self.width} {self.height}" font-family="Helvetica, Arial, sans-serif">'
            f'<rect width="{self.width}" height="{self.height}" fill="#ffffff"/>'
            + "".join(self.under + self.wires + self.over)
            + f'<text x="{self.width - 12}" y="{self.height - 10}" font-size="12" text-anchor="end" '
            f'fill="#666">Board art: Adafruit Fritzing library, CC BY-SA 3.0. '
            f'Annotations: Supren, CC BY-SA 3.0.</text></svg>'
        )
        OUT.mkdir(parents=True, exist_ok=True)
        png = OUT / f"{name}.png"
        subprocess.run(["rsvg-convert", "-z", "1.5", "-o", str(png)], input=svg.encode(), check=True)
        print(png.relative_to(ROOT))


def pad_tags(fig, pads, labels, side):
    """Leader line and rotated tag for each pad; side is "up" or "down"."""
    sign = -1 if side == "up" else 1
    for name, (label, color) in labels.items():
        x, y = pads[name]
        fig.over.append(f'<line x1="{x}" y1="{y}" x2="{x}" y2="{y + sign * 46}" stroke="{color}" stroke-width="3"/>')
        fig.over.append(f'<circle cx="{x}" cy="{y}" r="7" fill="{color}" stroke="#fff" stroke-width="2"/>')
        fig.tag(x, y + sign * 52, label, color, rotate=sign * 90, anchor="start")


def feather_pinout():
    fig = Figure(1500, 1860, "All wiring: Feather RP2350 headers and the HSTX breakout (top views)")
    pads = fig.board("feather", 180, 330, 1140)
    top = {
        "BAT": ("Battery +", POWER), "EN": ("Enable", "#999"), "USB": ("5V -> BFF 5V", POWER),
        "7": ("GPIO7 -> RM2 DAT", RADIO), "4": ("GPIO4 -> MCP#1 INTA", INTERRUPT),
        "11": ("GPIO11 (also HSTX IO0)", "#999"), "10": ("GPIO10 (also HSTX IO1)", "#999"),
        "9": ("GPIO9 -> MCP#2 INTB", INTERRUPT), "6": ("GPIO6 -> MCP#2 INTA", INTERRUPT),
        "5": ("GPIO5 -> MCP#1 INTB", INTERRUPT), "SCL": ("GPIO3 -> I2C SCL rail", I2C_SCL),
        "SDA": ("GPIO2 -> I2C SDA rail", I2C_SDA),
    }
    bottom = {
        "RST": ("Reset", "#999"), "3V3": ("3.3V -> TFT VIN, I2C rail", POWER), "GND": ("GND -> all grounds", GROUND),
        "A0": ("GPIO26 -> gimbal axis 1", STICKS), "A1": ("GPIO27 -> gimbal axis 2", STICKS),
        "A2": ("GPIO28 -> gimbal axis 3", STICKS), "A3": ("GPIO29 -> gimbal axis 4", STICKS),
        "24": ("GPIO24 -> TFT BL", DISPLAY), "25": ("GPIO25 -> TFT D/C", DISPLAY),
        "SCK": ("GPIO22 -> TFT SCK", DISPLAY), "MO": ("GPIO23 -> TFT MOSI", DISPLAY),
        "MI": ("GPIO20 -> TFT CS", DISPLAY), "RX": ("GPIO1 -> ELRS TX", ELRS),
        "TX": ("GPIO0 -> ELRS RX", ELRS), "PCS": ("GPIO8 -> TFT RST", DISPLAY),
    }
    pad_tags(fig, pads, top, "up")
    pad_tags(fig, pads, bottom, "down")
    hstx = fig.board("hstx", 300, 1200, 900)
    fpc = (180 + 0.93 * 1140, 330 + 0.5 * 535)
    plug = (300 + 0.53 * 900, 1200 + 0.08 * 257)
    fig.wires.append(f'<path d="M{fpc[0]},{fpc[1]} C{fpc[0] + 160},{fpc[1] + 420} {plug[0] + 300},{plug[1] - 260} '
                     f'{plug[0]},{plug[1]}" fill="none" stroke="#b8a46a" stroke-width="14" '
                     f'stroke-dasharray="4 3" stroke-linecap="round"/>')
    fig.tag(1330, 1150, "22-pin FPC cable: Feather HSTX port -> breakout", "#8a7a4a", anchor="end")
    hstx_labels = {
        "GND": ("GND -> BFF G", GROUND), "D0-": ("GPIO19 -> RM2 CLK", RADIO),
        "D0+": ("GPIO18 -> BFF A1", I2S), "D1-": ("GPIO17 -> BFF A2", I2S), "D1+": ("GPIO16 -> BFF A3", I2S),
        "CK-": ("GPIO15 -> BFF MI", SD), "CK+": ("GPIO14 -> BFF SCK", SD), "D2-": ("GPIO13 -> BFF A0", SD),
        "D2+": ("GPIO12 -> BFF MO", SD), "D3-": ("not connected", "#bbb"), "D3+": ("not connected", "#bbb"),
        "GND2": ("GND -> RM2 GND", GROUND), "IO0": ("GPIO11 -> RM2 WL_ON", RADIO),
        "IO1": ("GPIO10 -> RM2 CS", RADIO), "SCL": ("GPIO3 (optional I2C)", "#999"),
        "SDA": ("GPIO2 (optional I2C)", "#999"), "3V3": ("3.3V -> BFF 3V3, RM2 3V3", POWER),
    }
    pad_tags(fig, hstx, hstx_labels, "down")
    fig.text(60, 1820, "Onboard NeoPixel is GPIO21. GPIO10/11 appear on both the Feather header and the HSTX "
             "breakout; wire the RM2 from the breakout.", size=15)
    fig.save("feather-pinout")


def hstx_audio_rm2():
    fig = Figure(1500, 1160, "HSTX breakout to Audio BFF and RM2 (breakout plugs into the Feather's HSTX port)")
    hstx = fig.board("hstx", 300, 80, 900)
    bff = fig.board("bff", 330, 680, 330)
    rm2 = fig.rm2_front(980, 660, 1.0)
    fig.text(1130, 1110, "RM2 top (module side). Pin names are printed on the back.", size=15,
             weight="bold", anchor="middle")
    fig.text(750, 66, "D3+ / D3- are not Feather GPIOs: leave them unconnected", size=14,
             anchor="middle", color="#a00")
    down, left, right = (0, 1), (-1, 0), (1, 0)
    v = {"at": 0.06, "rotate": 90, "anchor": "start"}
    for name, gpio in (("SCL", "GPIO3"), ("SDA", "GPIO2")):
        x, y = hstx[name]
        fig.tag(x, y + 20, f"{gpio} (optional I2C)", "#999", rotate=90, anchor="start")
    fig.wire(hstx["CK-"], bff["MI"], SD, down, left, 300, "GPIO15 -> BFF MI", reach_b=140, **v)
    fig.wire(hstx["CK+"], bff["SCK"], SD, down, left, 340, "GPIO14 -> BFF SCK", reach_b=170, **v)
    fig.wire(hstx["D2+"], bff["MO"], SD, down, left, 260, "GPIO12 -> BFF MO", reach_b=110, **v)
    fig.wire(hstx["D2-"], bff["A0"], SD, down, right, 200, "GPIO13 -> BFF A0", reach_b=90, **v)
    fig.wire(hstx["D0+"], bff["A1"], I2S, down, right, 260, "GPIO18 -> BFF A1", reach_b=130, **v)
    fig.wire(hstx["D1-"], bff["A2"], I2S, down, right, 300, "GPIO17 -> BFF A2", reach_b=170, **v)
    fig.wire(hstx["D1+"], bff["A3"], I2S, down, right, 340, "GPIO16 -> BFF A3", reach_b=210, **v)
    fig.wire(hstx["GND"], bff["G"], GROUND, down, left, 200, "GND -> BFF G", reach_b=80, **v)
    fig.wire(hstx["3V3"], bff["3V3"], POWER, down, left, 380, reach_b=200)
    fig.wire(hstx["IO0"], rm2["RWL_ON"], RADIO, down, right, 240, "GPIO11 -> RM2 WL_ON", reach_b=150, **v)
    fig.wire(hstx["IO1"], rm2["RCS"], RADIO, down, right, 260, "GPIO10 -> RM2 CS", reach_b=180, **v)
    fig.wire(hstx["D0-"], rm2["RCLK"], RADIO, down, right, 300, "GPIO19 -> RM2 CLK", reach_b=240, **v)
    fig.wire(hstx["GND2"], rm2["LGND"], GROUND, down, left, 260, "GND -> RM2 GND", reach_b=120, **v)
    fig.wire(hstx["3V3"], rm2["R3V3"], POWER, down, right, 160, "3.3V -> BFF 3V3, RM2 3V3", reach_b=120, **v)
    dat = rm2["RDAT"]
    fig.over.append(f'<line x1="{dat[0]}" y1="{dat[1]}" x2="{dat[0] + 50}" y2="{dat[1]}" '
                    f'stroke="{RADIO}" stroke-width="4"/>')
    fig.tag(dat[0] + 56, dat[1] + 24, "DAT -> Feather GPIO7", RADIO, rotate=90, anchor="start")
    fig.over.append(f'<line x1="{dat[0] + 50}" y1="{dat[1]}" x2="{dat[0] + 56}" y2="{dat[1] + 24}" '
                    f'stroke="{RADIO}" stroke-width="4"/>')
    five = bff["5V"]
    fig.over.append(f'<line x1="{five[0]}" y1="{five[1]}" x2="{five[0] - 60}" y2="{five[1]}" '
                    f'stroke="{POWER}" stroke-width="4"/>')
    fig.tag(five[0] - 66, five[1], "BFF 5V <- Feather USB pad", POWER, anchor="end")
    # Speaker leads: the red and black wires on the BFF's PicoBlade plug.
    for fx, label, color in ((0.369, "red wire -> speaker +", POWER), (0.532, "black wire -> speaker -", GROUND)):
        sx, sy = 330 + fx * 330, 680 + 0.047 * 330 / 0.775
        tx = 300 if color == POWER else 640
        fig.over.append(f'<line x1="{sx}" y1="{sy}" x2="{tx}" y2="{sy - 40}" stroke="{color}" stroke-width="3"/>')
        fig.tag(tx, sy - 40, label, color, anchor="end" if color == POWER else "start")
    for name in ("5V", "G", "3V3", "MO", "MI", "SCK"):
        x, y = bff[name]
        fig.tag(x + 46, y, name, "#666")
    for name in ("A0", "A1", "A2", "A3"):
        x, y = bff[name]
        fig.tag(x - 40, y, name, "#666")
    fig.text(60, 1140, "Speaker: 4–8 Ω, neither wire to ground. RM2 drawings: Supren, from Pimoroni's "
             "published pin layout.", size=15)
    fig.legend(40, 130, [(SD, "microSD (PIO0 SPI)"), (I2S, "I2S audio (PIO1)"),
                         (RADIO, "RM2 gSPI (PIO2)"), (POWER, "3.3 V / 5 V"), (GROUND, "Ground")])
    fig.save("hstx-audio-rm2")


def display_elrs_sticks():
    fig = Figure(1500, 1180, "Feather bottom header to the 2.0\" display, ExpressLRS and gimbals")
    pads = fig.board("feather", 60, 70, 860)
    # Display turned so its header faces left, toward the Feather wires.
    display = fig.board("display", 1020, 300, 470, rotate=True)
    elrs = fig.box(520, 1000, 260, 110, "ExpressLRS rx", ["TX", "RX"], color=ELRS)
    sticks = fig.box(60, 870, 420, 130, "Radio gimbals",
                     ["Axis 1", "Axis 2", "Axis 3", "Axis 4"], color=STICKS)
    down, left, up = (0, 1), (-1, 0), (0, -1)
    v = {"at": 0.06, "rotate": 90, "anchor": "start"}
    wires = (("24", "BL", "GPIO24 -> TFT BL"), ("25", "D/C", "GPIO25 -> TFT D/C"),
             ("SCK", "SCK", "GPIO22 -> TFT SCK"), ("MO", "MOSI", "GPIO23 -> TFT MOSI"),
             ("MI", "CS", "GPIO20 -> TFT CS"), ("PCS", "RST", "GPIO8 -> TFT RST"))
    for pad, pin, label in wires:
        fig.wire(pads[pad], display[pin], DISPLAY, down, left, 260, label, reach_b=200, **v)
    fig.wire(pads["3V3"], display["VIN"], POWER, down, left, 420, "3.3V -> TFT VIN", reach_b=260, **v)
    fig.wire(pads["GND"], display["GND"], GROUND, down, left, 380, "GND -> TFT GND", reach_b=230, **v)
    fig.wire(pads["TX"], elrs["RX"], ELRS, down, up, 360, "GPIO0 -> ELRS RX", reach_b=160, **v)
    fig.wire(pads["RX"], elrs["TX"], ELRS, down, up, 400, "GPIO1 -> ELRS TX", reach_b=200, **v)
    for index, name in enumerate(["A0", "A1", "A2", "A3"], start=1):
        fig.wire(pads[name], sticks[f"Axis {index}"], STICKS, down, up, 200,
                 f"GPIO{25 + index} -> gimbal axis {index}", **v)
    # Crisp pin names on the display side of each pad, clear of the wires.
    for pin, (x, y) in display.items():
        unused = pin in ("3Vo", "MISO", "SDCS")
        fig.tag(x + 16, y, f"{pin}  (not connected)" if unused else pin, "#bbb" if unused else DISPLAY,
                anchor="start")
    fig.text(60, 1050, "Gimbal pot ends to 3.3 V and GND.", size=14)
    fig.text(60, 1140, "Display: Adafruit 2.0\" 320x240 IPS ST7789 (product 4311); the EYESPI connector "
             "is not used. Confirm the receiver's supply and logic voltage first.", size=15)
    fig.legend(1060, 840, [(DISPLAY, "Display (PIO0 SPI, 60 MHz max)"), (ELRS, "ExpressLRS UART0 (CRSF)"),
                           (STICKS, "Gimbal ADC inputs"), (POWER, "3.3 V"), (GROUND, "Ground")])
    fig.save("display-elrs-sticks")


def i2c_bus():
    fig = Figure(1500, 1160, "I2C bus: two MCP23017s and the ADS7830, wired by their VIN, GND, SCL, SDA pads")
    mcp1 = fig.board("mcp", 90, 130, 420)
    mcp2 = fig.board("mcp", 560, 130, 420)
    ads = fig.board("ads", 1060, 130, 320)
    pads = fig.board("feather", 90, 610, 860)
    fig.text(300, 122, "MCP23017 #1 (0x20)", size=16, weight="bold", anchor="middle")
    fig.text(770, 122, "MCP23017 #2 (0x21, +1 jumper)", size=16, weight="bold", anchor="middle")
    fig.text(1220, 122, "ADS7830 (0x48)", size=16, weight="bold", anchor="middle")
    rails = {"VIN": (350, POWER, "3.3V rail"), "GND": (380, GROUND, "GND rail"),
             "SCL": (410, I2C_SCL, "SCL rail"), "SDA": (440, I2C_SDA, "SDA rail")}
    for name, (ry, color, label) in rails.items():
        fig.route([(40, ry), (1390, ry)], color, width=5, dots=False)
        fig.tag(1398, ry, label, color, anchor="start")
        for chip in (mcp1, mcp2, ads):
            x, y = chip[name]
            fig.route([(x, y), (x, ry)], color)
    fig.route([pads["SDA"], (pads["SDA"][0], 440)], I2C_SDA)
    fig.route([pads["SCL"], (pads["SCL"][0], 410)], I2C_SCL)
    for name, ry, color, out in (("3V3", 350, POWER, 30), ("GND", 380, GROUND, 50)):
        x, y = pads[name]
        fig.route([(x, y), (x, y + out), (40 - out / 2, y + out), (40 - out / 2, ry), (40, ry)], color)
    fig.tag(pads["SDA"][0] + 20, 520, "GPIO2 -> SDA rail", I2C_SDA, rotate=-90, anchor="start")
    fig.tag(pads["SCL"][0] - 20, 520, "GPIO3 -> SCL rail", I2C_SCL, rotate=-90, anchor="start")
    lanes = (("4", "INTA", mcp1, 70, 520, 70), ("5", "INTB", mcp1, 80, 540, 80),
             ("6", "INTA", mcp2, 535, 555, 90), ("9", "INTB", mcp2, 545, 570, 100))
    for pad, pin, chip, lane, turn, top in lanes:
        x, y = pads[pad]
        cx, cy = chip[pin]
        fig.route([(x, y), (x, turn), (lane, turn), (lane, top), (cx, top), (cx, cy)], INTERRUPT)
        number = "1" if chip is mcp1 else "2"
        fig.tag(x, y - 50, f"GPIO{pad} -> MCP#{number} {pin}", INTERRUPT, rotate=-90, anchor="start")
    # Optional: take the bus from the HSTX breakout's I2C pads instead.
    hstx = fig.board("hstx", 1180, 470, 600, rotate=True)
    for pin, rail, lane in (("GND2", "GND", 1000), ("3V3", "VIN", 1015), ("SCL", "SCL", 1030), ("SDA", "SDA", 1045)):
        x, y = hstx[pin]
        fig.route([(x, y), (lane, y), (lane, rails[rail][0])], rails[rail][1], dashed=True)
    fig.tag(1260, 1090, "or: HSTX breakout SDA, SCL, 3.3V, GND", "#777")
    fig.text(90, 1130, "Use one 2.2–4.7 kΩ pull-up pair for the whole bus. STEMMA QT plugs are not used. "
             "Dashed: same bus from the HSTX breakout instead.", size=15)
    fig.legend(760, 1100, [(INTERRUPT, "MCP interrupt lines")])
    fig.save("i2c-bus")


def mcp_back(fig, x, y, title, bridged):
    """MCP23017 breakout back, drawn from Adafruit's photos."""
    w, h = 560, 260
    fig.under.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="22" fill="#151515"/>')
    for row, py in ((0, y + 32), (1, y + 70), (2, y + h - 70), (3, y + h - 32)):
        for index in range(13 if row in (0, 3) else 8):
            px = x + 64 + index * 34
            fig.under.append(f'<circle cx="{px}" cy="{py}" r="10" fill="#c9a227"/>'
                             f'<circle cx="{px}" cy="{py}" r="5" fill="#151515"/>')
    fig.text(x + 60, y + 128, "MCP23017", size=30, weight="bold", color="#fff")
    fig.text(x + 60, y + 152, "Default I2C Addr 0x20", size=15, color="#fff")
    for label, jx in (("+4", x + 360), ("+2", x + 400), ("+1", x + 440)):
        fig.under.append(f'<rect x="{jx - 15}" y="{y + 54}" width="30" height="34" rx="4" fill="#d9b24a" '
                         f'stroke="#fff" stroke-width="2"/>')
        if label == "+1" and bridged:
            fig.under.append(f'<rect x="{jx - 15}" y="{y + 60}" width="30" height="22" rx="8" fill="#b9bec4"/>')
        fig.text(jx, y + 110, label, size=15, weight="bold", anchor="middle", color="#fff")
    fig.text(x + 400, y + 130, "I2C Addr", size=15, weight="bold", anchor="middle", color="#fff")
    fig.text(x, y - 14, title, size=17, weight="bold")
    note = "+1 solder-bridged -> 0x21" if bridged else "all jumpers open -> 0x20"
    fig.tag(x + 440, y + 190, note, "#d62728" if bridged else "#555")


def board_backs():
    fig = Figure(1500, 1330, "Back of the boards: jumpers to bridge, cut or leave alone, and the BOOT button")
    mcp_back(fig, 70, 110, "MCP23017 #1 (back)", False)
    mcp_back(fig, 70, 430, "MCP23017 #2 (back)", True)
    rm2 = fig.rm2_back(820, 110, 0.9)
    fig.tag(rm2["LINK"][0], rm2["LINK"][1] - 40, "BL_ON-WL_ON link: leave intact", "#555")
    fig.text(820, 525, "RM2 back. Cut the link only for separate", size=15)
    fig.text(820, 545, "Bluetooth power control (Supren does not).", size=15)
    # Feather back, USB-C on the right. Bottom row runs PCS ... A0, GND, 3V, 3V, RST.
    fx, fy, fw, fh = 70, 800, 600, 230
    fig.under.append(f'<rect x="{fx}" y="{fy}" width="{fw}" height="{fh}" rx="30" fill="#151515"/>'
                     f'<rect x="{fx + fw - 8}" y="{fy + 70}" width="40" height="90" rx="10" fill="#c8c8c8"/>')
    for index in range(12):
        fig.under.append(f'<circle cx="{fx + 80 + index * 36}" cy="{fy + 26}" r="10" fill="#c9a227"/>')
    bottom = ["PSR", "CS", "TX", "RX", "MI", "MO", "SCK", "25", "24", "A3", "A2", "A1", "A0", "GND", "3V", "3V", "RST"]
    step = (fw - 70) / (len(bottom) - 1)
    pins = {}
    for index, label in enumerate(bottom):
        px = fx + 35 + index * step
        pins.setdefault(label, (px, fy + fh - 26))
        fig.under.append(f'<circle cx="{px}" cy="{fy + fh - 26}" r="9" fill="#c9a227"/>')
        fig.text(px, fy + fh - 46, label, size=11, weight="bold", anchor="middle", color="#fff")
    fig.text(fx + 50, fy + 100, "Feather RP2350", size=26, weight="bold", color="#fff")
    fig.text(fx + 50, fy + 126, "(back, USB-C on the right)", size=15, color="#bbb")
    boot = (fx + 35 + 13.5 * step, fy + fh - 82)
    fig.under.append(f'<circle cx="{boot[0]}" cy="{boot[1]}" r="11" fill="#d9b24a" stroke="#fff" stroke-width="2"/>')
    chg = (fx + 430, fy + 95)
    fig.under.append(f'<rect x="{chg[0] - 18}" y="{chg[1] - 14}" width="36" height="28" rx="4" fill="#d9b24a"/>')
    fig.over.append(f'<line x1="{chg[0] - 4}" y1="{chg[1] - 24}" x2="{chg[0] + 4}" y2="{chg[1] + 24}" '
                    f'stroke="#d62728" stroke-width="5"/>')
    fig.text(chg[0], chg[1] - 30, "CHG", size=15, weight="bold", anchor="middle", color="#fff")
    fig.tag(chg[0] + 70, chg[1] - 50, "CHG: CUT the trace (external charger)", "#d62728", anchor="start")
    # Optional recovery button: BOOT pad to GND through a momentary switch.
    button = (fx + fw + 200, fy + 170)
    gnd = pins["GND"]
    fig.route([boot, (boot[0], boot[1] - 18), (button[0] - 30, boot[1] - 18), (button[0] - 30, button[1])], "#1f77b4")
    fig.route([(button[0] + 30, button[1]), (button[0] + 30, fy + fh + 40), (gnd[0], fy + fh + 40), gnd], GROUND)
    fig.under.append(f'<rect x="{button[0] - 44}" y="{button[1] - 34}" width="88" height="68" rx="10" '
                     f'fill="#eee" stroke="#555" stroke-width="2"/>'
                     f'<circle cx="{button[0]}" cy="{button[1]}" r="20" fill="#333"/>')
    fig.text(button[0], button[1] - 44, "momentary button", size=14, weight="bold", anchor="middle")
    fig.tag(boot[0] + 20, boot[1] - 50, "BOOT pad (unlabelled, by GND/3V)", "#1f77b4", anchor="start")
    fig.text(fx, fy + fh + 90, "Optional BOOT button: wire the BOOT pad to GND through a momentary button. Hold it while "
             "pressing reset or plugging in USB to", size=15)
    fig.text(fx, fy + fh + 112, "enter the RP2350 USB bootloader, so a board with bad firmware can always be "
             "reflashed even when the front Boot button is hard to reach.", size=15)
    fig.text(fx, fy + fh + 146, "Feather back drawn from Adafruit photos. Cutting CHG disables the onboard LiPo "
             "charger; add your own charging circuit.", size=15)
    fig.save("board-backs")


if __name__ == "__main__":
    feather_pinout()
    hstx_audio_rm2()
    display_elrs_sticks()
    i2c_bus()
    board_backs()
