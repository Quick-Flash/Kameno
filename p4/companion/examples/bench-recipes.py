# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Time full photo imports and check final recipe text against printed cards."""

from difflib import unified_diff
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory


def check(card, expected):
    result = run(["cargo", "run", "--quiet", "--release", "--no-default-features",
                  "--example", "frame-cli", "--", "recipe", card],
                 capture_output=True, text=True)
    if result.returncode:
        raise SystemExit(result.stderr)
    timing, _, recipe = result.stdout.partition("\n\n")
    print(card.stem, timing.split(";")[0].lstrip("("), flush=True)
    actual = recipe.strip()
    if actual == expected:
        return True
    print("\n".join(unified_diff(expected.splitlines(), actual.splitlines(),
                                 "expected", "read", lineterm="")))
    return False


oats = """Oat Biscuits

Ingredients
- 1 1/2 cups oats
- 1/2 cup butter
- 2 tbsp honey
- 1 tsp salt

Steps
1. Mix everything.
2. Bake at 350 F for 12 minutes."""

cake = """Lemon Cake

Ingredients
- 1 1/2 cups flour
- 3/4 cup sugar
- 1/4 tsp salt
- 2 eggs

Steps
1. Mix well.
2. Bake at 375 F for 25 minutes."""

with TemporaryDirectory() as directory:
    root = Path(directory)
    card = root / "upright.png"
    run(["magick", "-background", "white", "-fill", "black", "-font", "DejaVu-Sans",
         "-pointsize", "36", """label:Oat Biscuits
1½ cups oats
1/2 cup butter
2 tbsp honey
1 tsp salt
Mix everything.
Bake at 350°F for 12 minutes.""", "-bordercolor", "white", "-border", "40", card], check=True)
    run(["magick", card, "-rotate", "270", root / "side.png"], check=True)
    run(["magick", card, "-rotate", "180", root / "inverted.png"], check=True)
    run(["magick", "-size", "3000x2000", "xc:#dadada", card, "-gravity", "southeast",
         "-composite", root / "edge.png"], check=True)
    run(["magick", "-background", "white", "-fill", "#868686", "-font", "DejaVu-Serif-Italic",
         "-pointsize", "30", """label:Lemon Cake
1 1/2 cups flour
3/4 cup sugar
1/4 tsp salt
2 eggs
Mix well.
Bake at 375 F for 25 minutes.""", "-bordercolor", "white", "-border", "35",
         "-blur", "0x0.8", "-rotate", "2", root / "faint.png"], check=True)
    passed = sum(check(root / (name + ".png"), cake if name == "faint" else oats)
                 for name in ("upright", "faint", "side", "inverted", "edge"))
    print(f"{passed}/5 exact matches")
    raise SystemExit(passed != 5)
