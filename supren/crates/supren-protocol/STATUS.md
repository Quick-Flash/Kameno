# Protocol Implementation Status

## ✅ Completed

### Core Protocol Crate (`supren-protocol`)
- ✅ **no_std compatible** - Zero dependencies on std
- ✅ **COBS framing** - Frame encoding/decoding with CobsDecoder
- ✅ **Entity model** - EntityDescriptor, EntityValue, EntityKind
- ✅ **Message types** - Request/Response enums
- ✅ **Codec functions** - Encode/decode for all message types
- ✅ **Zero-copy design** - EntityValue borrows from static memory

### Infrastructure
- ✅ Workspace members added to Cargo.toml
- ✅ Proc macro crate created (skeleton)
- ✅ Telemetry module created
- ✅ Protocol handler created

## 🚧 In Progress

### Proc Macro (`supren-protocol-derive`)
**Status**: Skeleton created, needs full implementation

**What's needed**:
```rust
#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    // TODO: Implement
    // 1. Parse struct/enum
    // 2. Traverse fields recursively
    // 3. Classify types (primitive vs nested struct)
    // 4. Build group hierarchy from nesting
    // 5. Assign IDs in depth-first order
    // 6. Generate EntityDescriptor array
    // 7. Generate getter/setter functions
}
```

**Key challenges**:
1. **Type resolution** - Need to determine if a type is a primitive, enum, or struct
2. **Nested traversal** - Recursively process nested structs
3. **Getter generation** - Generate code that accesses nested fields
4. **Profile replication** - Multiply entity count by replicate attribute

### Settings Integration
**Status**: Not started

**What's needed**:
1. Add `#[derive(Protocol)]` to `GlobalSettings`
2. Add `#[derive(Protocol)]` to `Profile` with `#[protocol(replicate = 64)]`
3. Generate entity descriptors
4. Wire up getters/setters to storage system

## 📋 Remaining Work

### Phase 1: Complete Proc Macro
**Priority**: HIGH  
**Effort**: 4-6 hours

Tasks:
- [ ] Implement type classification (primitive/enum/struct detection)
- [ ] Implement recursive field traversal
- [ ] Build group path from nesting
- [ ] Generate getter/setter function bodies
- [ ] Handle arrays and byte arrays
- [ ] Support profile replication
- [ ] Generate entity descriptors as const static

### Phase 2: USB Protocol Handler
**Priority**: HIGH  
**Effort**: 2-3 hours

Tasks:
- [ ] Refactor `usb_serial.rs` to use COBS decoder
- [ ] Detect binary vs text protocol (backward compat)
- [ ] Handle GET_SCHEMA_REQ (stream multiple ENTITY_INFO frames)
- [ ] Integrate with protocol_handler.rs
- [ ] Test basic GET/SET operations

### Phase 3: Telemetry System
**Priority**: MEDIUM  
**Effort**: 2-3 hours

Tasks:
- [ ] Create subscription manager
- [ ] Add telemetry streaming task
- [ ] Integrate with CPU_STATE signal
- [ ] Rate limiting per subscription
- [ ] Test EVENT frame streaming

### Phase 4: Settings Protocol Integration
**Priority**: MEDIUM  
**Effort**: 3-4 hours

Tasks:
- [ ] Add Protocol derive to GlobalSettings
- [ ] Add Protocol derive to Profile
- [ ] Generate getters (read from cache)
- [ ] Generate setters (call update_and_store_*)
- [ ] Handle profile switching
- [ ] Test persistent storage via protocol

### Phase 5: Advanced Features
**Priority**: LOW  
**Effort**: Variable

Tasks:
- [ ] Batch operations (GET_MULTI)
- [ ] Schema hash calculation at compile-time
- [ ] Enum variant introspection
- [ ] Range validation for setters
- [ ] Error codes and proper error handling
- [ ] Input entities (bootloader command, etc.)

## Architecture Summary

```
┌─────────────────────────────────────────────────────────────┐
│                         Host Application                     │
│  - Caches schema by (device_id, fw_version, schema_hash)   │
│  - Uses entity IDs for all runtime operations               │
└──────────────────────┬──────────────────────────────────────┘
                       │ USB CDC (COBS frames)
┌──────────────────────▼──────────────────────────────────────┐
│                    USB Serial Task                           │
│  - CobsDecoder (256 byte buffer)                            │
│  - Frame decode/encode                                       │
│  - Text mode fallback (backward compat)                     │
└──────────────────────┬──────────────────────────────────────┘
                       │
┌──────────────────────▼──────────────────────────────────────┐
│                  Protocol Handler                            │
│  - Routes requests to entity handlers                       │
│  - Calls getters/setters via function pointers              │
└────┬──────────────────────────┬─────────────────────────────┘
     │                          │
     │ Settings                 │ Telemetry
     ▼                          ▼
┌─────────────────┐    ┌─────────────────────────────┐
│ Storage System  │    │  Telemetry Data (Static)    │
│ - Flash R/W     │    │  - CPU stats                │
│ - Cache (sync)  │    │  - System counters          │
│ - Profile mgmt  │    │  - Zero-copy reads          │
└─────────────────┘    └─────────────────────────────┘
```

## Entity ID Map (Planned)

```
Settings (GlobalSettings):
  1-50:    Global settings fields
  51-150:  RadioIOConfig hierarchy (auto-expanded from nesting)

Settings (Profile × 64):
  1000-1063:  Profile 0
  1064-1127:  Profile 1
  ...
  5000-5063:  Profile 63

Telemetry:
  10000-10099:  System telemetry (uptime, heap, etc.)
  10100-10199:  CPU stats (core usage, task states)
  10200-10299:  Hardware sensors (future)

Inputs:
  20000-20099:  Commands (bootloader, reset, etc.)
  20100-20199:  UI events (future)
```

## Memory Budget

| Component | RAM | Flash |
|-----------|-----|-------|
| Entity descriptors (100) | 0 | ~6 KB |
| Frame buffers | 512 bytes | 0 |
| COBS decoder | 256 bytes | 0 |
| Subscription table (16) | 48 bytes | 0 |
| **Total** | **~816 bytes** | **~6 KB** |

Very acceptable for RP2350 (520 KB RAM, 4 MB Flash).

## Zero-Overhead Verification

### Telemetry Read
```rust
// Generated code (example)
fn get_uptime_ms() -> EntityValue<'static> {
    EntityValue::U64(SYSTEM_TELEMETRY.uptime_ms.load(Ordering::Relaxed))
}
```

**Assembly** (ARM Cortex-M33):
```asm
ldr r0, =SYSTEM_TELEMETRY  ; Load address (1 cycle)
ldr r1, [r0]               ; Load low 32 bits (1 cycle)
ldr r2, [r0, #4]           ; Load high 32 bits (1 cycle)
bx lr                      ; Return (1 cycle)
; Total: 4 cycles = TRUE ZERO OVERHEAD
```

### Settings Read
```rust
fn get_target_fps() -> EntityValue<'static> {
    let cache = get_cached_app_cache();  // Atomic ptr load
    EntityValue::U16(cache.global_settings.target_fps)
}
```

**Assembly**:
```asm
ldr r0, =ACTIVE_CACHE_PTR  ; Load cache ptr address
ldr r0, [r0]               ; Load cache pointer (atomic)
ldrh r1, [r0, #offset]     ; Load u16 from cache
bx lr
; Total: ~6 cycles (still very fast)
```

## Next Immediate Action

**Implement the proc macro** - This is the critical path item. Once the macro works, everything else can be tested and integrated quickly.

**Estimated time to MVP**: 12-15 hours of focused work
- Proc macro: 6 hours
- USB integration: 3 hours
- Testing & debugging: 3 hours
- Telemetry streaming: 3 hours

## Questions to Resolve

1. **ID allocation strategy**: Should we reserve ID ranges per type, or use continuous allocation?
   - **Recommendation**: Continuous allocation, use `base_id` attribute per root struct

2. **Profile access**: Direct indexing only, or also "active profile" indirection?
   - **Recommendation**: Both - separate ID ranges

3. **Backward compatibility**: Keep text commands in USB task?
   - **Recommendation**: Yes, auto-detect based on first byte

4. **Build-time schema**: Generate schema in build.rs or runtime?
   - **Recommendation**: Runtime from static data (simpler), build.rs for hash only
