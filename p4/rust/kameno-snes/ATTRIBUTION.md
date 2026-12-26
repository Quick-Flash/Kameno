# Attribution

`kameno-snes` is a fork of [snesemu](https://github.com/emuforge/snesemu) at commit
`953f345223b5223a1962f007b2f13f0fb60480ed`. Both are MPL-2.0. The people of snesemu have no part in this fork:
report its problems here.

It has these crates of snesemu as modules: `snes-65816` (`cpu`), `snes-spc700` (`spc`), `snes-dsp` (`dsp`),
`snes-ppu` (`ppu`), `snes-sa1` (`sa1`), `snes-dsp1` (`dsp1`) and `snesemu-core` (the rest). Its ported
SPC7110 code and the GPL chips of its apps are not here.

## What was changed

- One `no_std` crate without dependencies on forge, and without savestates.
- The game runs on one core and gives a log of what it wrote to the picture chip. `Painter` draws that on
  the other one, with the SIMD instructions of `kameno-pie`. `SoundSide` makes the sound there too.
- `cpu/stretch.rs` runs common instructions in a row, without the bus.
- The CX4, the S-DD1 and the GSU (Super FX) are new, and written from the documents that their modules name. The
  programs of the CX4 and the GSU can be translated for the processor that runs this (`cx4/jit.rs`, `gsu/jit.rs`).
- Shortcuts that are a little less exact, all off with `Console::set_exact`: both processors of an SA-1
  cartridge run in longer turns, and waits are passed.

## What it rests on

snesemu was written from public documents. The comments of each module name them. The most used ones:

- **fullsnes** by Martin Korth (nocash), <https://problemkaputt.de/fullsnes.htm>.
- **The Super Famicom Development Wiki,** <https://wiki.superfamicom.org/>, based on **anomie's** documents.
- **The SNESdev Wiki,** <https://snes.nesdev.org/wiki/>.
- **anomie's S-DSP document,** with jwdonal's updates,
  <https://gist.github.com/nyanpasu64/a0d916ce6924912a7116682bf778e9a0>.
- **The W65C816S data sheet** of the Western Design Center, and **Bruce Clark's** pages on the 65C816,
  <http://www.6502.org/tutorials/65c816opcodes.html>.
- **Kris Bleakley's "SPC700 Commands".**
