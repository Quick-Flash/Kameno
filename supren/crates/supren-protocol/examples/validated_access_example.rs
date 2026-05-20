/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Example: Type-Safe Validated Access
//!
//! Shows how to use the validated access API that properly handles
//! all numeric types including floats and u64.

use supren_protocol::validated_access::{SettingConstraints, ValidationError};

fn main() {
    println!("=== Type-Safe Constraint Handling ===\n");

    // Example 1: U8 constraints
    let u8_constraints = SettingConstraints::U8 {
        min: Some(10),
        max: Some(240),
    };

    println!("U8 field (min=10, max=240):");
    println!("  Validate 120: {:?}", u8_constraints.validate_u8(120));
    println!("  Validate 5: {:?}", u8_constraints.validate_u8(5));
    println!("  Validate 300: {:?}", u8_constraints.validate_u8(255));
    println!("  Clamp 300: {}", u8_constraints.clamp_u8(255));
    println!();

    // Example 2: U64 constraints (can handle full range!)
    let u64_constraints = SettingConstraints::U64 {
        min: Some(1_000_000),
        max: Some(18_000_000_000_000_000_000), // Way beyond i64::MAX!
    };

    println!("U64 field (large values):");
    println!("  Min: 1,000,000");
    println!("  Max: 18,000,000,000,000,000,000");
    println!("  Validate 500: {:?}", u64_constraints.validate_u64(500));
    println!(
        "  Validate 10,000,000,000,000,000,000: {:?}",
        u64_constraints.validate_u64(10_000_000_000_000_000_000)
    );
    println!();

    // Example 3: F32 constraints (proper float handling!)
    let f32_constraints = SettingConstraints::F32 {
        min: Some(1.0),
        max: Some(2.5),
    };

    println!("F32 field (min=1.0, max=2.5):");
    println!("  Validate 2.2: {:?}", f32_constraints.validate_f32(2.2));
    println!("  Validate 0.5: {:?}", f32_constraints.validate_f32(0.5));
    println!("  Validate 3.0: {:?}", f32_constraints.validate_f32(3.0));
    println!("  Clamp 3.0: {}", f32_constraints.clamp_f32(3.0));
    println!();

    // Example 4: Pattern matching on constraint types
    let constraints = vec![
        (
            "volume",
            SettingConstraints::U8 {
                min: Some(0),
                max: Some(100),
            },
        ),
        (
            "target_fps",
            SettingConstraints::U16 {
                min: Some(10),
                max: Some(240),
            },
        ),
        (
            "pixel_clock",
            SettingConstraints::U32 {
                min: Some(1000),
                max: None,
            },
        ),
        (
            "gamma",
            SettingConstraints::F32 {
                min: Some(0.5),
                max: Some(4.0),
            },
        ),
        ("enabled", SettingConstraints::Bool),
    ];

    println!("All settings:");
    for (name, constraint) in &constraints {
        match constraint {
            SettingConstraints::U8 { min, max } => {
                println!("  {}: u8 [{:?} - {:?}]", name, min, max);
            }
            SettingConstraints::U16 { min, max } => {
                println!("  {}: u16 [{:?} - {:?}]", name, min, max);
            }
            SettingConstraints::U32 { min, max } => {
                println!("  {}: u32 [{:?} - {:?}]", name, min, max);
            }
            SettingConstraints::F32 { min, max } => {
                println!("  {}: f32 [{:?} - {:?}]", name, min, max);
            }
            SettingConstraints::Bool => {
                println!("  {}: bool", name);
            }
            SettingConstraints::Enum { variant_count } => {
                println!("  {}: enum ({} variants)", name, variant_count);
            }
            _ => {}
        }
    }
    println!();

    // Example 5: UI generation
    println!("UI Generation:");
    for (name, constraint) in &constraints {
        match constraint {
            SettingConstraints::U8 {
                min: Some(min),
                max: Some(max),
            } => {
                println!("  Slider(\"{}\", {} to {})", name, min, max);
            }
            SettingConstraints::U16 {
                min: Some(min),
                max: Some(max),
            } => {
                println!("  Slider(\"{}\", {} to {})", name, min, max);
            }
            SettingConstraints::F32 {
                min: Some(min),
                max: Some(max),
            } => {
                println!("  FloatSlider(\"{}\", {:.1} to {:.1})", name, min, max);
            }
            SettingConstraints::Bool => {
                println!("  Checkbox(\"{}\")", name);
            }
            SettingConstraints::Enum { variant_count } => {
                println!("  Dropdown(\"{}\", {} options)", name, variant_count);
            }
            _ => {
                println!("  TextInput(\"{}\")", name);
            }
        }
    }
}
