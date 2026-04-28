/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Efficient handling of replicated settings (profiles)
//!
//! Instead of duplicating descriptors for each instance, we store:
//! - ONE descriptor template with constraints
//! - Separate storage for actual values
//! - Instance-aware getters/setters

use crate::entity::{EntityInfo, SettingDescriptor};

/// Template for a replicated setting field
/// Stores the metadata (min/max/variants) ONCE
pub struct ReplicatedSettingTemplate {
    pub base_id: u16,
    pub name: &'static str,
    pub group: &'static str,
    pub instance_count: u16,
    pub descriptor_template: SettingDescriptor,
}

impl ReplicatedSettingTemplate {
    /// Get descriptor for a specific instance
    /// Returns a descriptor with the correct ID and instance number
    pub fn get_descriptor(&self, instance: u16) -> Option<SettingDescriptor> {
        if instance >= self.instance_count {
            return None;
        }

        let id = self.base_id + (instance * 1000);

        // Clone template and update ID and instance
        let mut desc = self.descriptor_template.clone();

        // Update the info with instance-specific ID
        match &mut desc {
            SettingDescriptor::U8 {
                info,
                instance: inst,
                ..
            } => {
                *info = EntityInfo {
                    id,
                    name: self.name,
                    group: self.group,
                };
                *inst = Some(instance);
            }
            SettingDescriptor::U16 {
                info,
                instance: inst,
                ..
            } => {
                *info = EntityInfo {
                    id,
                    name: self.name,
                    group: self.group,
                };
                *inst = Some(instance);
            }
            SettingDescriptor::U32 {
                info,
                instance: inst,
                ..
            } => {
                *info = EntityInfo {
                    id,
                    name: self.name,
                    group: self.group,
                };
                *inst = Some(instance);
            }
            SettingDescriptor::U64 {
                info,
                instance: inst,
                ..
            } => {
                *info = EntityInfo {
                    id,
                    name: self.name,
                    group: self.group,
                };
                *inst = Some(instance);
            }
            SettingDescriptor::Bool {
                info,
                instance: inst,
                ..
            } => {
                *info = EntityInfo {
                    id,
                    name: self.name,
                    group: self.group,
                };
                *inst = Some(instance);
            }
            SettingDescriptor::Enum {
                info,
                instance: inst,
                ..
            } => {
                *info = EntityInfo {
                    id,
                    name: self.name,
                    group: self.group,
                };
                *inst = Some(instance);
            }
            _ => {}
        }

        Some(desc)
    }

    /// Get descriptor for specific instance by ID lookup
    pub fn get_descriptor_by_id(&self, id: u16) -> Option<SettingDescriptor> {
        // Calculate which instance this ID belongs to
        if id < self.base_id {
            return None;
        }

        let offset = id - self.base_id;
        let instance = offset / 1000;

        if instance >= self.instance_count {
            return None;
        }

        self.get_descriptor(instance)
    }
}

/// Iterator over all instances of a replicated setting
pub struct ReplicatedSettingIterator {
    template: &'static ReplicatedSettingTemplate,
    current_instance: u16,
}

impl ReplicatedSettingIterator {
    pub fn new(template: &'static ReplicatedSettingTemplate) -> Self {
        Self {
            template,
            current_instance: 0,
        }
    }
}

impl Iterator for ReplicatedSettingIterator {
    type Item = SettingDescriptor;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current_instance >= self.template.instance_count {
            return None;
        }

        let desc = self.template.get_descriptor(self.current_instance);
        self.current_instance += 1;
        desc
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = (self.template.instance_count - self.current_instance) as usize;
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for ReplicatedSettingIterator {
    fn len(&self) -> usize {
        (self.template.instance_count - self.current_instance) as usize
    }
}

/// Helper trait for types that store replicated settings
pub trait ReplicatedStorage<T> {
    /// Get reference to instance
    fn get_instance(instance: u16) -> Option<&'static T>;

    /// Update instance
    fn update_instance<F>(instance: u16, f: F) -> Result<(), ()>
    where
        F: FnOnce(&mut T);
}

/// Macro to generate replicated getters/setters
///
/// Example usage:
/// ```ignore
/// replicated_getter!(Profile, brightness, u8, 64)
/// ```
#[macro_export]
macro_rules! replicated_getter {
    ($type:ty, $field:ident, $instance_count:expr) => {
        |instance: u16| -> Option<_> {
            if instance >= $instance_count {
                return None;
            }
            Some(<$type as ReplicatedStorage<$type>>::get_instance(instance)?.$field)
        }
    };
}

#[macro_export]
macro_rules! replicated_setter {
    ($type:ty, $field:ident, $instance_count:expr) => {
        |instance: u16, value| -> Result<(), ()> {
            if instance >= $instance_count {
                return Err(());
            }
            <$type as ReplicatedStorage<$type>>::update_instance(instance, |profile| {
                profile.$field = value;
            })
        }
    };
}
