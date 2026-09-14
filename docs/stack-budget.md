# Task stack budget

Firmware uses 8 KiB as target maximum for one synchronous function frame.
This limits stack consumed while an async task is being polled. It does not
count future storage or static game state.

Render command buffers use a 48 KiB statically allocated scratch arena,
serialized by an atomic owner flag. Large `CommandSink<N>` arrays therefore do
not consume task stack. One render call owns arena; nested render calls are not
allowed.

Run:

```sh
cargo xtask build-release
```

Build prints explicit `sub.w sp, sp, ...` reservations, sorted largest first,
and counts frames over 8192 bytes. Report is non-fatal so work can proceed in
small passes. Fix largest application frames first; compiler/runtime frames
and hardware drivers may need separate treatment.

Probe builds retain symbols for mapping report addresses:

```sh
cargo build -Z build-std=core -p supren \
  --target thumbv8m.main-none-eabihf \
  --no-default-features --features board-feather-rp2350 \
  --profile probe-release
```

Then map an address with `llvm-addr2line -fip -e target/thumbv8m.main-none-eabihf/probe-release/supren ADDRESS`.
