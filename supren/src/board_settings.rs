/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Selected-board settings interface used by shared tasks.
//!
//! Board modules keep registry declarations and hardware defaults. Shared
//! firmware accesses only settings values and generated dispatch functions.

#[cfg(feature = "board-feather-rp2350")]
pub use crate::boards::feather_rp2350::{
    AppCache, ESTIMATED_STORAGE_USAGE, MAX_ENTITY_SIZE, SCHEMA_HASH, THREE_POS_SWITCH_MAX_COUNT,
    TWO_POS_SWITCH_MAX_COUNT, all_entity_group_names, all_setting_descriptors,
    check_storage_version, dispatch_apply_setting, dispatch_get, dispatch_get_default,
    dispatch_set_instance, dispatch_set_multiple, entity_instance_count, get_cached__selection,
    get_cached_active_profiles, get_cached_battery_settings, get_cached_elrs_settings,
    get_cached_global_settings, get_cached_hardware_settings, init_entity_defaults,
    load_instance_into_cache, refresh_cache, reset_all_to_defaults,
    update_and_queue_hardware_settings, update_and_queue_profiles,
};
