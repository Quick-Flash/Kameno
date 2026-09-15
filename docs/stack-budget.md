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

## Runtime high-water capture

Core 0 uses `cortex-m-rt/paint-stack`: reset assembly paints unused stack RAM
with `0xcccccccc` before Rust entry. Core 1 paints `SUPREN_CORE1_STACK` with
same value before `spawn_core1`. Neither path paints a running executor stack.
Keep current stack sizes. Painting adds boot cost, not recurring IRQ work.

After stress workload, halt **both cores without reset** through debugger.
Capture raw binary dumps using bounds from the exact ELF that was flashed:

- Core 0: `__sheap` (same as `_stack_end`) through `_stack_start`, exclusive.
- Core 1: address of `SUPREN_CORE1_STACK` through address plus symbol size.
  Current size is 131072 bytes; derive bounds again after every build.

With GDB attached and both cores halted, use C expression syntax:

```gdb
set language c
info address __sheap
info address _stack_start
info address SUPREN_CORE1_STACK
dump binary memory /tmp/core0-stack.bin &__sheap &_stack_start
```

For core 1, use numeric bottom/top addresses from matching `memory.map`:
`SUPREN_CORE1_STACK` row gives start and hexadecimal size. Dump with
`dump binary memory /tmp/core1-stack.bin BOTTOM TOP`. Never reuse addresses
from another build. If symbols are stripped, use matching map for core 0 too:
`__euninit` row gives bottom, RAM region end gives top.

Analyze on host:

```sh
python3 tools/stack_high_water.py /tmp/core0-stack.bin /tmp/core1-stack.bin
python3 -m unittest discover -s tools -p 'test_stack_high_water.py'
```

Tool reports contiguous painted margin and touched span, and fails below
8192-byte margin or for invalid/entirely unused dumps. Save dumps with build
revision and workload notes. Repeat after adding any interrupt priority.

Paint measures overwritten memory, not every stack-pointer reservation.
Unwritten frames or data matching paint can hide usage. Combine with function
frame report, call-chain review, and captured stack pointers; passing paint
check alone does not prove stack safety. Halted capture avoids concurrent reads
of live stack memory and adds no scan latency to ADC IRQs.
