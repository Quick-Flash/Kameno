# Choosing a cross-task handoff primitive

This project moved several hot cross-task handoffs through three different
redesigns this session (ADC's `SAMPLE_BLOCK`, `PLAYBACK_REQUESTS`/`REPLIES`,
`AUDIO_QUEUE`), each validated on real hardware via DIAG telemetry. This doc
consolidates what was actually learned into one place, so the next time a
handoff needs tuning, the decision starts from measured fact instead of
re-deriving it from scratch or guessing. See `smp-adc-validation.md` for the
full ADC record and `embassy-smp-scheduler-plan.md` for the scheduler this
all runs on.

## The three primitives in play

| Primitive | Ordering | Lock cost | Backpressure |
|---|---|---|---|
| `embassy_sync::channel::Channel<RawMutex, T, N>` | FIFO | One `RawMutex` critical section per `send`/`receive` | Blocks producer when full (capacity `N`) |
| `embassy_sync::signal::Signal<RawMutex, T>` | Overwrite-latest (single slot) | One `RawMutex` critical section per `signal`/`wait` | None — always accepts, silently overwrites unread value |
| `heapless::spsc::{Producer, Consumer}` + `AtomicWaker` | FIFO | None — lock-free ring; only the `AtomicWaker` wake/register touches shared state | Blocks producer when full (capacity `N-1`), same as `Channel` |

`RawMutex` here is either `CriticalSectionRawMutex` (the one shared hardware
spinlock — RP2350 SIO spinlock 31 — backing *every* lock in the firmware
unless something opts out) or `embassy_rp::spinlock_mutex::SpinlockRawMutex<N>`
(a dedicated hardware spinlock, N = 0..30 all free/unused in this project).

## Decision order

1. **Does this data need FIFO ordering, or overwrite-latest?** This is a
   product question, not a performance one — get it right first, because a
   wrong answer here doesn't show up as a measurable regression until the
   system is under real load. `Signal` if a stale value should be skipped
   rather than eventually delivered (see the ADC design correction below —
   this was a real, product-affecting mistake this session). `Channel` /
   `heapless::spsc` if every value must eventually be seen in order.

2. **Is it genuinely single-producer-single-consumer, with the two roles
   fixed for the process's lifetime (never swapped, never a third reader/writer)?**
   If yes, `heapless::spsc` is available and is the cheapest option — it pays
   no lock cost at all for the payload, only for the wake notification. If
   the roles can change (e.g. anything with more than one sender) it isn't
   safe: `Producer`/`Consumer` are `!Sync` by design specifically to prevent
   accidental multi-owner misuse.

3. **What's the actual publish frequency?** This determines whether a
   dedicated `SpinlockRawMutex<N>` is worth it over the shared
   `CriticalSectionRawMutex`, for the handoffs where a lock is still in the
   picture at all (`Signal`, or `Channel` where SPSC isn't available). See
   the measured table below — this only paid off at genuinely the hottest
   handoff in the firmware (~1kHz); the same technique applied to a
   different ~1kHz signal caused a regression by an unidentified mechanism,
   and showed no benefit at a lower-frequency handoff. **Don't extrapolate
   from one result — get a real before/after `core_total` on the specific
   handoff before committing to a dedicated spinlock.**

4. **Count actual critical-section entries per logical handoff, not per
   primitive.** A single `Channel<T,1>` handoff costs one lock entry to send
   plus one to receive. Splitting that same logical handoff into two
   *separate* primitives — e.g. an "acquire a free slot" ring plus a
   "publish it" ring, to avoid copying `T` itself — doubles the lock entries
   even though each individual ring looks cheap in isolation. This is
   exactly what went wrong in the first `AUDIO_QUEUE` pool redesign (two
   `embassy_sync::Channel<u8,N>` rings instead of one `Channel<AudioChunk,1>`)
   and cost more than the eliminated copy saved. The fix wasn't a dedicated
   spinlock — it was recognizing the two rings were genuinely SPSC and
   moving both to `heapless::spsc`, which has no lock cost to double in the
   first place.

5. **Verify on real hardware, every time.** Never ship a primitive change on
   the strength of "this should be cheaper" — every real result in the table
   below came from a DIAG capture, and more than one intuition-first guess
   this session (increasing a FIFO's depth to reduce drops; assuming a
   spinlock win generalizes to a second signal) was wrong in a way that only
   showed up under measurement. Always compare `core_total = task_pm +
   scheduler_pm` per core, not `task_pm` alone — `scheduler_pm` is real CPU
   time (migration/steal accounting, wake dispatch), not overhead sitting
   outside what a primitive change is supposed to move.

## What actually happened, this session (reference table)

| Handoff | Primitive | Frequency | Why | Result |
|---|---|---|---|---|
| `SAMPLE_BLOCK` (ADC → `ADC_PROCESS`) | `Signal<SpinlockRawMutex<0>>` | ~1kHz | Hottest handoff in the firmware; overwrite-latest is a hard product requirement (never buffer stale stick input) | Dedicated spinlock: real, reproduced ~84‰ (8.4pp) combined-core CPU reduction over the shared lock. The single confirmed win from a dedicated spinlock this session. |
| `STICK_VALUES` (`ADC_PROCESS` → `DISPLAY`) | `Signal<CriticalSectionRawMutex>` | ~1kHz | Same overwrite-latest reasoning as `SAMPLE_BLOCK` | Dedicated spinlock *attempted*, same technique as above: real regression (core_total up ~30‰, display fps 45→34), mechanism never identified. Reverted, not retried without a concrete theory. Stayed on the shared lock. |
| `PLAYBACK_REQUESTS` / `PLAYBACK_REPLIES` (`audio_client` ↔ `sd_card`) | `heapless::spsc` + `AtomicWaker` | Moderate — one request/reply pair per SD read/command, not fixed-rate | Strictly lockstep protocol (each side always awaits the other's reply before sending again) — capacity-1 enqueue can never actually contend, so a lock-free ring costs nothing to be safe | Dedicated spinlock tried first at this frequency: no clear benefit. Moved to lock-free `heapless::spsc` instead — validated correct on hardware including the higher-risk mass-storage boot path. |
| `AUDIO_READY` / `AUDIO_FREE` (audio chunk pool, `audio_client` ↔ `audio`) | `heapless::spsc` + `AtomicWaker` | ~172Hz (one audio chunk every ~5.8ms) | Eliminate two full-chunk copies per handoff (build-then-copy-in, copy-out-then-play) by passing a `u8` pool-slot index instead of the `AudioChunk` value itself | First attempt used two `embassy_sync::Channel<u8,N>` rings on the shared lock: real regression (core_total ~562-572‰ vs. a ~520‰ baseline) — doubled critical-section entries cost more than the copies saved. Rebuilt on lock-free `heapless::spsc`: back to baseline (~520-530‰), no regression, copies still eliminated. |
| Everything else (`PLAYBACK_CONTROL`, `NOW_PLAYING`, `CPU_STATE`, `IO_STATE`/`UI_CONTROLS`, `RAW_IO`, `CALIBRATION_REQUEST`, `LED_COLOR`/`LED_BRIGHTNESS`, `FILE_OP_QUEUE`/`FILE_OP_REPLY`, `MUSIC_LIST_QUEUE`/`MUSIC_LIST_REPLY`, `LOG_CHANNEL`) | `Signal<CriticalSectionRawMutex>` / `Channel<CriticalSectionRawMutex>` | Low — event-driven (button presses, page transitions, occasional file ops), not fixed-rate | Never identified as a hot path in any DIAG capture this session | Untouched. Nothing here has shown up as worth tuning — don't pre-optimize these without a measurement pointing at one specifically. |

## The ADC design correction, briefly

Supren emits stick-input commands on a rigid 1kHz cadence. The original
`SAMPLE_BLOCK` design was a 4-slot FIFO built to hit a "1000 blocks/sec,
zero drops" throughput target — the wrong goal for a fixed-rate command
stream, because a FIFO that never drops a block under a worker stall instead
makes the worker fall behind and deliver increasingly stale positions late.
The fix was switching to `Signal` (overwrite-latest): the worker always
wakes to the newest sample, and a rising `adc_handoff_drops_total` under
load is the expected, healthy cost of never buffering — not a defect to
chase to zero. Any future touch of a fixed-rate handoff in this codebase
should check which of these two goals actually applies before picking a
primitive; they call for opposite designs.
