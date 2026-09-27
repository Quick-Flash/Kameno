# Shared game input

`supren-games::input` owns `GameControls`, `RawButtons`, `ButtonAction`,
`EncoderAction`, menu rules, console button encoding and event consumption.
All registered games receive this same hardware-independent snapshot through
`GamesHost::handle_input`; game code does not read GPIO or `UIControls`.

## Input path

1. Firmware decodes configured physical buttons into `UIControls`.
2. Renderer converts that snapshot to `GameControls` and adds `now_ms`.
3. Generated games host dispatches it to current game's session.
4. Session handles menus or feeds logical controls into its game engine.

Game adapters import controls from `supren_games::input` (or `crate::input`
inside games crate). There is no second controls definition in `plugin`.

## Held buttons and events

- `raw` contains current logical button levels. Use for movement and held actions.
- `ButtonAction` contains discrete pulses. `None` between pulses does **not**
  mean button was released.
- `pressed_or_repeated()` includes `Pressed`, `Held`, `HeldRepeating`.
  Games deliberately using other repeat rules retain their rule.
- Buffered sessions call `clear_events()` after consuming input in a simulation
  tick. Held levels and timestamp survive; events cannot fire again on catch-up.
- Original engines may still keep previous-frame masks and their own repeat
  timers. These implement game simulation timing, not physical button mapping.

## Console adapters

`RawButtons::pico8_bits()` defines left/right/up/down/A/B as bits 0–5.
`RawButtons::tic80_bits()` defines up/down/left/right/A/B/X/Y as bits 0–7.

Every PICO-8 adapter uses shared encoding, including Mario's dormant adapter.
Port-specific exceptions remain explicit: Blood Moon adds Start at bit 6;
PICO-2048 ignores A; Balmung ignores X. These preserve existing controls.
Arduboy and native games consume same snapshot using their own gameplay actions.

`raw_for_menu(menu_active)` adds encoder navigation and Center confirmation only
inside self-managed menus. Shared menus use `menu_previous`, `menu_next`,
`confirm_pressed`, `cancel_pressed` and `pause_pressed`.

## Later: per-game bindings

Current change consolidates input; it adds no bindings UI, settings or RAM tables.
When adding remapping:

- Implement translation in this module, before gameplay reaches port adapters.
  Move event and held state together for every bound action.
- Keep fixed menu/navigation commands separate from remapped gameplay. Host
  dispatch includes menus, so blindly remapping whole session input would also
  change Confirm/Back. Preserve those commands before applying gameplay bindings.
- Use game's identity to select its bindings; expose actions with game-specific
  names such as Jump, Dash or Attack in mapping UI.
- Apply binding changes at a released-button boundary, or reset held/previous
  state, to prevent phantom presses and stuck actions.
- Persist bindings only when that feature is implemented. Default bindings must
  reproduce today's mappings and existing save schemas need an explicit migration.

Regression tests cover console layouts, continuous holds between event pulses,
menu-only overrides and event consumption. Existing game tests cover adapters and
state-specific menu behavior.

## Shared session behavior

`ui::controls` consumes canonical `GameControls` for repeated menu behavior:

- `edit_initials`: A–Z wrapping and cursor bounds for Snake, Uncle Worm, Tetris,
  native 2048 and PICO-2048. Games submit their own scores.
- `edit_options`: snapshot/edit/confirm/cancel for Snake, Uncle Worm, Tetris and
  Minesweeper. Back remains final row; each game adjusts its own option type.
- `select_slot`: Celeste and Celeste 2 save-picker navigation. Games own checkpoint
  serialization and keep empty load slots open.

`ui::pause::handle_input` shares Resume/Restart/Quit navigation across Snake,
Uncle Worm, Tetris, Minesweeper, native 2048 and Block Dude. Navigation runs before
confirmation; Back resumes from every row. Games own restart and quit cleanup.

`frame_clock::due_frames` handles fixed deadlines for 13 game loops. It keeps each
caller's frame interval, waits one frame on initialization, caps catch-up at four,
and drops remaining backlog after a stall. Games still consume input and update
state once per simulation step. Store returned deadline after running those steps.

`audio::GameAudioPlayer` owns game voices and handles events from both firmware
receive paths. It mixes into existing PCM buffers without heap allocations or
new asset buffers. SD playback retains its existing policy: PICO-8 music pauses;
effects and Arduboy voices continue. `StopGameAudio` resets all backends.
