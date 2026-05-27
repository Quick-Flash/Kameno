# supren-gui

GUI application for Supren Radio Controller development and debugging.

## Features (Planned)

- **Build & Deploy**: Trigger firmware builds and deployments
- **Settings Management**: View and edit device settings
- **Telemetry Monitoring**: Real-time telemetry streams and graphs
- **defmt Logging**: View debug logs streamed over USB protocol

## Architecture

```
┌─────────────────────────────────────────┐
│           WGPUI Application             │
├─────────────────────────────────────────┤
│  ┌──────────┐  ┌─────────┐  ┌────────┐  │
│  │  Build   │  │Settings │  │Logging │  │
│  │  Panel   │  │  Panel  │  │Terminal│  │
│  └────┬─────┘  └────┬────┘  └───┬────┘  │
│       │             │           │       │
│       └─────────────┼───────────┘       │
│                     │                   │
├─────────────────────┼───────────────────┤
│              USB Serial                 │
│         (supren-protocol)               │
├─────────────────────┼───────────────────┤
│              supren-build               │
└─────────────────────┼───────────────────┘
                      │
             ┌────────▼───────┐
             │  Supren Device │
             └────────────────┘
```

## Building

```bash
cargo run -p supren-gui
```

## Dependencies

- **gpui-ce** (WGPUI fork): GPU-accelerated UI framework (WGPU-based GPUI-CE fork)
  - Package: `gpui-ce`, Repository: WGPUI by Far-Beyond-Pulsar
- **supren-build**: Build system and deployment logic
- **supren-protocol**: USB communication protocol
- **serialport**: USB serial communication
- **defmt-decoder**: Decode defmt log frames

## Development Status

🚧 **Early Development** - Crate structure in place, API research needed

### Current Status

✅ Workspace member added  
✅ Dependencies configured  
✅ Compiles successfully  
⚠️  GPUI-CE API needs research  

The GPUI-CE (WGPUI fork) API is different than initially expected. Need to study actual examples from the repository to understand correct initialization patterns.

### Next Steps

1. **Study GPUI-CE Examples**
   ```bash
   git clone https://github.com/Far-Beyond-Pulsar/WGPUI
   cd WGPUI/examples
   # Look at hello_world, text, or other basic examples
   ```

2. **Implement Basic Window**
   - Correct `App` initialization
   - Window creation
   - Basic rendering

3. **Add Supren Features**
   - [ ] USB device detection and connection
   - [ ] Build panel with buttons
   - [ ] Terminal widget for logs
   - [ ] defmt decoder integration
   - [ ] Settings table viewer
   - [ ] Telemetry display
   - [ ] Connection status indicator

### Resources

- [WGPUI Repository](https://github.com/Far-Beyond-Pulsar/WGPUI)
- [WGPUI Examples](https://github.com/Far-Beyond-Pulsar/WGPUI/tree/main/examples)
- Original GPUI documentation (may differ from WGPUI fork)
