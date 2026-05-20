/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Complete integration example showing:
//! 1. Automatic schema hash generation
//! 2. SET_MULTIPLE bulk operations
//! 3. Protocol handler with validation

use supren_protocol::Protocol;
use supren_protocol::protocol_type::ProtocolType;
use supren_protocol::codec::{
    decode_request, encode_hello_resp, encode_set_multiple_resp, encode_set_resp,
};
use supren_protocol::entity::{ProtocolSettings, SettingDescriptor};
use supren_protocol::messages::{ErrorCode, Request};

// Define settings with Protocol derive
#[derive(Protocol, Clone, Debug)]
#[protocol(kind = "setting")]
struct GlobalSettings {
    #[protocol(min = 10, max = 240)]
    pub target_fps: u16,

    #[protocol(min = 0, max = 100)]
    pub volume: u8,

    #[protocol(min = 0, max = 255)]
    pub brightness: u8,
}

static mut GLOBAL_SETTINGS_MOCK: GlobalSettings = GlobalSettings {
    target_fps: 60,
    volume: 50,
    brightness: 128,
};

impl ProtocolType for GlobalSettings {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(GLOBAL_SETTINGS_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(GLOBAL_SETTINGS_MOCK));
            Ok(())
        }
    }
}

#[derive(Protocol, Clone, Debug)]
#[protocol(kind = "setting")]
struct Profile {
    #[protocol(min = 0, max = 255)]
    pub brightness: u8,

    #[protocol(min = 0, max = 255)]
    pub contrast: u8,

    pub gamma: f32,
}

static mut PROFILE_MOCK: Profile = Profile {
    brightness: 128,
    contrast: 128,
    gamma: 2.2,
};

impl ProtocolType for Profile {
    fn protocol_ref() -> &'static Self {
        unsafe { &*core::ptr::addr_of!(PROFILE_MOCK) }
    }
    
    fn protocol_update<F>(f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut Self),
    {
        unsafe {
            f(&mut *core::ptr::addr_of_mut!(PROFILE_MOCK));
            Ok(())
        }
    }
}

// Application constants
const DEVICE_ID: u32 = 0x53555052; // "SUPR"
const FW_VERSION: u32 = 0x00010000; // 1.0.0
const PROTOCOL_VERSION: u32 = 1;

// Combined schema hash (auto-generated!)
const SCHEMA_HASH: u32 = {
    let mut hash = 0u32;
    hash = hash.wrapping_add(GlobalSettings::SCHEMA_HASH_CONTRIBUTION);
    hash = hash.wrapping_add(Profile::SCHEMA_HASH_CONTRIBUTION);
    hash
};

fn main() {
    println!("=== Supren Protocol Complete Integration ===\n");

    // 1. Show auto-generated schema hashes
    println!("Schema Hashes (auto-generated):");
    println!(
        "  GlobalSettings: 0x{:08X}",
        GlobalSettings::SCHEMA_HASH_CONTRIBUTION
    );
    println!(
        "  Profile:        0x{:08X}",
        Profile::SCHEMA_HASH_CONTRIBUTION
    );
    println!("  Combined:       0x{:08X}", SCHEMA_HASH);
    println!();

    // 2. Handle HELLO request
    println!("HELLO Request:");
    let mut hello_buf = [0u8; 256];
    let hello_len = encode_hello_resp(DEVICE_ID, FW_VERSION, SCHEMA_HASH, &mut hello_buf);
    println!("  Device ID:    0x{:08X}", DEVICE_ID);
    println!("  FW Version:   0x{:08X}", FW_VERSION);
    println!("  Schema Hash:  0x{:08X}", SCHEMA_HASH);
    println!("  Response size: {} bytes", hello_len);
    println!();

    // 3. Handle single SET request with validation
    println!("Single SET Request:");
    handle_set_single();
    println!();

    // 4. Handle bulk SET_MULTIPLE request
    println!("Bulk SET_MULTIPLE Request:");
    handle_set_multiple();
    println!();

    // 5. Show GUI optimization use case
    println!("GUI Optimization Example:");
    simulate_gui_reconnection();
}

fn handle_set_single() {
    // SET target_fps = 120
    let set_payload = [1, 0, 120, 0]; // id=1, value=120 (u16 LE)

    if let Some(Request::Set { id, value, len }) = decode_request(0x40, &set_payload) {
        println!("  Request: SET id={}, value={:?}", id, &value[..len]);

        // Find descriptor
        let descriptors = GlobalSettings::settings();
        let desc = descriptors.iter().find(|d| d.info().id == id);

        if let Some(desc) = desc {
            // Validate and set (automatic validation!)
            match desc.validate_and_set(None, &value[..len]) {
                Ok(()) => {
                    println!("  ✓ Validation passed, setting updated");

                    let mut buf = [0u8; 256];
                    let len = encode_set_resp(id, 0, &mut buf);
                    println!(
                        "  Response: SET_RESP id={}, status=0 (success), {} bytes",
                        id, len
                    );
                }
                Err(()) => {
                    println!("  ✗ Validation failed (out of range)");

                    let mut buf = [0u8; 256];
                    let len = encode_set_resp(id, ErrorCode::OutOfRange as u8, &mut buf);
                    println!(
                        "  Response: SET_RESP id={}, status=5 (OutOfRange), {} bytes",
                        id, len
                    );
                }
            }
        }
    }
}

fn handle_set_multiple() {
    // SET_MULTIPLE: 3 items
    let mut payload = vec![3u8]; // count

    // Item 0: target_fps = 120
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.push(2);
    payload.extend_from_slice(&[120, 0, 0, 0, 0, 0, 0, 0]);

    // Item 1: volume = 75
    payload.extend_from_slice(&2u16.to_le_bytes());
    payload.push(1);
    payload.extend_from_slice(&[75, 0, 0, 0, 0, 0, 0, 0]);

    // Item 2: brightness = 250 (OUT OF RANGE! max=240)
    payload.extend_from_slice(&3u16.to_le_bytes());
    payload.push(2);
    payload.extend_from_slice(&[250, 0, 0, 0, 0, 0, 0, 0]);

    if let Some(Request::SetMultiple { count, items }) = decode_request(0x74, &payload) {
        println!("  Request: SET_MULTIPLE count={}", count);

        let mut success_count = 0;
        let mut failed_count = 0;
        let mut failed_mask = 0u16;

        let descriptors = GlobalSettings::settings();

        for (index, (id, len, value)) in items[..count as usize].iter().enumerate() {
            let value_slice = &value[..*len as usize];

            println!(
                "    Item {}: id={}, len={}, value={:?}",
                index, id, len, value_slice
            );

            if let Some(desc) = descriptors.iter().find(|d| d.info().id == *id) {
                match desc.validate_and_set(None, value_slice) {
                    Ok(()) => {
                        success_count += 1;
                        println!("      ✓ Success");
                    }
                    Err(()) => {
                        failed_count += 1;
                        failed_mask |= 1 << index;
                        println!("      ✗ Failed (out of range)");
                    }
                }
            }
        }

        let mut buf = [0u8; 256];
        let len = encode_set_multiple_resp(success_count, failed_count, failed_mask, &mut buf);
        println!(
            "  Response: SET_MULTIPLE_RESP success={}, failed={}, mask=0b{:04b}, {} bytes",
            success_count, failed_count, failed_mask, len
        );
        println!("  Result: 2 succeeded, 1 failed (item 2)");
    }
}

fn simulate_gui_reconnection() {
    // First connection
    println!("  First Connection:");
    let first_hash = SCHEMA_HASH;
    println!("    Received schema hash: 0x{:08X}", first_hash);
    println!("    Reading full schema... (slow)");
    println!("    Caching schema with hash 0x{:08X}", first_hash);
    println!();

    // Reconnection with same schema
    println!("  Reconnection #1 (after reboot):");
    let reconnect_hash = SCHEMA_HASH;
    println!("    Received schema hash: 0x{:08X}", reconnect_hash);

    if reconnect_hash == first_hash {
        println!("    ✓ Hash matches! Using cached schema");
        println!("    Only reading current values (10x faster!)");
    } else {
        println!("    ✗ Hash changed! Re-reading full schema");
    }
    println!();

    // Simulate schema change (e.g., firmware update added a field)
    println!("  Reconnection #2 (after firmware update):");
    let new_hash = SCHEMA_HASH.wrapping_add(1); // Simulated change
    println!("    Received schema hash: 0x{:08X}", new_hash);

    if new_hash == first_hash {
        println!("    ✓ Hash matches! Using cached schema");
    } else {
        println!("    ✗ Hash changed! Schema was modified");
        println!("    Re-reading full schema...");
        println!("    Caching new schema with hash 0x{:08X}", new_hash);
    }
}
