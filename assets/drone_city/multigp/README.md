# Original MultiGP layouts

These are independent transcriptions of published course dimensions and route
annotations, not imports of StickTime's enlarged/adapted gallery files.
`originals.json` records the primary publication URLs and downloaded SHA-256
hashes. Feet convert to metres at exactly 0.3048; the scene scale is **1.0**.
Translation centers each course in the field without changing its dimensions.

Included layouts:

- **UTT v003**: the original Universal Time Trial track; 5 x 5 ft clear gates.
  The PDF is hosted under a 2017 URL but identifies the design as v003/2015.
  Its rules mandate gate sequence; the suggested curved line is guidance.
- **2025 GQ Ursa**: stake positions transcribed from the official imperial
  survey, with the published 3D route, tower, hurdle and flags. The same-direction
  gate pair retains the overhead power-loop return rather than a split-S.
- **2026 CDRA**: 2025-26 collegiate qualifier, published stake dimensions,
  7 x 6 ft gates and 8 ft poles; full flag orbits return through the same gate.
- **UTT 2 Tsunami**: five 5 x 5 ft gates; the original 92 ft straights and
  16 ft separation between the reversing middle gates.
- **UTT 3 Bessel Run**: five 5 x 5 ft gates, retaining the 92/69/23 ft
  spacing and each numbered gate's required direction.
- **UTT 4 High Voltage**: five 5 x 5 ft gates on the published 46 ft grid,
  including the 138 ft span between the timing gate and gate 5.

The UTT 2-4 source PDFs include their equipment rules (page 2) and the original
numbered placement diagrams (page 3). Their red lines are measurement aids;
the preview guide follows a separate authored route. The newer qualifier plans
remain candidates for a future pass through their vertical-route requirements.

Generate or verify the checked-in Rust scene data offline:

```sh
python assets/drone_city/build_race_field.py
python assets/drone_city/build_race_field.py --check
```

Select **RACE FIELD**, then a course. Only the selected course's physical frames
are rendered and collide. Fly, Race, previews and records share the selection.
Existing worlds are unchanged. Course records are separate.

The guide line is an authored smooth suggested flight path, not a surveyed
trajectory. Required loop sections include an intermediate crossing plane so
simply weaving between the gates cannot satisfy the race. Each plane covers
the whole side the loop must pass (from the flag outward, or over both gate
tops for the power loop) from the ground up: a real line need not thread a
narrow hidden window. The route test flies every course off its line too. These planes enforce
the route, not an exact aircraft attitude or roll angle. Flag timing areas are
virtual; their small highlighted markers indicate the intended side to pass.
The hurdle blocks the area below its top. Physical frames use a modeled 40 mm
pipe thickness, rounded by the engine's normal geometry quantization. Published
maximum gate dimensions and minimum pole heights are used where allowed.

Gate frames are 10 cm bars, standing outside the published clear opening so
the aperture keeps its size. Bare 40 mm pipe shrank below a pixel at race
distance. The renderer also draws every gate of the course as a thin outline
along its bars: hidden inside the bars up close, it keeps distant gates in
sight. Flags carry a feather flag. Every course shares the surroundings:
mowed stripes over the field, a pit row of pop-up tents and a ring of pine
trees (`scenery()` in the build script), inside the usual boundary cage.

This recreates the course layouts, not the competition venue, wind, inflatable
fabric deformation, electronic timer behavior or an officially certified event.
The normal simulator drone collision radius still applies. Further gallery
courses should only be added after checking their original plans; dividing an
adapted layout by 1.7 cannot restore its altered route.
