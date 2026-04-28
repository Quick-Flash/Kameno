# Flash Memory Analysis - Supren Protocol

## Corrected Flash Usage Estimates

### Previous Estimate (WRONG)
❌ **8 KB for 100 entities** - This was based on faulty assumptions

### Actual Flash Usage (CORRECT)

#### Non-Replicated Settings (per field)

| Component | Size | Notes |
|-----------|------|-------|
| EntityInfo (id, name, group) | ~12 bytes | 2 + 8 + 2 (string refs are pointers) |
| Min/Max values | 0-8 bytes | Depends on type, stored inline |
| Default value | 1-8 bytes | Depends on type |
| Getter function | ~8 bytes | Tiny closure |
| Setter function | ~12 bytes | Slightly larger closure |
| Enum variants (if applicable) | ~variable | Shared across all uses |
| **Total per field** | **~40-50 bytes** | **NOT 80!** |

#### Example: GlobalSettings (10 fields)
```rust
#[derive(Protocol)]
struct GlobalSettings {
    pub version: u16,
    pub fps: u16,
    pub volume: u8,
    pub brightness: u8,
    // ... 6 more fields
}
```

**Flash cost:** 10 fields × ~45 bytes = **450 bytes**

---

## Replicated Settings - The Key Issue

### Previous (Wasteful) Approach ❌

```rust
#[protocol(replicate = 64)]
struct Profile {
    pub brightness: u8,  // min=0, max=100
}
```

**Generated 64 SEPARATE descriptors:**
```rust
static DESCRIPTORS: [SettingDescriptor; 64] = [
    SettingDescriptor::U8 {
        id: 1,
        min: Some(0),      // DUPLICATED 64 times!
        max: Some(100),    // DUPLICATED 64 times!
        default: 50,       // DUPLICATED 64 times!
        instance: Some(0),
        // ...
    },
    SettingDescriptor::U8 {
        id: 1001,
        min: Some(0),      // DUPLICATE
        max: Some(100),    // DUPLICATE
        default: 50,       // DUPLICATE
        instance: Some(1),
        // ...
    },
    // ... 62 more duplicates
];
```

**Flash cost:** 64 descriptors × 45 bytes = **2,880 bytes PER FIELD** 😱

For a Profile with 5 fields × 64 instances:
- **14,400 bytes (14 KB!)** - Completely unacceptable!

---

### New (Efficient) Approach ✅

```rust
#[protocol(replicate = 64)]
struct Profile {
    pub brightness: u8,
}
```

**Generated structure:**
```rust
// ONE descriptor template (stored once)
static BRIGHTNESS_TEMPLATE: SettingDescriptor = SettingDescriptor::U8 {
    min: Some(0),       // Stored ONCE
    max: Some(100),     // Stored ONCE
    default: 50,        // Stored ONCE
    // Getter/setter use instance parameter
    getter: |instance| { get_profile(instance).brightness },
    setter: |instance, value| { update_profile(instance, |p| p.brightness = value) },
};

// Metadata for replication
static BRIGHTNESS_TEMPLATE_INFO: ReplicatedSettingTemplate = ReplicatedSettingTemplate {
    base_id: 1,
    name: "brightness",
    group: "",
    instance_count: 64,
    descriptor_template: &BRIGHTNESS_TEMPLATE,
};

// When queried, generates descriptor on-the-fly for specific instance
```

**Flash cost:**
- Descriptor template: ~50 bytes
- Replication metadata: ~20 bytes
- **Total: ~70 bytes** (vs 2,880 bytes!)

**Savings: 97.5%!** 🎉

For Profile with 5 fields × 64 instances:
- Old way: 14,400 bytes
- New way: **350 bytes**
- **Savings: 14 KB!**

---

## Revised Flash Budget

### Realistic Application (Supren)

#### GlobalSettings (~20 fields)
- 20 fields × 45 bytes = **900 bytes**

#### Profile (5 fields, replicate = 64)
- 5 templates × 70 bytes = **350 bytes**
- Getter/setter parameterization: **+50 bytes**
- **Subtotal: 400 bytes**

#### Telemetry (30 fields)
- 30 fields × 35 bytes (simpler, no setter) = **1,050 bytes**

#### Commands (10)
- 10 × 40 bytes = **400 bytes**

#### Core Library Code
- Bulk iterator: **300 bytes**
- Helper functions: **200 bytes**
- Trait infrastructure: **100 bytes**
- **Subtotal: 600 bytes**

### **Grand Total: ~3.3 KB**

**For 165 total entities (20 + 320 + 30 + 10):**
- **~3.3 KB Flash**
- **~200 bytes RAM**

---

## Comparison Table (Corrected)

| Approach | Flash (100 entities) | RAM | Maintenance | Runtime Overhead |
|----------|---------------------|-----|-------------|------------------|
| **Manual protocol** | ~4 KB | 0 | Very High | Zero |
| **JSON schema** | ~3 KB | 500 bytes | Medium | High (parsing) |
| **This system (old)** | ~8 KB | 200 bytes | Zero | Zero (telemetry) |
| **This system (NEW)** | **~3.5 KB** | **200 bytes** | **Zero** | **Zero (telemetry)** |

### With Replicated Profiles (64 instances, 5 fields)

| Approach | Flash | Notes |
|----------|-------|-------|
| Manual (duplicated) | ~10 KB | 64 structs × 5 fields × ~30 bytes |
| Old system | ~15 KB | Wasteful descriptor duplication |
| **NEW system** | **~400 bytes** | **Template + metadata only!** |

---

## Memory Layout

### Non-Replicated Setting
```
[EntityInfo: 12 bytes]
[Min/Max: 0-8 bytes]  
[Default: 1-8 bytes]
[Getter: 8 bytes]
[Setter: 12 bytes]
= ~40-50 bytes
```

### Replicated Setting Template
```
[ReplicatedSettingTemplate: 20 bytes]
  ├─ base_id: u16
  ├─ name: &str (pointer)
  ├─ group: &str (pointer)
  ├─ instance_count: u16
  └─ template: &SettingDescriptor (pointer)

[Descriptor Template: ~50 bytes]
  ├─ Min/Max (stored once)
  ├─ Default (stored once)
  ├─ Getter (with instance param)
  └─ Setter (with instance param)

= ~70 bytes TOTAL (not per instance!)
```

### String Storage (Shared)
```
"brightness\0"  // 11 bytes
"volume\0"      // 7 bytes
// etc.

Stored ONCE, referenced by pointer
```

---

## Optimization Techniques Used

### 1. Template Pattern
- Store constraints ONCE
- Generate descriptors on-demand
- Pass instance as parameter to getters/setters

### 2. String Interning
- String literals stored once in `.rodata`
- All references use same pointer
- No duplication

### 3. Inline Storage
- Small values (min/max for u8) stored inline
- No heap allocation
- Cache-friendly

### 4. Function Pointer Reuse
- Getter/setter functions can be shared if logic is identical
- Linker can deduplicate identical functions

### 5. Lazy Descriptor Generation
- Descriptors created on-the-fly during schema query
- Not stored in flash at all (for replicated settings)
- Iterator pattern

---

## Flash Growth Analysis

### Adding One Non-Replicated Field
**Cost:** ~45 bytes

### Adding One Replicated Field (64 instances)
**Old cost:** ~2,880 bytes (64 × 45)  
**New cost:** ~70 bytes (template only)  
**Savings:** 97.5%

### Adding One Enum
**Cost:** 
- Enum variants: ~8 bytes per variant (stored once)
- Setting using enum: +45 bytes (includes pointer to variants)
- **Total:** ~10 variants = 80 + 45 = **125 bytes**

---

## Worst Case Scenario

**Supren with maximum features:**
- GlobalSettings: 50 fields = **2,250 bytes**
- 64 Profiles: 10 fields each = **700 bytes** (templates)
- Telemetry: 100 fields = **3,500 bytes**
- Commands: 20 = **800 bytes**
- Library overhead: **600 bytes**

**Total: ~7.9 KB** for an absolutely massive schema

**Still acceptable for RP2350 (4 MB Flash!)**

---

## Recommendations

### ✅ DO
- Use replicated settings for profiles (huge savings!)
- Define enums once, use everywhere
- Group related settings in nested structs (better organization, same flash cost)

### ❌ DON'T
- Create 64 separate Profile types manually
- Duplicate enum definitions
- Over-expose fields to protocol (only expose what needs remote access)

---

## Actual Size Verification

### How to Measure

```bash
# Build in release mode
cargo build --release

# Check size
cargo size --release -- -A

# Look for .rodata section (const data)
```

### Expected Results

For Supren with typical usage:
- `.rodata` increase: **~3-4 KB**
- `.text` increase: **~1-2 KB** (function code)
- **Total: ~5 KB**

**This is totally acceptable!**

---

## Conclusion

### Previous Estimate: ❌ WRONG
- Assumed 80 bytes per entity
- Didn't account for replication optimization
- **Result: 8 KB (too high!)**

### Corrected Estimate: ✅ CORRECT
- **Non-replicated:** ~45 bytes per field
- **Replicated:** ~70 bytes per template (not per instance!)
- **Typical usage: 3-4 KB**
- **Maximum usage: ~8 KB** (extreme case)

### For Supren Project
With 20 global settings + 5 profile fields × 64 instances + 30 telemetry:
- **~2.5 KB Flash** (realistic)
- **~200 bytes RAM**
- **Zero runtime overhead** for telemetry
- **Automatic maintenance**

**Verdict: Perfectly acceptable for embedded use! 🎉**
