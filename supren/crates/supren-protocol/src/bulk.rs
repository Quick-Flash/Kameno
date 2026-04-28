/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::entity::{SettingDescriptor, TelemetryDescriptor};

/// Iterator that chunks entity values into frame-sized batches
/// Each chunk fits within MAX_CHUNK_SIZE bytes (considering frame overhead)
pub struct BulkValueIterator<'a> {
    settings: &'a [SettingDescriptor],
    telemetry: &'a [TelemetryDescriptor],
    current_index: usize,
    kind: BulkKind,
}

#[derive(Debug, Clone, Copy)]
pub enum BulkKind {
    Settings,
    Telemetry,
}

impl<'a> BulkValueIterator<'a> {
    pub fn new_settings(settings: &'a [SettingDescriptor]) -> Self {
        Self {
            settings,
            telemetry: &[],
            current_index: 0,
            kind: BulkKind::Settings,
        }
    }

    pub fn new_telemetry(telemetry: &'a [TelemetryDescriptor]) -> Self {
        Self {
            settings: &[],
            telemetry,
            current_index: 0,
            kind: BulkKind::Telemetry,
        }
    }

    /// Get next chunk of values (up to 16 values, each up to 8 bytes)
    /// Returns None when done
    pub fn next_chunk(&mut self, chunk_buf: &mut [(u16, [u8; 8])]) -> Option<usize> {
        let total_count = match self.kind {
            BulkKind::Settings => self.settings.len(),
            BulkKind::Telemetry => self.telemetry.len(),
        };

        if self.current_index >= total_count {
            return None;
        }

        let mut count = 0;
        let max_per_chunk = chunk_buf.len().min(16);

        while count < max_per_chunk && self.current_index < total_count {
            let (id, value_bytes) = match self.kind {
                BulkKind::Settings => self.get_setting_value(self.current_index)?,
                BulkKind::Telemetry => self.get_telemetry_value(self.current_index)?,
            };

            chunk_buf[count] = (id, value_bytes);
            count += 1;
            self.current_index += 1;
        }

        Some(count)
    }

    fn get_setting_value(&self, index: usize) -> Option<(u16, [u8; 8])> {
        let setting = self.settings.get(index)?;
        let id = setting.info().id;

        // Call getter and serialize to bytes
        let value = match setting {
            SettingDescriptor::U8 { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf[0] = v;
                buf
            }
            SettingDescriptor::U16 { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf[..2].copy_from_slice(&v.to_le_bytes());
                buf
            }
            SettingDescriptor::U32 { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf[..4].copy_from_slice(&v.to_le_bytes());
                buf
            }
            SettingDescriptor::U64 { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf.copy_from_slice(&v.to_le_bytes());
                buf
            }
            SettingDescriptor::F32 { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf[..4].copy_from_slice(&v.to_le_bytes());
                buf
            }
            SettingDescriptor::Bool { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf[0] = if v { 1 } else { 0 };
                buf
            }
            SettingDescriptor::Enum { getter, .. } => {
                let v = getter(None);
                let mut buf = [0u8; 8];
                buf[0] = v;
                buf
            }
            _ => return None,
        };

        Some((id, value))
    }

    fn get_telemetry_value(&self, index: usize) -> Option<(u16, [u8; 8])> {
        let telemetry = self.telemetry.get(index)?;
        let id = telemetry.info().id;

        let value = match telemetry {
            TelemetryDescriptor::U8 { getter, .. } => {
                let v = getter();
                let mut buf = [0u8; 8];
                buf[0] = v;
                buf
            }
            TelemetryDescriptor::U16 { getter, .. } => {
                let v = getter();
                let mut buf = [0u8; 8];
                buf[..2].copy_from_slice(&v.to_le_bytes());
                buf
            }
            TelemetryDescriptor::U32 { getter, .. } => {
                let v = getter();
                let mut buf = [0u8; 8];
                buf[..4].copy_from_slice(&v.to_le_bytes());
                buf
            }
            TelemetryDescriptor::U64 { getter, .. } => {
                let v = getter();
                let mut buf = [0u8; 8];
                buf.copy_from_slice(&v.to_le_bytes());
                buf
            }
            TelemetryDescriptor::F32 { getter, .. } => {
                let v = getter();
                let mut buf = [0u8; 8];
                buf[..4].copy_from_slice(&v.to_le_bytes());
                buf
            }
            TelemetryDescriptor::Bool { getter, .. } => {
                let v = getter();
                let mut buf = [0u8; 8];
                buf[0] = if v { 1 } else { 0 };
                buf
            }
            _ => return None,
        };

        Some((id, value))
    }

    pub fn total_count(&self) -> u16 {
        match self.kind {
            BulkKind::Settings => self.settings.len() as u16,
            BulkKind::Telemetry => self.telemetry.len() as u16,
        }
    }
}
