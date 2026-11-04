# Supren patches to `embassy-rp`

Exact `embassy-rp` **0.10.0** source from crates.io, plus three small,
targeted patches. Search `SUPREN PATCH` for every inline marker:

```sh
grep -rn "SUPREN PATCH" vendor/embassy-rp/src/
```

## Patch inventory

### `src/executor.rs`

- `Executor::run_with_startup` gives a temporary startup scope access to the raw
  worker before the outer run loop starts. `run` delegates to it. Supren's optional
  `stack-startup` mode uses this scope to run boot alongside ordinary tasks, then
  return boot's future stack frame while retaining permanent control/timer storage.
  The existing WFE loop and interrupt executor are unchanged.

Mirrors `embassy-executor`'s own `platform/cortex_m.rs` patch (see that
crate's `SUPREN_PATCHES.md`) — both had to change together, since
`embassy-rp`'s `Executor` wraps `embassy_executor::raw::Executor` directly:

- `Executor::new()` delegates to a new `Executor::new_for_core(core: u8)`,
  which calls the new `raw::Executor::new_for_core(pender, core)`
  constructor (added in the `embassy-executor` fork) instead of
  `raw::Executor::new(pender)`. This is how each worker executor registers
  which physical RP2350 core it is, for `embassy-executor`'s `IDLE_TABLE`.
- The thread-mode run loop's `poll(); wfe();` became
  `if self.inner.poll() { wfe(); self.inner.clear_idle(); }`, following
  `raw::Executor::poll`'s new `bool` return contract (see that crate's doc).
- `InterruptExecutor::on_interrupt`'s bare `executor.poll();` became
  `if executor.poll() { executor.clear_idle(); }` for the same reason —
  though in practice affine/interrupt executors always return `false` here
  (`worker_core: None` in the `embassy-executor` fork), so this is currently
  a no-op branch kept for contract correctness, not a behavior change.

### `src/flash.rs` — `in_ram`'s CORE1 pause/resume handshake

Stock: `pause_core1()`, then a `critical_section::with` block runs the RAM
operation, then `resume_core1()` — with no protection against CORE0's own
interrupts firing mid-handshake.

Patched: the entire pause → operation → resume sequence is wrapped in
`cortex_m::interrupt::free(|_| { ... })`. Reason (from the inline comment):
this project's `executor-interrupt` feature enables CORE0's SIO FIFO IRQ. If
that IRQ fires while CORE1 is paused and tries to enter *its own* pause
handshake logic (e.g. via a nested flash operation or the pause protocol's
own wait loop), both cores deadlock — one waiting on a PAUSE
acknowledgement the other can't send because its interrupts are also
disabled waiting on something else. Masking CORE0's local interrupts across
the *entire* handshake, including the resume reply, prevents the IRQ from
ever being in a position to consume a PAUSE/RESUME acknowledgement.
Deliberately does **not** acquire the cross-core critical-section lock
before calling `pause_core1()` — CORE1 could already be waiting for that
same lock with its own interrupts disabled, which would deadlock invoking
this from CORE0 in the first place.

### `src/flash.rs` — XIP read configuration survives flash writes

Stock: `write_flash_inner` (RP235x) ends with the bootrom's
`flash_enter_cmd_xip`, which installs the bootrom's own generic XIP read
setup and discards whatever QMI window-0 read configuration the firmware
had. Any tuning of flash reads was silently lost after the first flash
erase/program (settings save, game save).

Patched:

- New `XipReadConfig` (`M0_TIMING`, `M0_RFMT`, `M0_RCMD`) with
  `current()`, and `pub fn set_xip_read_config(cfg)`, which installs a
  config inside `in_ram` (CORE1 paused, interrupts off, flash DMA drained).
- The RAM-resident `apply_xip_read_config` writes the registers. A config
  without a command prefix (continuous-read mode) is entered by one
  uncached read with the prefix first; if the flash is already in
  continuous mode, one read with mode bits `0x00` takes it out first.
- `write_flash_inner` saves `XipReadConfig::current()` before the bootrom
  calls and reapplies it after `flash_enter_cmd_xip`.
- `try_xip_read_config(cfg, check_bytes)` for configs that may not read
  reliably: a RAM-resident routine checksums flash through the uncached
  alias, applies `cfg`, checksums again, and reinstates the previous config
  on mismatch before returning to flash code.

Used by `supren/src/platform/flash_timing.rs`.

## Verification checklist for a version bump

1. Diff the new upstream release against this project's unpatched 0.10.0
   baseline to see what changed upstream — the `raw::Executor::new_for_core`
   dependency in particular will break loudly (compile error) if
   `embassy-executor` hasn't been bumped and re-patched first; bump that
   crate before this one.
2. Re-apply all patches above to the new tree.
3. `cargo xtask build-release` / `cargo xtask clippy` / `cargo xtask test`
   must all be clean.
4. Flash and confirm boot succeeds with the flash pause/resume handshake
   exercised (any settings write / game-data save path touches `in_ram`) —
   this patch exists specifically to prevent a real deadlock this project
   hit, so don't skip a real hardware check here even though it's hard to
   cover with a host test (it depends on CORE0's actual IRQ being enabled).
5. After a settings write, the `DIAG flash` line (diagnostics builds) must
   still show `flash_timing`'s configuration, not the bootrom's.

## Thread executor `worker_loop` in RAM (`src/executor.rs`)

`Executor::run_with_startup` is generic over its startup closure, so its
monomorphizations (and the outer `poll(); wfe; clear_idle()` loop inside them)
lived in XIP flash. The loop now calls a non-generic
`#[inline(never)] #[link_section = ".data.ramfunc"] fn worker_loop`, so the
per-wake loop on both cores runs from SRAM. Startup stays in flash. Verify:
`nm` shows `embassy_rp::executor::thread::worker_loop` at `0x2000xxxx`.
Measured in `docs/static-dual-core-scheduler.md` ("Follow-up: RAM placement").

## Critical-section statistics (`cs-stats` feature, `src/critical_section_impl.rs`)

Off by default; Supren's `diagnostics` feature enables it. Counts per-core
outermost acquisitions and failed spinlock-31 `try_claim` attempts, updated
only while holding the lock with interrupts disabled (plain load/store, no
RMW). `critical_section_stats(core)` is re-exported from the crate root.
Shipping builds compile none of it.

