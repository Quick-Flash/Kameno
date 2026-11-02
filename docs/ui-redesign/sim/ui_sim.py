"""Panel simulator for the UI redesign mockups: draws each screen as the
240x320 RGB444 panel would show it (4-bit channels, hard-edged corners,
the radio's bitmap fonts) and writes one PNG per screen and theme.

usage: python3 -I docs/ui-redesign/sim/ui_sim.py [out dir]
  out dir defaults to docs/ui-redesign/renders/terminus
"""
import os
import sys
from PIL import Image

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "../../.."))
OUT = sys.argv[1] if len(sys.argv) > 1 else f"{REPO}/docs/ui-redesign/renders/terminus"
BDF_DIR = f"{REPO}/assets/fonts/terminus"
W, H = 240, 320


def h4(s):
    return tuple(int(c, 16) for c in s)


THEMES = {
    "tokyo": dict(canvas="000", surface="113", raised="224", line="335", text="BBE", muted="78A",
                  accent="69E", onAccent="001", good="8B5", warn="D95", bad="E67", radius=5),
    "paper": dict(canvas="EDC", surface="FFE", raised="FFF", line="DCB", text="322", muted="654",
                  accent="36B", onAccent="FFF", good="362", warn="850", bad="B22", radius=4),
    "oled": dict(canvas="000", surface="111", raised="222", line="333", text="EEE", muted="999",
                 accent="0CA", onAccent="000", good="4D6", warn="FB2", bad="F56", radius=0),
}


def load_bdf(path):
    glyphs, ascent, cur = {}, 0, None
    lines = open(path, encoding="latin-1").read().splitlines()
    i = 0
    while i < len(lines):
        parts = lines[i].split()
        if parts and parts[0] == "FONT_ASCENT":
            ascent = int(parts[1])
        elif parts and parts[0] == "ENCODING":
            cur = {"code": int(parts[1])}
        elif parts and parts[0] == "DWIDTH" and cur is not None:
            cur["adv"] = int(parts[1])
        elif parts and parts[0] == "BBX" and cur is not None:
            cur["bbx"] = tuple(int(p) for p in parts[1:5])
        elif parts and parts[0] == "BITMAP" and cur is not None:
            w, h, _, _ = cur["bbx"]
            bits = len(lines[i + 1]) * 4 if h else 8
            cur["rows"] = [[bool(int(lines[i + 1 + r], 16) >> (bits - 1 - x) & 1) for x in range(w)] for r in range(h)]
            glyphs[cur["code"]] = cur
            i += h
            cur = None
        i += 1
    return glyphs, ascent


SMALL = load_bdf(f"{BDF_DIR}/ter-u12n.bdf")
BODY = load_bdf(f"{BDF_DIR}/ter-u16n.bdf")
BOLD = load_bdf(f"{BDF_DIR}/ter-u16b.bdf")
BIG = load_bdf(f"{BDF_DIR}/ter-u20b.bdf")


class Screen:
    def __init__(self, theme):
        self.t = {k: (h4(v) if isinstance(v, str) else v) for k, v in THEMES[theme].items()}
        self.r = self.t["radius"]
        self.img = Image.new("RGB", (W, H), self.rgb("canvas"))
        self.px = self.img.load()

    def rgb(self, role):
        c = self.t[role] if isinstance(role, str) else role
        return tuple(v * 17 for v in c)

    def rect(self, x, y, w, h, role, r=None):
        """Hard-edged rounded rectangle: each pixel is in or out."""
        r = self.r if r is None else max(0, r)
        color = self.rgb(role)
        for yy in range(h):
            for xx in range(w):
                if r:
                    cx = min(max(xx, r - 0.5), w - r - 0.5)
                    cy = min(max(yy, r - 0.5), h - r - 0.5)
                    if (xx - cx) ** 2 + (yy - cy) ** 2 > r * r:
                        continue
                if 0 <= x + xx < W and 0 <= y + yy < H:
                    self.px[x + xx, y + yy] = color

    def outline(self, x, y, w, h, role, r=None):
        r = self.r if r is None else max(0, r)
        self.rect(x, y, w, h, role, r)
        self.rect(x + 1, y + 1, w - 2, h - 2, "__inner", max(0, r - 1))

    def circle(self, cx, cy, rad, role):
        color = self.rgb(role)
        for yy in range(-rad, rad + 1):
            for xx in range(-rad, rad + 1):
                if xx * xx + yy * yy <= rad * rad + rad:
                    self.px[cx + xx, cy + yy] = color

    def text(self, font, x, y, s, role):
        glyphs, ascent = font
        color = self.rgb(role)
        pen = x
        for ch in s:
            g = glyphs.get(ord(ch))
            if not g:
                continue
            w, h, xo, yo = g["bbx"]
            top = y + ascent - (yo + h)
            for r, row in enumerate(g["rows"]):
                for c, on in enumerate(row):
                    if on and 0 <= pen + xo + c < W and 0 <= top + r < H:
                        self.px[pen + xo + c, top + r] = color
            pen += g["adv"]
        return pen - x

    @staticmethod
    def width(font, s):
        return sum(font[0][ord(ch)]["adv"] for ch in s if ord(ch) in font[0])

    def text_right(self, font, right, y, s, role):
        self.text(font, right - self.width(font, s), y, s, role)

    def header(self, title, extra=None, back=False):
        """`back`: the header is selected as the list's Back item."""
        self.rect(9, 7, 222, 24, "accent" if back else "surface")
        self.text(BOLD, 17, 12, "<", "onAccent" if back else "muted")
        self.text(BOLD, 31, 12, title, "onAccent" if back else "accent")
        if extra:
            self.text_right(BODY, 223, 12, extra, "muted")

    def footer(self, left, right=None):
        self.text(SMALL, 12, 306, left, "muted")
        if right:
            self.text_right(SMALL, 228, 306, right, "muted")


# Fill an outline's inside with whatever is under it: draw outlines by
# painting the border colour, then the surface colour inset.
def outline_box(s, x, y, w, h, border, fill, r=None):
    r = s.r if r is None else max(0, r)
    s.rect(x, y, w, h, border, r)
    s.rect(x + 1, y + 1, w - 2, h - 2, fill, max(0, r - 1))


# Focus style: the focused item gets an accent outline and is drawn a size
# larger; while Center is held it fills with the accent, and it opens on
# release.
FOCUS_GROW = 0


def focus_box(s, x, y, w, h, state, r=None):
    """state: None, "focus" or "pressed"."""
    r = s.r if r is None else r
    if state == "focus":
        outline_box(s, x, y, w, h, "accent", "raised", r)
    elif state == "pressed":
        s.rect(x, y, w, h, "accent", r)


def main_menu(s, pressed=False, tile=None):
    s.rect(9, 7, 222, 34, "surface")
    s.text(BOLD, 17, 10, "< Supren", "accent")
    s.text(SMALL, 17, 27, "Profile: Quad 5in", "muted")
    y = 46
    state = "pressed" if pressed else "focus"

    def section(label, rows, focused=None):
        nonlocal y
        s.text(SMALL, 12, y, label, "muted")
        y += 12
        for name in rows:
            if name == focused:
                h = 20 + FOCUS_GROW
                focus_box(s, 9, y, 222, h, state)
                ink = "onAccent" if pressed else "text"
                s.text(BOLD, 17, y + 4, name, ink)
                s.text_right(BOLD, 223, y + 4, ">", "onAccent" if pressed else "accent")
            else:
                h = 20
                s.rect(9, y, 222, h, "surface")
                s.text(BODY, 17, y + 2, name, "text")
                s.text_right(BODY, 223, y + 2, ">", "muted")
            y += h + 3
        y += 4

    section("FLY", ["Stick Inputs", "ELRS", "HID Output"])
    section("PLAY", ["Games", "Music"], focused=None if tile else "Games")
    s.text(SMALL, 12, y, "SETUP", "muted")
    y += 12
    tiles = ["Settings", "Raw Inputs", "Control Cal.", "Stick Cal.", "CPU Usage", "About"]
    for i, name in enumerate(tiles):
        tx = 9 + (i % 2) * 112
        ty = y + (i // 2) * 23
        if name == tile:
            # Same size as the other tiles; the font steps up instead.
            focus_box(s, tx, ty, 110, 20, "focus")
            s.text(BODY, tx + 6, ty + 2, name, "text")
        else:
            s.rect(tx, ty, 110, 20, "surface")
            s.text(SMALL, tx + 7, ty + 4, name, "text")
    s.footer("Up/Down: choose", "Center: open")


def main_tile(s):
    main_menu(s, tile="Raw Inputs")


def main_pressed(s):
    main_menu(s, pressed=True)


def list_rows(s, rows, y=36):
    """Rows of (name, value, bar pct or None, state); state None, "focus" or
    "editing". A row with a bar is taller, the bar full width under the name.
    The focused row grows by FOCUS_GROW and gets the accent outline."""
    def height(bar, state):
        return (30 if bar is not None else 20) + (FOCUS_GROW if state else 0)
    total = sum(height(b, st) for _, _, b, st in rows)
    s.rect(9, y, 222, total + 6, "surface")
    ry = y + 3
    for name, value, bar, state in rows:
        h = height(bar, state)
        pad = FOCUS_GROW // 2 if state else 0
        if state:
            focus_box(s, 11, ry, 218, h, "focus", s.r - 2)
        if state == "editing":
            value = f"< {value} >"
        font = BOLD if state else BODY
        s.text(font, 17, ry + 2 + pad, name, "text")
        s.text_right(font, 223, ry + 2 + pad, value, "accent" if state == "editing" else "text")
        if bar is not None:
            by = ry + 21 + pad
            s.rect(17, by, 206, 4, "line", 2)
            s.rect(17, by, round(206 * bar / 100), 4, "accent" if state else "muted", 2)
        ry += h


def settings(s):
    s.header("Global settings")
    list_rows(s, [("Target fps", "60", None, None), ("Volume", "25%", 25, "focus"),
                  ("Backlight", "80%", 80, None), ("Startup time", "3.0 s", None, None),
                  ("Stick mode", "Mode 2", None, None), ("Theme", "Tokyo", None, None)])
    s.footer("Up/Down: choose", "Center: edit")


def settings_edit(s):
    s.header("Global settings")
    list_rows(s, [("Target fps", "60", None, None), ("Volume", "25%", 25, None),
                  ("Backlight", "80%", 80, "editing"), ("Startup time", "3.0 s", None, None),
                  ("Stick mode", "Mode 2", None, None), ("Theme", "Tokyo", None, None)])
    s.footer("<> adjust", "Center: done")


def wrap(text, limit):
    """One line if it fits, else two lines split at the word that balances them."""
    if Screen.width(SMALL, text) <= limit:
        return [text]
    words = text.split()
    best = min(range(1, len(words)), key=lambda i: abs(
        Screen.width(SMALL, " ".join(words[:i])) - Screen.width(SMALL, " ".join(words[i:]))))
    return [" ".join(words[:best]), " ".join(words[best:])]


def wrap_greedy(text, limit):
    lines, cur = [], ""
    for word in text.split():
        trial = (cur + " " + word).strip()
        if Screen.width(SMALL, trial) <= limit or not cur:
            cur = trial
        else:
            lines.append(cur)
            cur = word
    return lines + [cur]


def games(s):
    """Consoles as two large tiles, the other games as compact tiles."""
    s.header("Games")
    s.rect(9, 36, 222, 24, "surface")
    s.text(BODY, 17, 40, "Drone City", "text")
    s.text_right(BODY, 223, 40, ">", "muted")
    s.text(SMALL, 12, 66, "CONSOLES", "muted")
    for i, (name, sub, tint) in enumerate([("Game Boy", "/GB", "good"), ("NES", "/NES", "bad")]):
        tx = 9 + i * 112
        s.rect(tx, 78, 110, 44, "surface")
        s.rect(tx + 7, 85, 30, 30, tint, s.r - 2)
        s.text(BOLD, tx + 18, 92, name[0], "canvas")
        s.text(BODY, tx + 43, 84, name, "text")
        s.text(SMALL, tx + 43, 103, sub, "muted")
    s.text(SMALL, 12, 128, "GAMES", "muted")
    names = ["Tetris", "Snake", "2048", "Uncle Worm", "Block Dude", "Celeste", "Celeste 2",
             "Minesweeper", "Arduventure", "Ardynia", "Balmung", "Just One Boss", "PicoZelda",
             "Blood Moon"]
    for i, name in enumerate(names):
        tx = 9 + (i % 2) * 112
        ty = 140 + (i // 2) * 23
        if name == "Celeste":
            focus_box(s, tx, ty, 110, 20, "focus")
            s.text(BODY, tx + 6, ty + 2, name, "text")
        else:
            s.rect(tx, ty, 110, 20, "surface")
            s.text(SMALL, tx + 7, ty + 4, name, "text")
    s.footer("1-14 of 20", "Center: open")


def nes_roms(s):
    """A console's ROM list: the same list as every page."""
    s.header("NES", "12 ROMs")
    roms = ["Super Mario Bros.", "Super Mario Bros. 3", "The Legend of Zelda", "Metroid",
            "Mega Man 2", "Kirby's Adventure", "Castlevania", "Contra", "Duck Tales",
            "Punch-Out!!", "Tetris", "Excitebike"]
    s.rect(9, 36, 222, len(roms) * 20 + 6, "surface")
    for i, name in enumerate(roms):
        ry = 39 + i * 20
        if i == 2:
            focus_box(s, 11, ry, 218, 20, "focus", s.r - 2)
            s.text(BOLD, 17, ry + 2, name, "text")
        else:
            s.text(BODY, 17, ry + 2, name, "text")
    s.footer("/NES on the SD card", "Center: play")


def sticks(s):
    s.header("Stick inputs")
    for i, (label, dx, dy) in enumerate([("Yaw / Throttle", -0.18, 0.48), ("Roll / Pitch", 0.26, -0.24)]):
        cx0 = 9 + i * 112
        s.rect(cx0, 36, 110, 112, "surface")
        outline_box(s, cx0 + 5, 41, 100, 88, "line", "raised", s.r - 2)
        s.rect(cx0 + 54, 45, 2, 80, "line", 0)
        s.rect(cx0 + 9, 84, 92, 2, "line", 0)
        s.circle(cx0 + 55 + round(dx * 90), 85 + round(dy * 80), 5, "accent")
        s.text(SMALL, cx0 + (110 - s.width(SMALL, label)) // 2, 134, label, "muted")
    s.rect(9, 153, 222, 82, "surface")
    for i, (name, v) in enumerate([("Roll", 26), ("Pitch", 24), ("Yaw", -18), ("Throttle", -48)]):
        ry = 160 + i * 18
        s.text(SMALL, 15, ry + 2, name, "muted")
        s.rect(68, ry + 4, 120, 6, "line", 2)
        w = round(abs(v) / 100 * 60)
        s.rect(128 if v >= 0 else 128 - w, ry + 4, max(w, 1), 6, "accent", 2)
        s.rect(127, ry + 2, 2, 10, "muted", 0)
        s.text_right(SMALL, 225, ry + 2, ("+" if v > 0 else "") + str(v), "text")
    for i, (label, value, role) in enumerate([("Arm", "OFF", "text"), ("CH6", "MID", "accent"),
                                              ("CH7", "LOW", "text"), ("CH8", "HIGH", "accent")]):
        tx = 9 + i * 56
        s.rect(tx, 241, 54, 28, "surface", s.r - 2)
        s.text(SMALL, tx + (54 - s.width(SMALL, label)) // 2, 244, label, "muted")
        s.text(SMALL, tx + (54 - s.width(SMALL, value)) // 2, 256, value, role)


def cpu(s):
    s.header("CPU usage")
    for i, (label, pct, role) in enumerate([("Core 0", 42, "good"), ("Core 1", 78, "warn")]):
        cx0 = 9 + i * 112
        s.rect(cx0, 36, 110, 58, "surface")
        s.text(SMALL, cx0 + 7, 41, label, "muted")
        s.text(BIG, cx0 + 7, 53, f"{pct}%", "text" if role == "good" else "warn")
        s.rect(cx0 + 7, 80, 96, 5, "line", 2)
        s.rect(cx0 + 7, 80, round(96 * pct / 100), 5, role, 2)
    def rows(y, items):
        s.rect(9, y, 222, len(items) * 19 + 6, "surface")
        for i, (name, value, role) in enumerate(items):
            s.text(BODY, 16, y + 4 + i * 19, name, "muted")
            s.text_right(BODY, 224, y + 4 + i * 19, value, role)
        return y + len(items) * 19 + 6
    y = rows(100, [("Scheduler", "2.1% 3.4%", "text"), ("Idle", "55.9% 18.6%", "text"),
                   ("Migrations", "12/s", "text")])
    rows(y + 6, [("Underruns", "0", "good"), ("ADC", "1000 Hz", "text")])
    s.footer("Updated every 5 s")



def elrs_header(s, extra=None):
    s.rect(9, 7, 222, 24, "surface")
    s.text(BOLD, 17, 12, "<", "muted")
    s.text(BOLD, 31, 12, "ELRS", "accent")
    if extra:
        s.text_right(SMALL, 223, 14, extra, "muted")


def banner(s, label, role, chip=None, fill=None, chip_role="muted"):
    if fill:
        s.rect(9, 36, 222, 26, fill)
    else:
        s.rect(9, 36, 222, 26, "surface")
    s.text(BOLD, 17, 41, label, role)
    if chip:
        cw = s.width(SMALL, chip) + 10
        if fill:
            s.text_right(SMALL, 223, 44, chip, chip_role)
        else:
            outline_box(s, 223 - cw, 42, cw, 14, "line", "surface", s.r - 2)
            s.text(SMALL, 228 - cw, 44, chip, chip_role)


def meter(s, y, label, value, value_font, pct, bar_role, value_role="text", bar_h=6):
    s.text(SMALL, 12, y, label, "muted")
    s.text_right(value_font, 228, y - (8 if value_font is BIG else 3), value, value_role)
    s.rect(9, y + 16, 222, bar_h, "line", 2)
    if pct:
        s.rect(9, y + 16, round(222 * pct / 100), bar_h, bar_role, 2)


def info_grid(s, y, cells):
    for i, (label, value, role) in enumerate(cells):
        tx = 9 + (i % 2) * 112
        ty = y + (i // 2) * 34
        s.rect(tx, ty, 110, 31, "surface")
        s.text(SMALL, tx + 7, ty + 4, label, "muted")
        s.text(BODY, tx + 7, ty + 14, value, role)


def elrs_connected(s):
    elrs_header(s, "RM Ranger 3.4.3")
    banner(s, "CONNECTED", "good", "DISARMED")
    meter(s, 74, "Link quality", "100%", BIG, 100, "good", bar_h=8)
    meter(s, 112, "RSSI", "-62 dBm", BODY, 72, "accent")
    info_grid(s, 146, [("Rate", "500 Hz", "text"), ("Power", "100 mW", "text"),
                       ("Antenna", "1", "text"), ("Downlink", "98% -71", "text")])
    s.footer("Center: settings", "420000 baud")


def elrs_armed(s):
    elrs_header(s, "RM Ranger 3.4.3")
    banner(s, "ARMED", "canvas", "CONNECTED", fill="bad", chip_role="canvas")
    meter(s, 74, "Link quality", "64%", BIG, 64, "warn", value_role="warn", bar_h=8)
    meter(s, 112, "RSSI", "-94 dBm", BODY, 33, "accent")
    info_grid(s, 146, [("Rate", "500 Hz", "text"), ("Power", "250 mW", "text"),
                       ("Antenna", "2", "text"), ("Downlink", "71% -97", "text")])
    s.footer("Settings locked while armed")


def elrs_no_receiver(s):
    elrs_header(s, "RM Ranger 3.4.3")
    banner(s, "NO RECEIVER", "warn", "DISARMED")
    s.rect(9, 68, 222, 34, "surface")
    s.text(SMALL, 17, 73, "Module is transmitting.", "text")
    s.text(SMALL, 17, 86, "Power the receiver, or bind it.", "muted")
    info_grid(s, 108, [("Rate", "500 Hz", "text"), ("Power", "100 mW", "text"),
                       ("Link quality", "--", "muted"), ("RSSI", "--", "muted")])
    outline_box(s, 9, 180, 222, 20, "warn", "canvas")
    s.text(SMALL, 17, 185, "Module warning: model mismatch", "warn")
    s.footer("Center: settings", "420000 baud")


def elrs_no_module(s):
    elrs_header(s)
    banner(s, "NO MODULE", "muted")
    s.text(SMALL, 12, 70, "Searching at 420000 baud...", "muted")
    s.text(SMALL, 12, 83, "Check the module is seated.", "muted")
    s.rect(9, 100, 222, 48, "surface")
    s.text(SMALL, 17, 105, "Arm switch", "muted")
    s.text(BODY, 17, 116, "Not set", "warn")
    s.text(SMALL, 17, 133, "Settings > ELRS > Arm switch", "muted")
    s.footer("Back: menu")


def option_list(s, rows, y=36):
    s.rect(9, y, 222, len(rows) * 18 + 4, "surface")
    for i, (name, value, kind) in enumerate(rows):
        ry = y + 2 + i * 18
        if kind == "selected":
            s.rect(11, ry, 218, 18, "accent", s.r - 2)
            s.text(BOLD, 17, ry + 2, name, "onAccent")
            s.text_right(BOLD, 223, ry + 2, value, "onAccent")
        elif kind == "current":
            outline_box(s, 11, ry, 218, 18, "accent", "raised", s.r - 2)
            s.text(BOLD, 17, ry + 2, name, "text")
            s.text_right(SMALL, 223, ry + 5, value, "good")
        else:
            s.text(BODY, 17, ry + 2, name, kind)
            s.text_right(BODY, 223, ry + 2, value, "muted" if kind == "text" else kind)


def elrs_settings(s):
    s.rect(9, 7, 222, 24, "surface")
    s.text(BOLD, 17, 12, "<", "muted")
    s.text(BOLD, 31, 12, "ELRS settings", "accent")
    s.text_right(SMALL, 223, 14, "1/2", "muted")
    option_list(s, [("Packet Rate", "500Hz", "selected"), ("Telem Ratio", "Std", "text"),
                    ("Switch Mode", "Wide", "text"), ("Model Match", "Off", "text"),
                    ("TX Power", "100mW >", "text"), ("VTX Admin", ">", "text"),
                    ("WiFi", ">", "text"), ("Bind", "[run]", "warn")])
    s.footer("3.4.3 ISM2G4", "Center: edit")


def elrs_edit(s):
    s.rect(9, 7, 222, 24, "surface")
    s.text(BOLD, 17, 12, "<", "muted")
    s.text(BOLD, 31, 12, "Packet Rate", "accent")
    option_list(s, [("250Hz", "", "muted"), ("333Hz Full", "", "muted"), ("500Hz", "current", "current"),
                    ("D250", "", "muted"), ("D500", "", "muted"), ("F500", "", "muted"),
                    ("F1000", "", "muted")])
    s.footer("Up/Down: choose", "Center: save")


def elrs_bind(s):
    s.rect(9, 7, 222, 24, "surface")
    s.text(BOLD, 17, 12, "<", "muted")
    s.text(BOLD, 31, 12, "ELRS settings", "accent")
    option_list(s, [("Packet Rate", "500Hz", "line"), ("Telem Ratio", "Std", "line"),
                    ("Switch Mode", "Wide", "line"), ("Model Match", "Off", "line"),
                    ("TX Power", "100mW >", "line"), ("VTX Admin", ">", "line"),
                    ("WiFi", ">", "line"), ("Bind", "[run]", "line")])
    outline_box(s, 19, 80, 202, 92, "warn", "raised")
    s.text(BOLD, 29, 88, "Bind", "warn")
    s.text(SMALL, 29, 108, "Put the receiver in bind", "text")
    s.text(SMALL, 29, 120, "mode, then confirm.", "text")
    s.rect(29, 140, 86, 22, "warn", s.r - 2)
    s.text(BOLD, 29 + (86 - s.width(BOLD, "Confirm")) // 2, 143, "Confirm", "canvas")
    outline_box(s, 125, 140, 86, 22, "line", "raised", s.r - 2)
    s.text(BODY, 125 + (86 - s.width(BODY, "Cancel")) // 2, 143, "Cancel", "text")
    s.footer("Left/Right: choose", "Center: select")


def play_mark(s, x, y, role):
    """Small right-pointing triangle, 5 wide, 9 tall."""
    for i in range(5):
        s.rect(x + i, y + i, 1, 9 - 2 * i, role, 0)


def music(s):
    s.header("Music")
    # Now playing: title, time, progress, then the transport buttons.
    s.rect(9, 36, 222, 84, "surface")
    s.text(SMALL, 17, 42, "NOW PLAYING", "muted")
    play_mark(s, 17, 58, "accent")
    s.text(BOLD, 27, 55, "01 Overworld.wav", "accent")
    s.text(SMALL, 17, 74, "1:24 / 3:02", "text")
    s.text_right(SMALL, 223, 74, "Shuffle off", "muted")
    s.rect(17, 89, 206, 4, "line", 2)
    s.rect(17, 89, round(206 * 84 / 182), 4, "accent", 2)
    for i, label in enumerate(["<<", "||", ">>", "Shuf"]):
        bx = 17 + i * 52
        s.rect(bx, 99, 46, 15, "raised", s.r - 2)
        s.text(SMALL, bx + (46 - s.width(SMALL, label)) // 2, 101, label, "text")
    # Tracks: same rows and focus as every list; the playing track has the
    # play mark and accent text.
    tracks = ["01 Overworld.wav", "02 Dungeon.wav", "03 Cave.wav", "04 Boss Theme.wav",
              "05 Victory.wav", "06 Credits.wav", "Shuffle all"]
    s.text(SMALL, 12, 126, "TRACKS", "muted")
    y = 138
    s.rect(9, y, 222, len(tracks) * 20 + FOCUS_GROW + 6, "surface")
    ry = y + 3
    for i, name in enumerate(tracks[:7]):
        focused = i == 1
        h = 20 + (FOCUS_GROW if focused else 0)
        if ry + h > 296:
            break
        pad = FOCUS_GROW // 2 if focused else 0
        if focused:
            focus_box(s, 11, ry, 218, h, "focus", s.r - 2)
        playing = i == 0
        if playing:
            play_mark(s, 17, ry + 6 + pad, "accent")
        s.text(BOLD if focused else BODY, 27, ry + 2 + pad, name, "accent" if playing else "text")
        if focused:
            s.text_right(SMALL, 223, ry + 4 + pad, "2:41", "muted")
        ry += h
    s.footer("<> skip  A pause  Y shuffle", "")


for theme in THEMES:
    THEMES[theme]["__inner"] = THEMES[theme]["surface"]
    for name, draw in [("main", main_menu), ("main-pressed", main_pressed), ("main-tile", main_tile), ("settings", settings),
                       ("settings-edit", settings_edit), ("games", games), ("nes-roms", nes_roms), ("sticks", sticks), ("cpu", cpu), ("music", music),
                       ("elrs-connected", elrs_connected), ("elrs-armed", elrs_armed),
                       ("elrs-noreceiver", elrs_no_receiver), ("elrs-nomodule", elrs_no_module),
                       ("elrs-settings", elrs_settings), ("elrs-edit", elrs_edit), ("elrs-bind", elrs_bind)]:
        s = Screen(theme)
        draw(s)
        s.img.save(f"{OUT}/{name}-{theme}.png")
print("done")
