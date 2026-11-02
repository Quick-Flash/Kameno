"""Builds the gallery page: firmware screen dumps, startup animation ideas
and logo studies (startup.js), as one self-contained HTML file.

usage, from the repo root:
  SUPREN_UI_DUMP=/tmp/dump cargo test --manifest-path supren/Cargo.toml -p supren-core dump_ -- --ignored
  python3 -I docs/ui-redesign/gallery/build.py . /tmp/dump /tmp/supren-screens.html"""
import base64, io, json, sys
from pathlib import Path
from PIL import Image

repo, dump, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
here = Path(__file__).parent

THEMES = {
    "tokyo": ("Tokyo Night", dict(canvas=0x001, surface=0x113, text=0xBBE, muted=0x78A, line=0x335, accent=0x69E, good=0x8B5)),
    "nebula": ("Nebula", dict(canvas=0x000, surface=0x111, text=0xFFF, muted=0xBBB, line=0x444, accent=0xFFF, good=0x9C6)),
    "paper": ("Paper", dict(canvas=0xEDC, surface=0xFFE, text=0x322, muted=0x654, line=0xDCB, accent=0x36B, good=0x362)),
    "oled": ("OLED", dict(canvas=0x000, surface=0x111, text=0xEEE, muted=0x999, line=0x333, accent=0x0CA, good=0x4D6)),
}
SCREENS = [
    ("menu", "Main menu"),
    ("games-home", "Games"),
    ("roms", "NES ROMs"),
    ("music", "Music"),
    ("settings-hub", "Settings"),
    ("settings", "Global settings"),
    ("settings-edit", "Editing a setting"),
    ("profiles", "Profiles"),
    ("stick-inputs", "Stick inputs"),
    ("raw-inputs", "Raw inputs"),
    ("hid-output", "HID output"),
    ("cpu", "CPU usage"),
    ("calibration", "Calibration"),
    ("calibration-settling", "Calibration, settling"),
    ("elrs-status", "ELRS status"),
    ("elrs-config", "ELRS settings"),
    ("elrs-armed", "ELRS armed"),
    ("elrs-command", "ELRS command"),
    ("elrs-nomodule", "ELRS, no module"),
]


def png(path):
    buf = io.BytesIO()
    Image.open(path).convert("RGB").save(buf, "PNG", optimize=True)
    return base64.b64encode(buf.getvalue()).decode()


def b64(path):
    return base64.b64encode(path.read_bytes()).decode()


screens = []
for key, (name, _) in THEMES.items():
    figs = []
    for stem, caption in SCREENS:
        p = dump / f"{stem}-{key}.ppm"
        if p.exists():
            figs.append(f'<figure><img alt="{caption}, {name}" src="data:image/png;base64,{png(p)}">'
                        f"<figcaption>{caption}</figcaption></figure>")
    screens.append(f'<div class="screens" data-theme-key="{key}"{"" if key == "tokyo" else " hidden"}>{"".join(figs)}</div>')

buttons = "".join(
    f'<button type="button" id="theme-{k}" data-key="{k}" aria-pressed="{str(k == "tokyo").lower()}">{n}</button>'
    for k, (n, _) in THEMES.items())

concepts = [
    ("orbit", "Orbit", "The quetzal climbs through a twinkling sky on an S-curve, wingbeats and wingtip trails behind it. The ring draws itself around the climb, then the wordmark lands with a small pop."),
    ("flyby", "Flyby", "It starts as a speck over a scrolling ground grid and grows until it passes overhead, shadow sliding below. A flash, then the logo with three rings rippling out."),
    ("dawn", "Dawn", "A banded sunrise sky over hills. A flock in V formation crosses it while the logo rises from behind the hills like the sun."),
    ("warp", "Warp", "Stars stream out of the centre faster and faster, the quetzal bursts out of the vanishing point, the stars stop dead and the logo rings in."),
    ("hud", "Radar lock", "A radar sweeps a reticle while a small quetzal blip crosses it. Corner brackets close in and lock, then the logo is scanned in line by line."),
    ("constellation", "Constellation", "Stars light up along the quetzal's outline and join into it. The figure fills in and takes off, and the ring draws in where it was."),
]
logos = [
    ("logo-wing", "Wingmark", "The quetzal spread over the wordmark like an arch, a horizon rule under it."),
    ("logo-orbit", "Saturn", "A tilted orbit passes behind the letters and in front of them, with a satellite riding it."),
    ("logo-hud", "Ground station", "Flight-HUD brackets and a heading scale round the wordmark; a small quetzal as the aircraft symbol."),
    ("logo-patch", "Mission patch", "A hexagon badge with the quetzal large inside and the wordmark reversed out of an accent banner."),
]
logo_cards = "".join(
    f'<article class="concept"><canvas width="240" height="320" data-concept="{k}" aria-label="{n} logo"></canvas>'
    f'<div class="meta"><h3>{n}</h3><p>{d}</p></div></article>'
    for k, n, d in logos)
cards = "".join(
    f'<article class="concept"><canvas width="240" height="320" data-concept="{k}" aria-label="{n} startup animation"></canvas>'
    f'<div class="meta"><h3>{n}</h3><p>{d}</p><button type="button" id="replay-{k}">Replay</button></div></article>'
    for k, n, d in concepts)

html = f"""<title>Supren Screens</title>
<meta name="claude:viewport-fit-sides" content="cover">
<style>
/* Layout: one theme picker drives a row of live startup concepts, then the firmware's own screen dumps. */
:root {{
  --ground: #eef0f4; --panel: #ffffff; --ink: #1b2030; --soft: #586079; --rule: #d6dae4; --accent: #3d5fb0;
  --mono: "Terminus", "JetBrains Mono", ui-monospace, monospace;
  --sans: "IBM Plex Sans", system-ui, sans-serif;
}}
@media (prefers-color-scheme: dark) {{
  :root:not([data-theme="light"]) {{ --ground: #0b0e17; --panel: #141a2a; --ink: #e3e7f2; --soft: #9aa3bd; --rule: #262e44; --accent: #7fa0ee; color-scheme: dark; }}
}}
:root[data-theme="dark"] {{ --ground: #0b0e17; --panel: #141a2a; --ink: #e3e7f2; --soft: #9aa3bd; --rule: #262e44; --accent: #7fa0ee; color-scheme: dark; }}
body {{ background: var(--ground); color: var(--ink); font: 15px/1.5 var(--sans);
  padding-block: 24px 48px; padding-left: max(16px, env(safe-area-inset-left, 0px)); padding-right: max(16px, env(safe-area-inset-right, 0px)); }}
main {{ max-width: 1180px; margin: 0 auto; display: grid; gap: 28px; }}
h1 {{ font: 600 26px/1.2 var(--sans); margin: 0; text-wrap: balance; }}
h2 {{ font: 600 18px/1.3 var(--sans); margin: 0; }}
h3 {{ font: 600 16px/1.3 var(--sans); margin: 0; }}
header p, .lede {{ color: var(--soft); margin: 4px 0 0; max-width: 68ch; }}
.picker {{ display: flex; flex-wrap: wrap; gap: 8px; }}
button {{ font: 500 14px var(--sans); color: var(--ink); background: var(--panel); border: 1px solid var(--rule); border-radius: 6px; padding: 6px 14px; cursor: pointer; }}
button[aria-pressed="true"] {{ border-color: var(--accent); color: var(--accent); }}
button:focus-visible {{ outline: 2px solid var(--accent); outline-offset: 2px; }}
section {{ display: grid; gap: 14px; }}
.concepts {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 16px; }}
.concept {{ background: var(--panel); border: 1px solid var(--rule); border-radius: 8px; padding: 14px; display: grid; gap: 12px; justify-items: center; }}
.concept .meta {{ display: grid; gap: 6px; justify-items: start; width: 100%; }}
.concept p {{ margin: 0; color: var(--soft); font-size: 14px; }}
canvas, .screens img {{ image-rendering: pixelated; display: block; max-width: 100%; height: auto; aspect-ratio: 3 / 4; }}
canvas {{ width: 100%; max-width: 360px; }}
.toggle {{ display: flex; align-items: center; gap: 8px; font-size: 14px; }}
.screens {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 18px; }}
.screens figure {{ margin: 0; display: grid; gap: 6px; }}
.screens img {{ width: 100%; }}
figcaption {{ font: 13px var(--mono); color: var(--soft); letter-spacing: 0.02em; }}
</style>
<main>
<header>
<h1>Supren screens</h1>
<p>The 240×320 RGB444 panel, drawn by the firmware itself (screen dumps from <code>cargo test dump_</code>), plus startup animation ideas and logo studies.</p>
</header>
<div class="picker" role="group" aria-label="Theme">{buttons}</div>
<section>
<h2>Startup animation ideas</h2>
<p class="lede">Every colour is snapped to the panel's RGB444. Drawing needs only scaled bitmap blits, rects, pixels, lines and circle outlines. The colour art would ship as RGB444 bitmaps; unticked, the original 1-bit art is used. Each loops and holds on its last frame.</p>
<label class="toggle"><input type="checkbox" id="touched" checked> New colour art: a painted quetzalcoatlus (sunset wings with bone, veins and spots, red crest, ivory beak) and a colour logo twice the size, with a sunset-chrome wordmark and a painted brushed ring. Untick for the original 1-bit art.</label>
<div class="concepts">{cards}</div>
</section>
<section>
<h2>Logo studies</h2>
<p class="lede">New marks around the original SUPREN wordmark, drawn at panel resolution in the current theme. Any of them could replace the ring in the animations above.</p>
<div class="concepts">{logo_cards}</div>
</section>
<section>
<h2>Firmware screens</h2>
{"".join(screens)}
</section>
</main>
<script>
window.SUPREN_LOGO_B64 = "{b64(repo / 'assets/Supren-v2.raw')}";
window.QUETZAL_B64 = "{b64(repo / 'assets/quetzalcoatlus-v2.raw')}";
const THEMES = {json.dumps({k: v for k, (_, v) in THEMES.items()})};
</script>
<script>
{(here / 'startup.js').read_text()}
</script>
<script>
(function () {{
  function pick(key) {{
    for (const b of document.querySelectorAll(".picker button")) b.setAttribute("aria-pressed", String(b.dataset.key === key));
    for (const s of document.querySelectorAll(".screens")) s.hidden = s.dataset.themeKey !== key;
    window.setStartupTheme(THEMES[key]);
    try {{ localStorage.setItem("supren-theme", key); }} catch (e) {{}}
  }}
  const touched = document.getElementById("touched");
  touched.addEventListener("change", () => window.setTouchedUp(touched.checked));
  window.setTouchedUp(touched.checked);
  for (const b of document.querySelectorAll(".picker button")) b.addEventListener("click", () => pick(b.dataset.key));
  let saved = "tokyo";
  try {{ saved = localStorage.getItem("supren-theme") || "tokyo"; }} catch (e) {{}}
  pick(THEMES[saved] ? saved : "tokyo");
}})();
</script>
"""
out.write_text(html)
print(out, len(html) // 1024, "KB")
