/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use task_runtime::cpu_monitor::CpuStats;
use supren_protocol::Protocol;

/// Telemetry data - lives in static memory for zero-copy reads
/// Updated by various tasks, read by protocol handler
pub struct TelemetryData {
    pub cpu: &'static CpuStats<crate::TOTAL_TASKS, crate::TOTAL_CORES>,
    pub system: SystemTelemetry,
}

/// System-level telemetry (zero-overhead atomics)
pub struct SystemTelemetry {
    pub uptime_ms: AtomicU64,
    pub heap_free: AtomicU32,
    pub frame_count: AtomicU64,
}

impl SystemTelemetry {
    pub const fn new() -> Self {
        Self {
            uptime_ms: AtomicU64::new(0),
            heap_free: AtomicU32::new(0),
            frame_count: AtomicU64::new(0),
        }
    }
    
    pub fn uptime_ms(&self) -> u64 {
        self.uptime_ms.load(Ordering::Relaxed)
    }
    
    pub fn heap_free(&self) -> u32 {
        self.heap_free.load(Ordering::Relaxed)
    }
    
    pub fn frame_count(&self) -> u64 {
        self.frame_count.load(Ordering::Relaxed)
    }
}

pub static SYSTEM_TELEMETRY: SystemTelemetry = SystemTelemetry::new();

/// Get CPU stats reference (zero-copy)
pub fn get_cpu_stats() -> Option<&'static CpuStats<crate::TOTAL_TASKS, crate::TOTAL_CORES>> {
    // Will poll the CPU_STATE signal
    crate::CPU_STATE.try_take()
}

/// Telemetry entity descriptors - generated manually for now
/// TODO: Generate via derive macro once implemented
pub fn telemetry_entities() -> &'static [supren_protocol::entity::EntityDescriptor] {
    use supren_protocol::entity::{EntityDescriptor, EntityKind, DataType, EntityFlags, EntityValue};
    
    static ENTITIES: &[EntityDescriptor] = &[
        // System telemetry
        EntityDescriptor {
            id: 1000,
            kind: EntityKind::Telemetry,
            datatype: DataType::U64,
            name: "uptime_ms",
            group: "system",
            flags: EntityFlags::new().with_readable().with_subscribable(),
            instance: None,
            min: None,
            max: None,
            default: None,
            enum_variants: None,
            getter: Some(|| {
                EntityValue::U64(SYSTEM_TELEMETRY.uptime_ms())
            }),
            setter: None,
        },
        EntityDescriptor {
            id: 1001,
            kind: EntityKind::Telemetry,
            datatype: DataType::U32,
            name: "heap_free",
            group: "system",
            flags: EntityFlags::new().with_readable().with_subscribable(),
            instance: None,
            min: None,
            max: None,
            default: None,
            enum_variants: None,
            getter: Some(|| {
                EntityValue::U32(SYSTEM_TELEMETRY.heap_free())
            }),
            setter: None,
        },
        // CPU telemetry will be added when CPU_STATE is available
    ];
    
    ENTITIES
}

/// Update system telemetry (called from main loop or dedicated task)
pub fn update_system_telemetry() {
    let uptime = embassy_time::Instant::now().as_millis();
    SYSTEM_TELEMETRY.uptime_ms.store(uptime, Ordering::Relaxed);
    
    // TODO: Add heap tracking if needed
    // SYSTEM_TELEMETRY.heap_free.store(get_heap_free(), Ordering::Relaxed);
}
