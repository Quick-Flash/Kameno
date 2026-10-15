<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# ELRS reference review

Deep review 2026-10-14. Source read at: ExpressLRS `dd96654`, EdgeTX `65db64b`,
DeviationTX `src/protocol/crsf_uart.c`, ESP32 transmitter (`crsf.cpp`, `elrs.cpp`),
STM32 handset (`HACK_TX_V8_VIBED/include/rc/crsf.c`). ExpressLRS itself is ground
truth: it defines what module accepts. Handsets only show working client patterns.

## Scope

Supren drives ELRS receiver hardware flashed as transmitter, over plain UART:

- ELRS "RX-as-TX, **Internal**" firmware = full-duplex, separate TX/RX pins,
  uninverted 8N1. ("External" = half-duplex single pin, S.Port style; not ours.)
  ESP8285 receivers support only Internal; ESP32 receivers support both.
- Wiring per [hardware wiring](hardware-wiring.md): GPIO0 TX → module RX,
  GPIO1 RX ← module TX. Matches Internal mode.
- Half-duplex direction switching, inversion, S.Port timing windows: not needed.
  Most EdgeTX/ELRS complexity exists for those; skip it.

## What ELRS module does (ground truth)

From `src/lib/Handset/CRSFHandset.cpp`, `src/lib/tx-crsf/TXModuleEndpoint.cpp`,
`src/src/tx_main.cpp`.

**Baud.** Module autobauds. Starts 5.25 M; after 2 s without good frames cycles
`400000, 115200, 5250000, 3750000, 1870000, 921600, 2250000`, ~250 ms per step
(ESP8285 cycles list; ESP32 measures pulse widths). Handset just picks fixed
baud. Packet-rate caps by baud: 115200 → 250 Hz, 400000 → 500 Hz, others
unlimited. Need ≥ 921600 for 1000 Hz.

**Input parser.** Frame starts at `0xC8` or `0xEE`. Rejects len outside 4..64,
checks CRC8 (poly 0xD5) over type..payload. On garbage, re-aligns to next sync
byte.

**Output only follows input.** Module writes to us only right after it accepts
a valid frame from us (`handleOutput` called from `handleInput`), up to 128 bytes
per received frame in full-duplex. No frames from us → no telemetry, no sync,
no parameter replies. Telemetry rate = our frame rate.

**Connect.** First valid frame → `UARTconnected` → state `awaitingModelId`
(RF silent) until model-ID command arrives or `DisconnectTimeoutMs` passes.
Sending model ID immediately skips startup delay.

**Disconnect.** UART watchdog checks every 1 s: if good frames = 0 or
bad ≥ good, declares handset gone, stops RF timer. Receiver failsafe follows
after receiver's own timeout. **Stopping our frames therefore keeps last
channels on air 1–2 s before RF stops.** Noisy line (bad ≥ good) also
disconnects.

**Timing sync.** Module runs own RF timer at packet rate; uses latest channels
received. It measures `delta` = time from last parsed handset frame to RF send,
averaged over ~20 ms window, and every 200 ms sends:

```
C8 0D 3A EA EE 10 <rate u32 BE, 0.1 µs> <offset i32 BE, 0.1 µs> crc
```

`offset = avg_delta − 100 µs`. Handset that adds `offset` once to next period
converges to frames landing ~100 µs before each RF packet. Late frame (delta ≥
interval) forces resync. **Our send jitter must stay well under 100 µs**, or
some RF packets carry previous frame and sync keeps kicking.

**Channels frame.** Type `0x16`, 16 × 11-bit LSB-first packed (22 bytes).
Range 172..1811 = 988..2012 µs = ±100 %; 0..1984 with extended limits.
ELRS ≥ 4 extension: frame size 25 (vs 24) adds one status byte:

| bit | meaning |
| --- | --- |
| 0 | armed (when bit 1 clear) |
| 1 | arming mode CH5 (legacy: CH5 value means armed) |

Module arm state drives: dynamic power (min power while disarmed), telemetry-
off-when-armed ratio, WiFi lockout. Over the air, standard modes carry CH1–4 as
10-bit (998..2012 µs, extended range dropped) and arm flag replaces receiver
CH5 (also copied to CH14). **Arm bit is what flight controller sees as AUX1.**

**Commands.** Type `0x32`, extended header, two CRCs (inner poly 0xBA over
type..payload, outer 0xD5):

```
bind:      C8 07 32 EE EA 10 01 crcBA crc
model ID:  C8 08 32 EE EA 10 05 <id> crcBA crc
```

Model ID indexes module's per-model stored RF settings and model-match. Module
resets lose it (ESP32 keeps in RTC RAM across soft reset only) → falls back to
model 0 settings; receiver may not reconnect. Must resend after module restart.

**Link statistics.** `0x14` every `tlm-interval` (default 240 ms). On RF loss,
module keeps sending "ghost" stats and forces LQ = 0 only after up to 3 s
(scaled by prior LQ). LQ alone is slow link-loss signal.

**Parameter protocol** (module device `0xEE`, we are `0xEA`):

| frame | payload | reply |
| --- | --- | --- |
| `0x28` ping | `00 EA` | `0x29` device info: name\0, serial (`"ELRS"` = 0x454C5253), hw ver, sw ver (major/minor/rev), field count, param version |
| `0x2C` read | `EE EA field chunk` | `0x2B` entry: `EA EE field chunks_remaining` + data; concatenate chunks until remaining = 0 |
| `0x2D` write | `EE EA field value(BE, type size)` | none; re-read field |
| `0x2D` field 0 | `EE EA 00 00` | `0x2E` ELRS status: bad u8, good u16 BE, flags (bit0 connected, >bit1 warnings), message\0 |

Entry data: `parent, type|0x80 hidden, name\0`, then by type: ints
(value, min, max, default, unit\0), float (+precision, step), text selection
(`opt;opt;…\0`, value, min, max, default, unit\0), string, folder, info,
command (status, timeout ×10 ms, info\0). Command status: 1 click, 4 confirm,
5 cancel, 6 query; poll with query after `timeout`. ELRS Lua retries reads
after 0.5 s for local TX module. Field IDs change across ELRS versions; never
hardcode them.

## How other handsets do it

| | EdgeTX | Deviation | ESP32 TX | STM32 handset |
| --- | --- | --- | --- | --- |
| Link | half-dup ext / UART int | half or full | full or half, RX-as-TX nano | full, 400 k |
| Baud | user pick 115 k–5.25 M | user pick | 921600 | 400000 |
| Frames per period | exactly one; model-ID / ping / bind / Lua frame **replaces** channels | exactly one; config frame replaces channels | one; queued command replaces channels | one |
| Sync use | next period = rate + offset, once; clamp 850 µs–50 ms | same algorithm (`get_update_interval`) | rate only, offset unused | same as Deviation |
| Model ID | at init + every module dead→alive (no valid rx 500 ms) | once telemetry flows; on ID change | no | on demand |
| Arm status byte | always 25-byte frame; CH5 mode if module < 4.0 | 25-byte only if ELRS ≥ 4 and user enabled | no | no |
| RX resync | bad len/CRC → advance **1 byte**, retry | byte state machine, restart on bad len | drop to next start byte; blocking 1 ms wait | ad hoc |
| Param menu | Lua script | native (Deviation PR 1009) | native, partly hardcoded IDs | native, dynamic |

Do not copy:

- STM32 handset "recover truncated 0x2B" path accepts frames with bad CRC.
- ESP32 TX `crsfSendCommand(id, value)` hardcodes field IDs; blocking waits in
  parser.
- ESP32 TX ignores sync offset → up to one packet period of extra, drifting
  latency.

## Supren design

### Transport

Implemented: `supren/src/tasks/crsf.rs` (firmware), `supren-core/src/crsf.rs`
(protocol, host-tested).

- UART0, GPIO0/1, 8N1, no inversion. Baud is global setting `crsf_baud`
  (400 k, 921.6 k, 1.87 M, 2.25 M, 3.75 M, 5.25 M; default 1.87 M). 1 kHz is
  worst case: 921.6 k carries only ~92 B/ms back from module, so menu bursts
  back up; 1.87 M doubles headroom. Change takes effect within 100 ms; module
  re-autobauds (up to ~2 s).
- clk_peri = clk_sys, so every listed baud is reachable within ~0.3 %.
- Channels frame is 27 bytes (with status byte): 293 µs at 921.6 k, 144 µs at
  1.87 M. Every frame we send is ≤ 32 bytes = PL011 TX FIFO, so a send is one
  FIFO fill, no TX DMA. If FIFO not empty at deadline, period is skipped and
  counted (`tx_busy`).
- RX: endless DMA ring (DMA_CH8, 2 KB) from UART0 DR, drained every 2 ms.

### Tasks

Send path does not use Embassy timers. Existing ADC IRQ-executor task only
copies DMA blocks (hardware samples), yet measured 74–124 µs deadline
lateness: every Embassy timer wake goes through one shared alarm whose ISR
runs on core 0 (flash-resident, global critical section), then a cross-core
pender hop. Sharing that executor would also queue sends behind ADC poll
spikes (199–371 µs measured).

1. **Send interrupt**: TIMER0 alarm 1 (Embassy uses alarm 0), NVIC enabled on
   core 1 at P0, handler in `.data.ramfunc` (verified: no calls out of RAM).
   Absolute deadlines: `next = target + period`, period from module sync
   (`next_period`, lag applied once, clamp 850 µs..50 ms) or default (1 kHz,
   slower if baud cannot carry it). Per send: stale check, control slot or
   channels (`channels_from_axes`, AETR, stick mode), FIFO fill.
2. **CRSF worker** (SMP worker): drains RX ring, parses (bad header/len/CRC
   advances one byte), stores sync for handler, link stats, device info; runs
   module lifecycle; applies baud/stick-mode settings.

DIAG line `DIAG crsf` per report window: `late_max_us`, `late_avg_us`,
`late_over_100`, `sends`, `missed`, frame counts, `tx_busy`, `fault_silent`,
RX frames/CRC errors, module alive/version, LQ/RSSI. Pass target: late_max
well under 100 µs at 1 kHz under display/audio/USB load.

### Frame scheduling

Exactly one frame per period, as EdgeTX and Deviation do. Module timestamps
every parsed frame for sync, so extra frames in a period corrupt its delta
measurement. Control frame (model ID, ping, param read/write, bind, status
poll) **replaces** that period's channels frame. Module reuses previous
channels for one packet.

Control frames allowed only while disarmed (arm bit 0), except model ID during
connect, which also happens before arming. A reserved control-frame slot feeds the deadline handler. The CRSF worker
is the only normal producer; the display has a one-entry request channel and
retains requests until that channel accepts them. Lifecycle traffic takes
priority, and menu requests carry the connection generation.

### Channels

- Logical [-1, 1] → `992 + round(v × 819)`, clamp 172..1811. Unused channels
  992. Extended limits later only if needed.
- Always send 25-byte frame with status byte `0x02` (arm from CH5) and arm
  state in CH5 (1811 armed, 172 disarmed). ELRS 4 arms from CH5 under that
  flag; ELRS 3 ignores the byte and arms from CH5. One path, both versions,
  no version gate (EdgeTX forces this mode for pre-4 modules).
- Arm switch (ELRS settings) arms only on its off→on flip with throttle
  ≤ 5 %. Switch already on at boot, after a fault, or flipped with throttle up
  needs a fresh flip.
- CH6–CH13: two-position switches 1–4, then three-position 1–4. Switches past
  the configured counts send center.
- Actual packet rate comes from sync frame `rate`; no need to read param.

### Module lifecycle

```
NoModule ──first valid rx──▶ SendModelId ──next slot──▶ Ping ──0x29──▶ Ready
   ▲                                                                   │
   └───────────── no valid rx for 500 ms (module reset/unplug) ────────┘
```

- Keep sending channels frames (arm bit 0) while `NoModule`: module needs
  input frames to autobaud, connect and talk.
- Every NoModule → alive transition resends model ID (EdgeTX rule). Model ID
  = active profile index (64 profiles = ELRS model-match range 0..63) until
  model documents exist.
- Device info gives name, version, field count for menu.

### Telemetry and link state

- `0x14` link stats → timestamped telemetry sources (RSSI 1/2, LQ, SNR,
  antenna, RF mode, power, downlink RSSI/LQ/SNR).
- `link_valid` = link stats fresh (< ~1 s) and LQ > 0. Document that ELRS ghost
  stats delay LQ = 0 up to 3 s; Supren cannot detect RF loss faster than module
  reports it.
- Other frame types (battery `0x08`, GPS, attitude, flight mode) parsed as
  sources when consumed; ignore unknown types.

### Module config menu

Native menu built from module-reported fields, per mixing design:

- Ping → device info → read fields 1..N (chunked) → build tree from parent IDs.
  Hidden flag respected. Write → reload all fields in place after 200 ms.
- Commands (bind, WiFi, etc.) via status protocol with popup for confirm.
- Status poll (`0x2D` field 0 → `0x2E`) once per second while menu open:
  connected flag, warning flags/message.
- Memory: eight cached rows, 256 parent IDs and one streaming decoder. All
  255 nonzero field IDs and 256 chunks per entry are supported; the complete
  schema and long option lists are never assembled in RAM. See below.

### Stale frame and fault response

Finding changes mixing-design default: "stop transmitting so receiver failsafe
engages" takes 1–2 s module watchdog + receiver failsafe timeout, holding last
channels meanwhile. Faster safe action exists while sender still runs: arm bit
0 reaches FC next packet (≤ 1–20 ms).

Decided default (2026-10-14): on stale outputs/mixer fault, sender keeps
sending frames with arm bit 0 and configured throttle-safe values for 200 ms,
then stops. Sender hang itself (task dead) still relies on module watchdog +
receiver failsafe; hardware watchdog must reset MCU, and model ID resend
restores module state after reboot.

## Open decisions

1. ~~Fault default~~: decided disarm for 200 ms, then stop.
2. ~~ELRS < 4~~: decided always arm via CH5 (status byte flag), works on 3
   and 4.
3. ~~Baud~~: decided user setting, default 1.87 M.
4. ~~Receiver hardware~~: decided any ELRS receiver flashed RX-as-TX Internal;
   all support full-duplex. PA/antenna limit range vs real TX module.
5. ~~Executor~~: neither; raw TIMER0 alarm-1 interrupt on core 1. Confirm by
   DIAG lateness measurement.

## Bench checks before first flight

- Logic analyzer on GPIO0/1: frame cadence, sync convergence (offset → ~0),
  jitter under display/audio/USB load.
- Module reset and unplug: model ID resent, receiver reconnects with right
  model settings.
- Arm bit → FC AUX1; boot inhibit; disarm on fault within one packet.
- Cut Supren output: measure time to receiver failsafe.
- Config menu: bind, packet rate, power change on real module; rate change
  re-locks sync.
- Channel endpoints 172/992/1811 seen at FC as 988/1500/2012 µs.

## Implementation status (2026-10-15)

Built, host-tested, firmware builds, no-panic passes; **not run on hardware**.

- Protocol: framing, CRCs, channel packing (checked against ELRS unpacker),
  parser resync, timing/link/device-info/status/param-entry decoding, chunk
  assembly, field parsing, sync period rule.
- Send interrupt (TIMER0 alarm 1, core 1, RAM, no calls or panic paths in the
  ELF), RX DMA ring, model ID + ping lifecycle, stale → disarm 200 ms →
  silent, DIAG stats.
- Arming: CH5 + status `0x02`, arm switch with throttle-low flip rule.
  Switch channels CH6–CH13.
- Settings: `Settings > ELRS` (baud, arm switch). Own storage entity after
  HardwareSettings: adding it leaves existing settings and calibration intact.
- UI: `Menu > ELRS` status page (module, version, link, packet rate, baud,
  LQ/RSSI, arm state, module warning). Center opens the module's own settings
  tree (`elrs.lua` equivalent): folders, select/int edit, read-only
  info/text/float, commands with confirm/cancel popup. Loads only while open;
  paused while armed. Display task wakes on each reply, so loading runs at
  module round-trip speed.
- 1 kHz drift: ADC divider now has a fraction (186 + 128/256) so blocks land
  at exactly 1000 Hz. The integer divider ran 0.27 % fast and dropped a stale
  block about every 375 ms (a skipped stick sample at 1 kHz). Left: our
  crystal vs module crystal (ppm), roughly one sample slip per tens of
  seconds.


## Transport and menu revision (2026-10-15)

### Board/backend boundary

`supren-core::crsf_link::Transport` defines a wrapping microsecond clock,
nonblocking whole-frame transmission, serialized baud changes and RX draining
with explicit discontinuity notifications. The shared CRSF task contains no
UART/DMA register accesses, timer vector, peripheral numbers, FIFO capacity or
IRQ-core selection. A compile-time assertion verifies that the selected backend
can carry every outgoing frame.

The board exports its `CrsfTransport` type and owns the alarm/vector binding and
`start_crsf_deadlines_on_core`. The current Feather board chooses UART0,
GPIO0/1, DMA_CH8, TIMER0 alarm 1 and core 1. `platform/crsf_rp2350.rs` implements
the transport using a typed UART port, any Embassy DMA channel and a board alarm
configuration. UART1 and other timer/alarm selections do not require changes to
the protocol task. A different MCU supplies another `Transport` implementation
and its own deadline binding; it need not have a 32-byte UART FIFO or use DMA.
The protocol still intentionally supports one link, full-duplex CRSF and the
existing preliminary AETR/CH5/switch mapping.

The RP2350 backend serializes UART divisor changes with FIFO publication and
waits for the UART shift register to become idle. Its static RX ring is claimed
once. A service gap long enough to permit a full DMA lap at line rate discards
the uncertain bytes, resets the partial parser frame and increments
`rx_discontinuities`; UART errors do the same. The elapsed-time bound is checked
before and after copying each chunk. This is conservative loss detection, not
an exact count of overwritten bytes. It adds no DMA lap ISR or additional ring
RAM. Other backends may report discontinuities using hardware byte counters.

### Connection, arming and request ownership

A new session inhibits arming and invalidates old menu requests/responses.
The handler records the session only after accepting its model-ID frame for
transmission. The worker then requests fresh device information before enabling
arming; the arm switch must be observed off and then on again with low throttle.
Changing the arm-switch selection also requires a new flip.

This barrier is not a model-ID acknowledgement: the
[ELRS model-ID handler](https://github.com/ExpressLRS/ExpressLRS/blob/master/src/lib/tx-crsf/TXModuleEndpoint.cpp)
applies the command without returning an acknowledgement. Successful local
transmission followed by device information establishes ordering and renewed
module communication; it cannot prove that a particular model-ID command
survived a noisy UART. Likewise a module reset too brief to cross the 500 ms
liveness timeout may not be identifiable as a new connection. Confirm actual
module/receiver behavior on the bench.

The deadline handler monitors ADC publications, the CRSF worker heartbeat and
successful switch acquisition. Cached GPIO fallback values never refresh the
switch timestamp. A required second expander that is absent or stops answering
therefore cannot keep the arm input alive. After a freshness fault, disarmed,
low-throttle channel frames take priority over control traffic for 200 ms,
followed by silence. A versioned arm latch prevents a worker preempted by that
fault from restoring its earlier armed decision. The worker requires a fresh
switch flip after observing the fault epoch.

The control slot reserves its storage atomically before writing. Failed backend
acceptance retains the published frame. Menu reads, writes and command actions
remain pending until their request channel accepts them; command replies and
chunk reads use bounded retries. Arming discards pending menu traffic and
prevents new edit/command actions, so a command entered while armed is not saved
for later disarm. Reconnects and profile changes invalidate cached menu state,
even when module name and field count are unchanged.

### Menu memory and scaling

The module is the backing store. The handset retains eight projected rows and
one streaming parameter decoder, with a compile-time limit of 2 KB for the
entire menu object (the first ARM release map measured 1,736 bytes). Pagination
supports all 255 nonzero field IDs. Parent IDs allow returning from nested
folders without retaining their full descriptors. A page scans parameter IDs
and retains only the matching rows plus a next-page indication. Returning to a
page rereads it; this trades UART traffic and navigation latency for bounded RAM.

A parameter can span all 256 wire chunks (up to 14,336 payload bytes). The decoder
consumes the full stream while projecting display-sized names, units and info;
clipped text ends in `...`. It does not allocate a buffer proportional to entry
size. Unknown field types remain visible as unsupported. Read/parse failures and
command timeouts produce an explicit notice instead of silently dropping data.

Selections retain one label and the nearest nonempty previous/next wire indices.
The first pass discovers the module's selected value; when necessary a second
pass fetches that label. Each editing step rereads the parameter for the requested
label. Hidden/empty options preserve their original wire indices. This supports
hundreds of long labels with constant RAM, at the cost of a round trip per step;
rapid navigation waits for the current step rather than building a request queue.
Integer/select edits and command actions remain supported; text/float fields
remain read-only. The streaming/chunk rules were cross-checked against the
[ELRS Lua client](https://github.com/ExpressLRS/ExpressLRS/blob/master/src/lua/elrs.lua)
and [CRSF parameter specification](https://github.com/tbs-fpv/tbs-crsf-spec/blob/main/crsf.md#chunks).

### Regression and bench coverage

Host regressions cover concurrent control producers, retained busy sends,
preempted-worker disarm, connection/profile/baud barriers, freshness wraparound,
all 255 field IDs, nested folders, all 256 chunks, large option lists, original
option indices, rejected writes/confirmations and bounded failures. Hardware
validation is still required: cadence and sync convergence under load, baud
changes, rapid/slow resets, profile model match, expander disconnects, ADC/worker
stalls, and actual command/menu behavior. No hardware deployment is performed by
this revision.

Validation completed for this revision: 206 `supren-core` unit/integration tests,
67 `supren-protocol` tests, full `cargo xtask clippy`, format and license checks,
and shipping plus diagnostics `cargo xtask no-panic` all pass. The final release
UF2 was regenerated without flashing. Both proof ELFs and the final release
handler disassembly contain no calls out of the RAM interrupt handler; the
release map records the menu object at 1,736 bytes. The release stack report
also flags a 10,368-byte frame in the SD task, above the 8,192-byte goal; that
function's source is outside this revision. Hardware bench coverage remains
pending.
