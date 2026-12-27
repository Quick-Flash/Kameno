<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Recipe photos read by language models on the device (2026-12-25)

- Replaces PP-OCRv6 and the line-by-line check. `core/ai` is our own Rust
  engine for GGUF files: 4 and 8-bit products (NEON with or without `sdot`,
  AVX2, plain), Qwen3.5's gated delta net and attention, the vision part, and
  its tokenizer. llama.cpp served only to compare results on a PC.
- `core/scan.rs` runs two models one after the other, both Apache-2.0:
  LightOnOCR-3 0.8B writes down each photo, Qwen3.5 2B gives each line a label
  (title, note, part, ingredient, step, junk). The second cannot invent text.
  `sort::assemble` overrules labels that the writing itself settles, and builds
  the recipe.
- Words the reader is less than 60% sure of mark their line in the editor,
  with up to 4 other readings to tap and "It's right". For those the reader
  finishes the word from each likely beginning (12 words a photo at most);
  readings that say the same ("Juice", "juice"; "tsp", "teaspoon") are no
  doubt.
- Brightness changes more across lines of text than along them, which tells
  whether a photo lies on its side. Only when that is not clear is a photo with
  many doubtful words read again on either side. A card on a table is cut out
  first, so that it gets all the pieces, and made as light and dark as it can
  be, which helps with pencil.
- The sorter also settles doubtful words (`scan::settle`): of the reader's own
  readings it takes the one likeliest by its looks and by what makes sense
  there ("emlana" was "molasses", "heat" was "beat"). Never for amounts or
  measures.
- Tables are put in reading order (`scan::rows`): a row is one ingredient when
  amounts have their own column, else one column follows the other. Several
  ingredients on one line are taken apart (`sort::apart`).
- Measured on 12 photos of 10 handwritten and typed cards: 8.9% of the words
  wrong or missing, 10.5% before this, 33.6% with PP-OCRv6. Clear writing 0-5%, pencil and scrawl
  16-30%. 21 printed or typed recipes from the US National Archives come out
  nearly without a mistake.
- A photo is read as at most 1000 pieces: with 750 a 1/3 became 1/2 on a test
  page, 1300 read no better.
- Speed, on 8 threads of a Ryzen 7900X: a card in 9.1 s (was 14.8), one in bad
  light in 9.2 s (was 35), 1.37 GB at most (was 1.62). Weights are multiplied by
  4 vectors at a time, 16 rows with 16 vectors before the next. What the sorter
  is told is the same each time, so its state after that is kept in a file of
  29 MB (`recipe-asked-*`).
- Tried for accuracy, no better: 8-bit weights for the reader, more or fewer
  pieces, evening out the light, Qwen3.5 2B, Qwen3-VL 2B and GLM-OCR as readers
  (13-14% wrong where this one has 11%), the surest of several readings, a
  choice between letters A to F for doubtful words. A vote of six readings:
  12.8% for 14.5%, at six times the time.
- Tried and dropped, for misreading: one scale for 256 values instead of 32
  (wrong labels); leaving blank pieces out, also only those far from any
  writing (columns merged, words lost).
- Smaller sorters (Qwen3.5 0.8B) label at random. `rten` cannot load these
  models.
- Links stay with `core/web.rs`, without a model. On 11 pages the model found no
  more where the import works, and took other recipes' titles and comments.
- Not measured: the time on a real phone.
