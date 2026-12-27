/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

pub(super) fn generate_dispatch(registry: &RegistryDef, selection_group_idx: u8) -> Result<TokenStream> {
    let mut get_arms: Vec<TokenStream> = Vec::new();
    let mut default_arms: Vec<TokenStream> = Vec::new();
    let mut apply_fns: Vec<TokenStream> = Vec::new();
    let mut static_defaults: Vec<TokenStream> = Vec::new();
    let mut group_constants: Vec<TokenStream> = Vec::new();
    let mut instance_count_arms: Vec<TokenStream> = Vec::new();
    let mut load_instance_arms: Vec<TokenStream> = Vec::new();

    for (group_idx, entry) in registry.entries.iter().enumerate() {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let group_idx = group_idx as u8;
        let instances = entry.instances;
        let is_multi = instances != 1;

        let default_static_name =
            format_ident!("DEFAULT_{}", field_name.to_string().to_uppercase());
        static_defaults.push(quote! {
            static #default_static_name: #ty = #ty::const_default();
        });

        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let group_const_ident = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        group_constants.push(quote! { pub const #group_const_ident: u8 = #group_idx; });

        let cache_field = if !is_multi {
            quote! { cache.#field_name }
        } else {
            let active_name = format_ident!("active_{}", field_name);
            quote! { cache.#active_name }
        };

        get_arms.push(quote! {
            #group_idx => {
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let base = &#cache_field as *const #ty as *const u8;
                let bytes = unsafe { core::slice::from_raw_parts(base.add(offset), size) };
                kameno_protocol::EntityValue::from_bytes(dt, bytes)
            }
        });

        default_arms.push(quote! {
            #group_idx => {
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let base = &#default_static_name as *const #ty as *const u8;
                let bytes = unsafe { core::slice::from_raw_parts(base.add(offset), size) };
                kameno_protocol::EntityValue::from_bytes(dt, bytes)
            }
        });

        let apply_fn_name = format_ident!("apply_{}_setting", field_name);
        apply_fns.push(quote! {
            pub fn #apply_fn_name(id: u16, bytes: &[u8], target: &mut #ty) -> bool {
                let desc = match find_setting_descriptor(id) {
                    Some(d) if d.entity_group == #group_idx => d,
                    _ => return false,
                };
                if desc.validate_bytes(bytes).is_err() {
                    return false;
                }
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let full_size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let copy_size = full_size.min(bytes.len());
                if copy_size > 0 {
                    unsafe {
                        let dest = (target as *mut #ty as *mut u8).add(offset);
                        core::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, copy_size);
                        if copy_size < full_size {
                            dest.add(copy_size).write_bytes(0, full_size - copy_size);
                        }
                    }
                }
                true
            }
        });

        // entity_instance_count arm (generated into regular fn scope, no $crate needed)
        instance_count_arms.push(quote! {
            #group_idx => <#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT
        });

        // __kameno_load_instance! arm — only for multi-instance groups
        if is_multi {
            let active_field = format_ident!("active_{}", field_name);
            load_instance_arms.push(quote! {
                #group_idx => {
                    // Active index lives in _selection, not a parent entity field.
                    let __active = $cache._selection.#field_name as usize;
                    if $idx != __active
                        && $idx < <$crate::#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT
                    {
                        let __key = kameno_protocol::storage::entity_key::<$crate::#ty>(Some($idx));
                        if let Some(__val) = crate::settings::storage::load_value::<$crate::#ty>(__key).await {
                            $cache.#active_field = __val;
                        }
                    }
                }
            });
        }
    }
    // _SelectionState: non-instanced, always 1 instance
    instance_count_arms.push(quote! { #selection_group_idx => 1usize });
    // entity group constant
    group_constants.push(quote! {
        pub const SELECTION_STATE_ENTITY_GROUP: u8 = #selection_group_idx;
    });
    // dispatch_get for _SelectionState
    get_arms.push(quote! {
        #selection_group_idx => {
            let offset = desc.field_offset as usize;
            let base = &cache._selection as *const _SelectionState as *const u8;
            let bytes = unsafe { core::slice::from_raw_parts(base.add(offset), 1) };
            kameno_protocol::EntityValue::from_bytes(kameno_protocol::DataType::U8, bytes)
        }
    });
    // No apply__selection_setting helper here: _SelectionState writes are
    // fully handled by the set_active_<field> bridge fns above (bounds-
    // checked against INSTANCE_COUNT, keeps the cache and flash write in
    // sync) via the __kameno_core_dispatch! arm for _SelectionState. An
    // earlier direct-unsafe-write variant of this helper existed alongside
    // that bridge with zero call sites, no bounds check, and no cache/flash
    // sync — removed rather than patched, since the bridge already
    // implements this correctly.

    Ok(quote! {
        #(#group_constants)*
        #(#static_defaults)*

        pub fn find_setting_descriptor(id: u16) -> Option<&'static kameno_protocol::SettingDescriptor> {
            let idx = id.wrapping_sub(1) as usize;
            let result = _DESCRIPTORS_STATIC.get(idx);
            debug_assert!(
                result.map_or(true, |d| d.id == id),
                "descriptor id/index mismatch — define_settings! ordering is broken"
            );
            result
        }

        pub fn all_setting_descriptors() -> &'static [kameno_protocol::SettingDescriptor] {
            &_DESCRIPTORS_STATIC
        }

        pub fn dispatch_get<'a>(id: u16, cache: &'a AppCache) -> Option<kameno_protocol::EntityValue<'a>> {
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#get_arms)*
                _ => None,
            }
        }

        pub fn dispatch_get_default(id: u16) -> Option<kameno_protocol::EntityValue<'static>> {
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#default_arms)*
                _ => None,
            }
        }

        pub fn validate_setting(id: u16, bytes: &[u8]) -> Result<(), &'static str> {
            let desc = find_setting_descriptor(id).ok_or("unknown setting id")?;
            desc.validate_bytes(bytes)
        }

        /// Returns the number of instances for a given entity group index.
        pub fn entity_instance_count(group: u8) -> usize {
            match group {
                #(#instance_count_arms,)*
                _ => 0,
            }
        }

        #(#apply_fns)*

        // Bridge macro: mutates a base AppCache to load the specified (group, idx) instance.
        // Async — must be used inside an async context.
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_load_instance {
            ($group:expr, $idx:expr, $cache:expr) => {
                match $group {
                    #(#load_instance_arms,)*
                    _ => {}
                }
            };
        }
    })
}
