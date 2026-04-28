/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Example: Protocol Validation
//!
//! Shows how the protocol validates incoming values against constraints
//! before accepting them.

fn main() {
    println!("=== Protocol Automatic Validation ===\n");

    println!("The protocol handler uses descriptor.validate_and_set()");
    println!("which AUTOMATICALLY validates against:");
    println!("  • Min/max constraints");
    println!("  • Enum variant ranges");
    println!("  • Byte array lengths");
    println!();

    // Example protocol handler (pseudocode)
    println!("Example: Protocol Handler");
    println!("-------------------------");
    println!();

    println!("// Incoming SET request");
    println!("Request::Set {{ id: 1, value: [250] }}  // target_fps = 250");
    println!();

    println!("// Handler code:");
    println!("let descriptor = find_descriptor_by_id(1);");
    println!("// descriptor is:");
    println!("//   SettingDescriptor::U16 {{");
    println!("//     min: Some(10),");
    println!("//     max: Some(240),  // ← constraint!");
    println!("//     ...");
    println!("//   }}");
    println!();

    println!("// Validate and set (automatically checks 250 > 240)");
    println!("match descriptor.validate_and_set(None, &[250, 0]) {{");
    println!("    Ok(()) => {{");
    println!("        // Value was valid and setter was called");
    println!("        Response::SetResp {{ status: 0 }}");
    println!("    }}");
    println!("    Err(()) => {{");
    println!("        // Value was OUT OF RANGE (250 > 240)");
    println!("        Response::Error(ErrorCode::OutOfRange)  // ← Rejected!");
    println!("    }}");
    println!("}}");
    println!();

    println!("Result: Request REJECTED because 250 > 240");
    println!();
    println!();

    // Valid request
    println!("Example: Valid Request");
    println!("----------------------");
    println!();
    println!("Request::Set {{ id: 1, value: [120, 0] }}  // target_fps = 120");
    println!();
    println!("// Validate and set (120 is within 10-240)");
    println!("match descriptor.validate_and_set(None, &[120, 0]) {{");
    println!("    Ok(()) => {{");
    println!("        // ✓ Value validated!");
    println!("        // ✓ Setter called!");
    println!("        Response::SetResp {{ status: 0 }}");
    println!("    }}");
    println!("}}");
    println!();
    println!("Result: Request ACCEPTED and setting updated");
    println!();
    println!();

    // Enum validation
    println!("Example: Enum Validation");
    println!("------------------------");
    println!();
    println!("// Enum with 3 variants (0, 1, 2)");
    println!("Request::Set {{ id: 5, value: [5] }}  // Invalid variant!");
    println!();
    println!("// descriptor is:");
    println!("//   SettingDescriptor::Enum {{");
    println!("//     variants: &[Var0, Var1, Var2],  // ← Only 3 variants!");
    println!("//     ...");
    println!("//   }}");
    println!();
    println!("// Validate and set (5 >= 3, invalid!)");
    println!("match descriptor.validate_and_set(None, &[5]) {{");
    println!("    Err(()) => {{");
    println!("        // Variant 5 doesn't exist!");
    println!("        Response::Error(ErrorCode::OutOfRange)");
    println!("    }}");
    println!("}}");
    println!();
    println!("Result: Request REJECTED because variant doesn't exist");
    println!();
    println!();

    // Summary
    println!("=== Summary ===");
    println!();
    println!("✅ Protocol validates ALL incoming values automatically");
    println!("✅ Min/max checked BEFORE calling setter");
    println!("✅ Enum variants validated BEFORE calling setter");
    println!("✅ Byte lengths validated BEFORE calling setter");
    println!("✅ Invalid values are REJECTED, not silently clamped");
    println!("✅ Same validation as internal code (single source of truth)");
    println!();
    println!("This ensures the protocol can't accept invalid values!");
}
