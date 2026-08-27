/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(any(feature = "board-feather-rp2350", feature = "board-controller-wiring"))]
pub mod feather_rp2350;

#[cfg(feature = "board-controller-wiring")]
pub mod controller_wiring;

#[cfg(all(
    feature = "board-feather-rp2350",
    not(feature = "board-controller-wiring")
))]
pub use feather_rp2350::{
    AppCache, CPU_STATE, ESTIMATED_STORAGE_USAGE, Irqs, MAX_ENTITY_SIZE, SCHEMA_HASH,
    THREE_POS_SWITCH_MAX_COUNT, TOTAL_CORES, TOTAL_TASKS, TWO_POS_SWITCH_MAX_COUNT,
    all_entity_group_names, all_setting_descriptors, check_storage_version, dispatch_apply_setting,
    dispatch_get, dispatch_get_default, dispatch_set_instance, dispatch_set_multiple,
    entity_instance_count, get_cached_active_profiles, get_cached_global_settings,
    get_cached_hardware_settings, init_and_spawn, init_entity_defaults, load_instance_into_cache,
    refresh_cache, reset_all_to_defaults, update_and_queue_hardware_settings,
    update_and_queue_profiles,
};

#[cfg(feature = "board-controller-wiring")]
pub use controller_wiring::*;

#[cfg(not(any(feature = "board-feather-rp2350", feature = "board-controller-wiring")))]
compile_error!(
    "No board feature selected. Enable one: board-feather-rp2350 or board-controller-wiring"
);
