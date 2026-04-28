# Protocol Response Design

## Error Handling & Bulk Operations

### SET Response Design

#### Single SET Operation

**Request:**
```
SET_REQ {
    id: 1,              // target_fps
    value: [120, 0]     // 120 as u16
}
```

**Response (Success):**
```
SET_RESP {
    id: 1,              // Echo back which setting
    status: 0           // 0 = success
}
```

**Response (Validation Error):**
```
SET_RESP {
    id: 1,              // Which setting failed
    status: 5           // ErrorCode::OutOfRange
}
```

**Alternative Error Response:**
```
ERROR {
    code: 5,            // ErrorCode::OutOfRange
    id: Some(1)         // Which entity
}
```

### Benefits of Positive Confirmation

✅ **Client knows exactly what succeeded**
```rust
match response {
    SetResp { id: 1, status: 0 } => {
        println!("✓ target_fps updated successfully");
    }
    SetResp { id: 1, status: 5 } => {
        println!("✗ target_fps rejected: out of range");
    }
}
```

✅ **Clear error codes**
```rust
pub enum ErrorCode {
    UnknownMessage = 1,
    InvalidEntity = 2,
    ReadOnly = 3,
    WriteOnly = 4,
    OutOfRange = 5,         // ← Min/max violation
    NotSubscribable = 6,
    BufferOverflow = 7,
}
```

---

## Bulk SET Operations

### Problem

Setting many values individually has high overhead:

```
// Setting 20 values = 20 round trips
SET target_fps → ACK (20ms)
SET volume → ACK (20ms)
SET brightness → ACK (20ms)
...
Total: 400ms+ for 20 settings!
```

### Solution: SET_MULTIPLE

**Request:**
```
SET_MULTIPLE_REQ {
    count: 3,
    items: [
        (id: 1, len: 2, value: [120, 0, ...]    // target_fps = 120
        (id: 2, len: 1, value: [75, 0, ...])    // volume = 75
        (id: 3, len: 1, value: [200, 0, ...])   // brightness = 200
    ]
}
```

**Response:**
```
SET_MULTIPLE_RESP {
    success_count: 2,       // 2 succeeded
    failed_count: 1,        // 1 failed
    failed_mask: 0b0100     // Bit 2 = item[2] failed (brightness)
}
```

### Format Details

**Request Structure:**
- `count: u8` - Number of items (max 16)
- `items: [(u16, u8, [u8; 8]); 16]` - Array of:
  - `id: u16` - Entity ID
  - `len: u8` - Value length (1-8 bytes)
  - `value: [u8; 8]` - Value bytes

**Response Structure:**
- `success_count: u8` - How many succeeded
- `failed_count: u8` - How many failed
- `failed_mask: u16` - Bitmap of failures
  - Bit 0 = item[0] failed
  - Bit 1 = item[1] failed
  - etc.

### Example: Partial Failure

```
Request:
  Item 0: target_fps = 120  (valid: 10-240)
  Item 1: volume = 75       (valid: 0-100)
  Item 2: brightness = 255  (valid: 0-200) ← OUT OF RANGE!

Response:
  success_count: 2
  failed_count: 1
  failed_mask: 0b0100 (bit 2 set)
  
Client interprets:
  ✓ Item 0 (target_fps) succeeded
  ✓ Item 1 (volume) succeeded
  ✗ Item 2 (brightness) failed - value out of range
```

### Benefits

✅ **Reduced latency**: 1 round trip vs N round trips  
✅ **Lower overhead**: ~10 bytes per item vs ~20 bytes per frame  
✅ **Batch validation**: All validated together  
✅ **Partial success**: Some can succeed even if others fail  
✅ **Clear feedback**: Bitmap shows exactly which failed  

### Performance Comparison

| Operation | Individual SETs | Bulk SET |
|-----------|----------------|----------|
| **10 settings** | 10 round trips (~200ms) | 1 round trip (~20ms) |
| **20 settings** | 20 round trips (~400ms) | 1 round trip (~20ms) |
| **Overhead** | 20 bytes × N | 10 bytes × N + 20 |
| **Failed handling** | Stop at first error | All validated, report failures |

### Use Cases

**Profile Load:**
```rust
// Load entire profile in one request
SetMultiple {
    count: 5,
    items: [
        (brightness, 128),
        (contrast, 150),
        (gamma, 2.2 as bytes),
        (pixel_clock, 1000000),
        (name, [bytes...]),
    ]
}
```

**Settings Import:**
```rust
// Import configuration file
for chunk in settings.chunks(16) {
    send(SetMultiple { items: chunk });
    wait_for_response();
}
```

**UI Slider Release:**
```rust
// When user releases slider, commit all changed values
SetMultiple {
    items: changed_settings.iter().map(|(id, value)| ...)
}
```

---

## Protocol Handler Implementation

### Single SET

```rust
fn handle_set(id: u16, value: &[u8]) -> Response {
    // Find descriptor
    let desc = find_setting_descriptor(id)
        .ok_or(ErrorCode::InvalidEntity)?;
    
    // Validate and set
    match desc.validate_and_set(None, value) {
        Ok(()) => Response::SetResp {
            id,
            status: 0,  // Success!
        },
        Err(()) => Response::SetResp {
            id,
            status: ErrorCode::OutOfRange as u8,
        },
    }
}
```

### Bulk SET

```rust
fn handle_set_multiple(items: &[(u16, u8, [u8; 8])], count: u8) -> Response {
    let mut success_count = 0;
    let mut failed_count = 0;
    let mut failed_mask = 0u16;
    
    for (index, (id, len, value)) in items[..count as usize].iter().enumerate() {
        let value_slice = &value[..*len as usize];
        
        // Find descriptor
        let Some(desc) = find_setting_descriptor(*id) else {
            failed_count += 1;
            failed_mask |= 1 << index;
            continue;
        };
        
        // Validate and set
        match desc.validate_and_set(None, value_slice) {
            Ok(()) => {
                success_count += 1;
            }
            Err(()) => {
                failed_count += 1;
                failed_mask |= 1 << index;  // Mark this item as failed
            }
        }
    }
    
    Response::SetMultipleResp {
        success_count,
        failed_count,
        failed_mask,
    }
}
```

---

## Client Usage Examples

### Single SET with Error Handling

```python
# Python client
response = device.set_value(id=1, value=120)

if response.status == 0:
    print(f"✓ Setting {response.id} updated")
elif response.status == 5:  # OutOfRange
    print(f"✗ Setting {response.id} rejected: value out of range")
elif response.status == 3:  # ReadOnly
    print(f"✗ Setting {response.id} is read-only")
```

### Bulk SET with Error Handling

```python
# Set multiple values
response = device.set_multiple([
    (1, bytes([120, 0])),      # target_fps
    (2, bytes([75])),          # volume
    (3, bytes([200])),         # brightness
])

print(f"✓ {response.success_count} succeeded")
print(f"✗ {response.failed_count} failed")

# Check which ones failed
for i in range(3):
    if response.failed_mask & (1 << i):
        print(f"  Item {i} failed")
```

### UI Integration

```rust
// When user clicks "Apply All"
let changes = get_changed_settings();

if changes.len() <= 16 {
    // Send as one bulk request
    send_set_multiple(changes);
} else {
    // Send in chunks of 16
    for chunk in changes.chunks(16) {
        send_set_multiple(chunk);
    }
}
```

---

## Error Response Guidelines

### When to use SET_RESP with error status

✅ **Validation errors** (out of range, invalid enum)  
✅ **Permission errors** (read-only)  
✅ **Type errors** (wrong data type)  

### When to use ERROR response

✅ **Protocol errors** (unknown message type)  
✅ **Entity errors** (entity doesn't exist)  
✅ **System errors** (storage failure)  

### Status Codes

```rust
// SetResp.status values
0  = Success
1  = UnknownMessage (shouldn't happen for SET)
2  = InvalidEntity
3  = ReadOnly
4  = WriteOnly (shouldn't happen for settings)
5  = OutOfRange       // ← Most common validation error
6  = NotSubscribable
7  = BufferOverflow
255 = Generic error
```

---

## Summary

### Single SET
✅ Returns `SetResp` with ID and status  
✅ Status 0 = success, non-zero = error code  
✅ Client knows exactly what happened  

### Bulk SET
✅ Set up to 16 values in one request  
✅ 10x faster than individual requests  
✅ Partial success supported  
✅ Bitmap shows which items failed  
✅ Perfect for profile loading, config import, UI batch updates  

### Error Codes
✅ Clear, specific error codes  
✅ OutOfRange (5) for validation failures  
✅ ReadOnly (3) for write-protected values  
✅ InvalidEntity (2) for unknown IDs  

**Result:** Fast, reliable, informative protocol! 🎉
