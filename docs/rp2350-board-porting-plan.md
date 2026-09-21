# RP2350 board-porting plan

## Goal

Make a similar RP2350 board supply only hardware description: pin map,
peripheral/PIO/DMA allocation, defaults, and supported capabilities. Board code
must not define Embassy interrupt bindings, scheduler topology, core-1 startup,
or Supren's standard task list.

This is an ownership refactor. Preserve Feather behavior, task names, runtime
settings, and memory use while moving responsibility to correct layer.

## Implementation status

Stages 1 through 4 are complete for Feather:

- `platform/rp2350` owns interrupt bindings, storage initialization, core-1
  state, CPU accounting, and RP2350 USB task declaration.
- `runtime/radio_profile` owns normal and mass-storage task topology.
- Feather constructs resources and calls `run_normal` or `run_mass_storage`.
- Shared tasks use `board_settings`; `boards` exposes boot entry points only.
- Feather hardware smoke passed after extraction.

Stage 5 is deferred until a real second board and its wiring exist. Stage 6 is
also deferred: one board has no duplication to remove. Do not add a board
declaration macro before that evidence exists.

## Current problem

`boards/feather_rp2350.rs` currently owns three unrelated concerns:

1. Feather-specific hardware wiring and settings defaults.
2. RP2350 platform boot: `Irqs`, core-1 stack, interrupt executor, CPU monitor.
3. Supren radio task profile: normal and mass-storage task topology.

New boards must copy all three, then carefully edit one large function. That
makes scheduler policy and task accounting board-specific by accident.

## Target ownership

```text
board module
  owns: typed peripheral moves, pin map, PIO/DMA allocation, board defaults
       |
       v
platform/rp2350
  owns: Irqs, core-1 executor/stack, ADC interrupt executor, CPU accounting
       |
       v
runtime/radio_profile
  owns: normal and mass-storage task topology, task names, shared channels
```

### Board module owns

- `embassy_rp::Peri` token movement and pin claims.
- Board defaults, fixed wiring, and board-supported features.
- Construction of already-owned driver/resource values.
- Board-local `extend_registry!` invocation until a second board proves a
  common schema.

### Shared RP2350 platform owns

- `Irqs` and required interrupt bindings.
- `CPU_STATE`, task/core counts, and CPU-monitor task definition.
- Core-1 stack, stack guard, executor startup, and ADC interrupt executor.
- USB task definition for RP2350 USB.

### Shared radio profile owns

- Playback channel and audio-pool creation.
- Standard normal-mode task list and task names.
- `spawn_all_tasks_core!` and `spawn_core1` sequence.
- Core-1 ADC, ADC_PROCESS, and SD_CARD topology.
- Mass-storage temporary handles, file-operation stub, and boot-mode sequence.

## Constraints

Embassy peripheral tokens are concrete move-only types. A runtime pin table
cannot safely construct `PIO`, `DMA`, `I2C`, USB, or typed function pins.
Do not erase those tokens into dynamic traits or create a fully data-driven pin
router.

Boards construct resources explicitly. Shared runtime consumes them exactly
once. This preserves compiler-checked pin and DMA ownership.

`extend_registry!` runs once per binary and generates concrete `AppCache`.
Do not make settings generic during first extraction.

## Initial resource boundary

First extraction supports Feather's existing radio topology exactly:

```rust
pub struct NormalResources {
    pub usb: UsbResources,
    pub display: DisplayResources,
    pub mcp23017: Mcp23017Resources,
    pub neopixel: AnyWs2812,
    pub audio: AudioResources,
    pub sd: SdResources,
    pub adc: AdcResources,
    pub rm2: Option<Rm2Resources>,
    pub core1: Core1Resources,
}

pub struct MassStorageResources {
    pub usb: UsbResources,
    pub sd: SdResources,
}
```

Fields use current concrete or already-erased driver types. Do not generalize
PIO allocation in this pass. Boards needing different I2S/RM2 PIO types are a
later measured extension.

Platform storage initialization must consume `FLASH` and its DMA token before
board resource construction reads persisted hardware settings:

```rust
pub async fn boot_normal(spawner: Spawner, p: Peripherals) {
    rp2350::initialize_storage(p.FLASH, p.DMA_CH2).await;
    let resources = build_normal_resources(p);
    radio_profile::run_normal(spawner, resources);
}
```

`build_normal_resources` is board-specific. `run_normal` is not.

## Migration stages

### 0. Record Feather baseline

Record normal and mass-storage behavior before moving code:

- 13 registered normal-mode task names and CPU-stat accounting.
- Core-1 order: ADC interrupt worker, ADC_PROCESS, SD_CARD.
- Diagnostic RAM and stack report.
- Normal boot and mass-storage boot hardware smoke results.

### 1. Extract RP2350 platform statics

Create `platform/rp2350/runtime.rs`. Move `Irqs`, `CPU_STATE`, task/core
counts, core-1 stack/guard, `EXECUTOR1`, `ADC_EXECUTOR`, CPU-monitor task, and
USB task declaration from Feather.

Tasks import platform `Irqs` rather than `crate::boards::Irqs`. Keep temporary
re-exports while call sites move.

### 2. Extract normal-mode radio profile

Create `runtime/radio_profile.rs` containing current normal task list and
core-1 startup sequence. Introduce `NormalResources`; Feather's existing
peripheral setup fills it, then calls `run_normal`.

No task gets added, removed, renamed, or newly made optional in this stage.

### 3. Extract mass-storage profile

Create `run_mass_storage(spawner, MassStorageResources)`. Move temporary task
handles, file-operation stub, boot-mode reset, and USB MSC launch there.
Feather provides only concrete USB/SD resources.

### 4. Stabilize board-settings facade

Expose selected-board settings through `board_settings` names instead of broad
`boards` re-exports. Tasks use this stable facade for `AppCache`, settings
dispatch, and hardware snapshots. Keep `HardwareSettings` board-local.

### 5. Prove design with a second RP2350 board

Add a compile target for a board with real variation. Record every variation:

- absent RM2 or MCP23017,
- fixed instead of configurable pins,
- differing ADC channel count,
- differing PIO/DMA allocation,
- differing SD or USB wiring.

Only then decide what belongs in common settings and resources.

### 6. Add board declaration macro only if duplication remains

If two boards repeat defaults and resource declarations, add a narrow macro:

```rust
define_rp2350_radio_board! {
    name: ExampleBoard,
    defaults: ...,
    build_resources: build_normal_resources,
}
```

Macro must not conceal typed pin movement or invent runtime pin routing.

## Capability policy

Task capability is compile-time policy. A board without RM2 should eventually
select a profile that omits RM2 task registration, rather than permanently
spawning a disabled task with `None` resources.

First extraction keeps Feather's 13-task profile unchanged. Capability-specific
profiles wait until resource extraction centralizes registration and a second
board proves required differences.

## Validation gates for every stage

- `cargo xtask test`
- `cargo xtask clippy`
- `cargo xtask build-diagnostics`
- `git diff --check`
- Same Feather normal-mode task names/count in diagnostics.
- No unexpected RAM or stack growth in linker/stack reports.
- Hardware smoke: display, MCP input, ADC, SD/audio, USB, RM2 present,
  RM2 absent, and mass-storage boot.

## Non-goals

- Cross-MCU abstraction.
- Dynamic trait-object peripheral ownership.
- Generic runtime pin router.
- Changing Feather defaults or persisted settings layout during extraction.
- Changing SMP scheduler behavior, task affinity, or boot ordering.
