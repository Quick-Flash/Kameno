# Internal Code Usage Guide

## Sharing Validation Between Protocol and Application

Your internal code can use the **exact same validation logic** as the protocol, ensuring consistency and preventing invalid values from being set.

---

## The Problem

Without shared validation, you have duplication:

```rust
// ❌ BAD: Duplication and drift
#[protocol(min = 10, max = 240)]
pub target_fps: u16,

// Somewhere in your code...
fn set_fps(&mut self, fps: u16) {
    if fps < 10 || fps > 240 {  // DUPLICATED!
        return;
    }
    self.target_fps = fps;
}

// UI code...
let fps_slider = Slider::new(10, 240);  // DUPLICATED AGAIN!
```

**Problems:**
- Validation logic duplicated 3 times
- Easy to get out of sync
- Protocol says 10-240, but UI might say 1-300
- No single source of truth

---

## The Solution: ValidatedSettings

```rust
use supren_protocol::validated_access::ValidatedSettings;

// ✅ GOOD: Single source of truth
#[derive(Protocol)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
}

// Query constraints from protocol
let constraints = GlobalSettings::get_constraints("target_fps").unwrap();
println!("FPS range: {} - {}", constraints.min, constraints.max);

// Use in UI
let fps_slider = Slider::new(
    constraints.min.unwrap(),
    constraints.max.unwrap()
);

// Validate internal updates
let validated_fps = GlobalSettings::validate_u8("target_fps", 120)?;

// Or clamp to valid range
let clamped_fps = GlobalSettings::clamp_u8("target_fps", 300);  // Returns 240
```

---

## Usage Patterns

### 1. Query Constraints for UI

```rust
// In your UI code
fn build_settings_ui() {
    let settings = GlobalSettings::settings();
    
    for descriptor in settings {
        let info = descriptor.info();
        let constraints = GlobalSettings::get_constraints(info.name).unwrap();
        
        match (constraints.min, constraints.max) {
            (Some(min), Some(max)) => {
                // Create slider with correct range
                ui.add(Slider::new(info.name, min, max));
            }
            _ => {
                // Create text input
                ui.add(TextInput::new(info.name));
            }
        }
    }
}
```

### 2. Validated Updates from Internal Code

```rust
// In your application logic
use supren_protocol::validated_update;

fn handle_button_press() {
    // Validate and update
    match validated_update!(GlobalSettings, target_fps, 120) {
        Ok(()) => println!("FPS updated to 120"),
        Err(ValidationError::AboveMaximum { max }) => {
            println!("FPS too high! Max is {}", max);
        }
        Err(ValidationError::BelowMinimum { min }) => {
            println!("FPS too low! Min is {}", min);
        }
        _ => {}
    }
}
```

### 3. Clamped Updates (Never Fails)

```rust
use supren_protocol::clamped_update;

fn handle_user_input(fps: u16) {
    // Automatically clamp to valid range
    clamped_update!(GlobalSettings, target_fps, fps);
    
    // fps > 240 becomes 240
    // fps < 10 becomes 10
    // fps in range stays as-is
}
```

### 4. Direct Validation (No Update)

```rust
use supren_protocol::validated_access::ValidatedSettings;

fn validate_before_showing_preview(fps: u16) -> Result<(), String> {
    match GlobalSettings::validate_u8("target_fps", fps) {
        Ok(_) => Ok(()),
        Err(ValidationError::AboveMaximum { max }) => {
            Err(format!("FPS must be {} or less", max))
        }
        Err(ValidationError::BelowMinimum { min }) => {
            Err(format!("FPS must be {} or more", min))
        }
        _ => Err("Invalid FPS".into()),
    }
}
```

---

## Real-World Example: Settings Menu

```rust
// supren/src/ui/settings_menu.rs

use supren_protocol::validated_access::ValidatedSettings;
use supren_core::settings::GlobalSettings;

pub struct SettingsMenu {
    fps_slider_min: u16,
    fps_slider_max: u16,
    volume_slider_min: u8,
    volume_slider_max: u8,
}

impl SettingsMenu {
    pub fn new() -> Self {
        // Query constraints from protocol
        let fps_constraints = GlobalSettings::get_constraints("target_fps")
            .expect("target_fps not found");
        let volume_constraints = GlobalSettings::get_constraints("volume")
            .expect("volume not found");
        
        Self {
            fps_slider_min: fps_constraints.min.unwrap_or(0) as u16,
            fps_slider_max: fps_constraints.max.unwrap_or(240) as u16,
            volume_slider_min: volume_constraints.min.unwrap_or(0) as u8,
            volume_slider_max: volume_constraints.max.unwrap_or(100) as u8,
        }
    }
    
    pub fn draw(&mut self, ui: &mut UI) {
        // FPS slider uses protocol constraints
        if let Some(new_fps) = ui.slider(
            "Target FPS",
            self.fps_slider_min,
            self.fps_slider_max,
            GlobalSettings::protocol_ref().target_fps
        ) {
            // Clamped update (never fails)
            clamped_update!(GlobalSettings, target_fps, new_fps);
        }
        
        // Volume slider uses protocol constraints
        if let Some(new_volume) = ui.slider(
            "Volume",
            self.volume_slider_min,
            self.volume_slider_max,
            GlobalSettings::protocol_ref().volume
        ) {
            clamped_update!(GlobalSettings, volume, new_volume);
        }
    }
}
```

---

## Integration with Existing Code

### Before: Manual Updates

```rust
// Old way - no validation
impl GlobalSettings {
    pub fn set_fps(&mut self, fps: u16) {
        self.target_fps = fps;  // Hope it's valid!
    }
}

// Called from various places
settings.set_fps(user_input);  // Might be invalid!
```

### After: Validated Updates

```rust
// New way - uses protocol validation
use supren_protocol::protocol_type::ProtocolType;
use supren_protocol::clamped_update;

// In your application code
fn handle_fps_change(fps: u16) {
    // Automatically validated and clamped
    clamped_update!(GlobalSettings, target_fps, fps);
}

// Or with error handling
use supren_protocol::validated_update;

fn handle_fps_change_strict(fps: u16) -> Result<(), ValidationError> {
    validated_update!(GlobalSettings, target_fps, fps)
}
```

---

## Advanced: Dynamic UI Generation

```rust
use supren_protocol::validated_access::ValidatedSettings;

/// Automatically generate UI from protocol descriptors
pub fn auto_generate_settings_ui(ui: &mut UI) {
    for (field_name, constraints) in GlobalSettings::list_fields() {
        // Get current value
        let current = match field_name {
            "target_fps" => GlobalSettings::protocol_ref().target_fps as i64,
            "volume" => GlobalSettings::protocol_ref().volume as i64,
            _ => continue,
        };
        
        // Create appropriate UI element based on constraints
        match (constraints.min, constraints.max) {
            (Some(min), Some(max)) => {
                // Slider for bounded values
                if let Some(new_value) = ui.slider(field_name, min, max, current) {
                    update_field(field_name, new_value);
                }
            }
            _ => {
                // Text input for unbounded values
                if let Some(new_value) = ui.text_input(field_name, &current.to_string()) {
                    update_field(field_name, new_value);
                }
            }
        }
    }
}
```

---

## Benefits

### ✅ Single Source of Truth
```rust
// Define once in protocol
#[protocol(min = 10, max = 240)]
pub target_fps: u16,

// Use everywhere
let constraints = GlobalSettings::get_constraints("target_fps");
```

### ✅ Compile-Time Field Names
```rust
// Typos caught at compile time
validated_update!(GlobalSettings, targat_fps, 120);  // ERROR!
                                  ^^^^^^^^^^
```

### ✅ Consistent Validation
```rust
// Protocol sets 120 → validates against 10-240 ✓
// UI sets 120 → validates against 10-240 ✓
// Internal code sets 120 → validates against 10-240 ✓
```

### ✅ No Duplication
```rust
// One constraint definition
#[protocol(min = 10, max = 240)]

// Used by:
// - Protocol handler (automatic)
// - UI sliders (queried)
// - Internal validation (queried)
// - Documentation (auto-generated)
```

---

## Complete Integration Example

```rust
// supren-core/src/settings.rs
#[derive(Protocol, Serialize, Deserialize, Clone)]
#[protocol(kind = "setting")]
pub struct GlobalSettings {
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,
    
    #[protocol(min = 0, max = 100)]
    pub volume: u8,
}

// supren/src/main.rs
use supren_protocol::validated_access::ValidatedSettings;
use supren_protocol::clamped_update;

fn main() {
    // Initialize
    init_storage().await;
    
    // Query constraints for UI
    let fps_constraints = GlobalSettings::get_constraints("target_fps").unwrap();
    println!("FPS range: {}-{}", fps_constraints.min.unwrap(), fps_constraints.max.unwrap());
    
    // Update from button press
    clamped_update!(GlobalSettings, target_fps, 120);
    
    // Update from slider
    let user_fps = ui.fps_slider();
    clamped_update!(GlobalSettings, target_fps, user_fps);
    
    // Protocol update (same validation!)
    handle_protocol_request(Request::Set {
        id: 1,
        value: &[120, 0],
    });
}
```

---

## API Reference

### Query Functions

```rust
// Get constraints for a field
let constraints = GlobalSettings::get_constraints("target_fps")?;
println!("Min: {:?}, Max: {:?}", constraints.min, constraints.max);

// List all fields with constraints
for (name, constraints) in GlobalSettings::list_fields() {
    println!("{}: {:?}-{:?}", name, constraints.min, constraints.max);
}
```

### Validation Functions

```rust
// Validate (returns error if out of range)
let validated = GlobalSettings::validate_u8("volume", 150)?;  // Error: above 100

// Clamp (always succeeds)
let clamped = GlobalSettings::clamp_u8("volume", 150);  // Returns 100
```

### Update Macros

```rust
// Validated update (fails on out of range)
validated_update!(GlobalSettings, volume, user_input)?;

// Clamped update (never fails)
clamped_update!(GlobalSettings, volume, user_input);
```

---

## Summary

**Before Protocol Integration:**
- ❌ Validation duplicated everywhere
- ❌ Easy to get out of sync
- ❌ No single source of truth
- ❌ UI limits might not match protocol

**After Protocol Integration:**
- ✅ Define constraints once in `#[protocol(min, max)]`
- ✅ Query constraints for UI generation
- ✅ Validate internal updates
- ✅ Same validation everywhere
- ✅ Compile-time field name checking
- ✅ Zero duplication

**Your code is now:**
- More maintainable
- Less error-prone
- DRY (Don't Repeat Yourself)
- Self-documenting

🎉 **One definition, used everywhere!**
