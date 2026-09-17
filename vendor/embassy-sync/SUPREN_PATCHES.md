# Supren patches to `embassy-sync`

Exact `embassy-sync` **0.8.0** source from crates.io, plus RAM-residency
attributes on the wake path — no logic changes at all in this crate, unlike
`embassy-executor`/`embassy-rp`. Search `SUPREN PATCH` for every marker:

```sh
grep -rn "SUPREN PATCH" vendor/embassy-sync/src/
```

## Why this crate is vendored

Vendored specifically (and only) to add `#[unsafe(link_section =
".data.ramfunc")]` to `AtomicWaker`/`WakerRegistration`'s register/wake
methods — `AtomicWaker` backs every `Signal`/`Channel` in the firmware
(`SAMPLE_BLOCK`, `STICK_VALUES`, `CPU_STATE`, `PLAYBACK_CONTROL`,
`AUDIO_READY`/`AUDIO_FREE`, `REQUEST_QUEUE`/`REPLY_QUEUE`, all of it) and is
almost certainly the single most frequently-called cross-cutting function in
the system, more so than any individual task's own hot path. Same
measured-XIP-contention reasoning as `embassy-executor`'s scheduler patches
— see that crate's `SUPREN_PATCHES.md` and `docs/smp-adc-validation.md`.
There is no way to attach a `link_section` attribute to a function from
outside its own crate, so patching this in required vendoring it (unlike,
say, wrapping it — the attribute has to be on the actual function
definition).

## Patch inventory

### `src/waitqueue/atomic_waker.rs`

`#[inline(never)] #[unsafe(link_section = ".data.ramfunc")]` on:
- `GenericAtomicWaker::wake` / `GenericAtomicWaker::register` — the real
  logic (mutex lock + cell manipulation + `Waker::wake_by_ref`).
- `AtomicWaker::wake` / `AtomicWaker::register` — the thin one-line
  forwarders. Marked too, not left to inline: `GenericAtomicWaker`'s methods
  being `#[inline(never)]` means these forwarders would otherwise stay as
  tiny flash-resident trampolines in front of the RAM-resident real logic.

### `src/waitqueue/waker_registration.rs`

Same attributes on `WakerRegistration::wake` / `WakerRegistration::register`
— the sibling mechanism backing every `embassy_sync::mutex::Mutex` in the
firmware (`cpu_telem::LAST_CPU_SNAPSHOT`, `StorageMutation`). Lower call
frequency than `AtomicWaker`, but free to include once the crate is already
vendored for the reason above.

## Verification checklist for a version bump

1. Diff the new upstream release against this project's unpatched 0.8.0
   baseline — this crate has no functional patches to conflict with
   upstream changes, so this should almost always be a clean re-apply: copy
   the 5 attribute pairs onto the same 6 functions (`GenericAtomicWaker`'s
   two, `AtomicWaker`'s two, `WakerRegistration`'s two) in the new source.
2. `cargo xtask build-release` / `cargo xtask clippy` / `cargo xtask test`
   must all be clean.
3. Verify RAM placement didn't silently regress:
   `nm target/thumbv8m.main-none-eabihf/probe-release/supren | grep -E "AtomicWaker|WakerRegistration"`
   — every hit should be at a `0x2000xxxx` address, not `0x1000xxxx`.
4. If upstream's `AtomicWaker`/`WakerRegistration` implementation itself
   changes shape (not just this project's own version bump — e.g. a
   different internal locking strategy), re-check whether the *reasoning*
   for RAM residency still holds before just re-attaching the attributes:
   the goal is keeping the actual wake-dispatch code out of flash, not
   preserving these specific function signatures.
