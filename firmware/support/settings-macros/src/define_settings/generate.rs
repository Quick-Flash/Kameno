/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

pub(super) fn generate(input: MacroInput) -> Result<TokenStream> {
    // Macro-time validation: step overflow, etc.
    for s in &input.structs {
        validate_struct_fields(&s.fields)?;
    }

    for entry in &input.registry.entries {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        if !input.structs.iter().any(|s| s.name == ty_name) {
            return Err(syn::Error::new_spanned(
                &entry.ty,
                format!("no struct `{}` found in define_settings!", ty_name),
            ));
        }
    }

    type StructMeta = (String, u8, u16, usize, usize);
    // Collect multi-instance entries — these get a field in _SelectionState
    let multi_entries: Vec<&RegistryEntry> = input
        .registry
        .entries
        .iter()
        .filter(|e| e.instances != 1)
        .collect();
    let selection_group_idx: u8 = input.registry.entries.len() as u8;

    let mut meta_list: Vec<StructMeta> = Vec::new();
    let mut next_id: u16 = 1;
    let mut cumulative: usize = 0;

    for (group_idx, entry) in input.registry.entries.iter().enumerate() {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let leaf_count: usize = s.fields.iter().map(|f| collect_leaves(f).len()).sum();
        meta_list.push((ty_name, group_idx as u8, next_id, leaf_count, cumulative));
        next_id += leaf_count as u16;
        cumulative += leaf_count;
    }

    // _SelectionState has one u8 field per multi-instance registry entry.
    let selection_leaf_count = multi_entries.len();
    let selection_first_id = next_id;
    let selection_cumulative = cumulative;
    next_id += selection_leaf_count as u16;
    cumulative += selection_leaf_count;

    // Pre-compute selection group constants used in ProtocolSettings impls and descriptor tokens.
    let selection_n_fields_lit = proc_macro2::Literal::usize_unsuffixed(selection_leaf_count);
    let _sel_group_idx = selection_group_idx; // used only in generate_dispatch
    let _sel_first_id = selection_first_id; // reserved for future schema hash extension
    let sel_cumul = selection_cumulative;
    let sel_end = sel_cumul + selection_leaf_count;

    let total_descriptor_count = cumulative;

    // Setting ID constants for single-leaf fields (usable by callers without string comparisons)
    let mut id_constants: Vec<TokenStream> = Vec::new();
    for (ty_name, _, first_id, _, _) in &meta_list {
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let struct_prefix = to_screaming_snake(ty_name);
        let mut current_id = *first_id;
        for field in &s.fields {
            let leaves = collect_leaves(field);
            if leaves.len() == 1 {
                let field_upper = field.name.to_string().to_uppercase();
                let const_ident =
                    format_ident!("{}_{}_{}", struct_prefix, field_upper, "SETTING_ID");
                id_constants.push(quote! { pub const #const_ident: u16 = #current_id; });
            }
            current_id += leaves.len() as u16;
        }
    }
    // ID constants for _SelectionState fields (one per multi-instance entry)
    for (id_offset, entry) in multi_entries.iter().enumerate() {
        let sel_id = selection_first_id + id_offset as u16;
        let fname_upper = entry.field_name.to_string().to_uppercase();
        let const_ident = format_ident!("SELECTION_STATE_{}_SETTING_ID", fname_upper);
        id_constants.push(quote! { pub const #const_ident: u16 = #sel_id; });
    }

    // Schema hash: FNV-1a over all descriptor data, computed at macro expansion time
    let schema_hash = compute_schema_hash(&meta_list, &input.structs);
    let schema_hash_const = quote! { pub const SCHEMA_HASH: u32 = #schema_hash; };

    // Global descriptor static — user entities + _SelectionState
    let mut all_descriptor_tokens: Vec<TokenStream> = Vec::new();
    for (ty_name, entity_group, first_id, _, _) in &meta_list {
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let struct_ident = &s.name;
        let mut current_id = *first_id;

        for field in &s.fields {
            for leaf in collect_leaves(field) {
                let id = current_id;
                current_id += 1;
                let flags = leaf_flags_byte(&leaf);
                let cbs = leaf_constraints_bytes(&leaf);
                let name_str = leaf_name_str(&leaf.path);
                let offset_ts = generate_leaf_offset(struct_ident, &leaf.path);

                let enum_variants_expr: TokenStream = match &leaf.spec {
                    LeafSpec::Enum { ty } => quote! {
                        Some(<#ty as kameno_protocol::ProtocolEnum>::VARIANTS)
                    },
                    _ => quote! { None },
                };

                all_descriptor_tokens.push(quote! {
                    kameno_protocol::SettingDescriptor {
                        id: #id,
                        name: #name_str,
                        entity_group: #entity_group,
                        flags: #flags,
                        field_offset: #offset_ts,
                        constraints: [#(#cbs),*],
                        enum_variants: #enum_variants_expr,
                    }
                });
            }
        }
    }
    // _SelectionState descriptors: one u8 field per multi-instance entry.
    // flags = 0x08 (has_max); constraint c[1] = count-1 (evaluated at Rust compile time).
    for (slot_idx, entry) in multi_entries.iter().enumerate() {
        {
            let sel_id = selection_first_id + slot_idx as u16;
            let name_str = entry.field_name.to_string();
            let slot_idx_lit = slot_idx as u16;
            let instances_ts = &entry.instances_ts;
            let ty = &entry.ty;
            all_descriptor_tokens.push(quote! {
                kameno_protocol::SettingDescriptor {
                    id: #sel_id,
                    name: #name_str,
                    entity_group: #selection_group_idx,
                    flags: 0x08u8, // has_max
                    field_offset: #slot_idx_lit,
                    constraints: const {
                        let mut c = [0u8; 16];
                        // max = INSTANCE_COUNT - 1, evaluated by Rust compiler
                        c[1] = (<#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT as u8)
                            .wrapping_sub(1);
                        // Suppress unused warning when instances_ts is a literal
                        let _ = (#instances_ts as usize);
                        c
                    },
                    enum_variants: None,
                }
            });
        }
    }

    let all_descriptors_static = quote! {
        pub const ALL_SETTING_DESCRIPTORS: [kameno_protocol::SettingDescriptor; #total_descriptor_count] = [
            #(#all_descriptor_tokens),*
        ];
        static _DESCRIPTORS_STATIC: [kameno_protocol::SettingDescriptor; #total_descriptor_count] =
            ALL_SETTING_DESCRIPTORS;
    };

    // Struct definitions
    let mut struct_tokens: Vec<TokenStream> = Vec::new();
    for s in &input.structs {
        struct_tokens.push(generate_struct(s)?);
    }

    // ProtocolSettings impls for user entities
    let mut protocol_impls: Vec<TokenStream> = Vec::new();
    for (ty_name, _group, _first_id, leaf_count, start_idx) in &meta_list {
        let struct_ident = format_ident!("{}", ty_name);
        let start = *start_idx;
        let end = start + leaf_count;
        let count = *leaf_count;
        protocol_impls.push(quote! {
            impl kameno_protocol::ProtocolSettings for #struct_ident {
                const DESCRIPTOR_COUNT: usize = #count;
                fn settings() -> &'static [kameno_protocol::SettingDescriptor] {
                    &_DESCRIPTORS_STATIC[#start..#end]
                }
                fn groups() -> &'static [kameno_protocol::GroupInfo] { &[] }
            }
        });
    }
    // ProtocolSettings for _SelectionState (added after user descriptors)
    protocol_impls.push(quote! {
        impl kameno_protocol::ProtocolSettings for _SelectionState {
            const DESCRIPTOR_COUNT: usize = #selection_n_fields_lit;
            fn settings() -> &'static [kameno_protocol::SettingDescriptor] {
                &_DESCRIPTORS_STATIC[#sel_cumul..#sel_end]
            }
            fn groups() -> &'static [kameno_protocol::GroupInfo] { &[] }
        }
    });

    // StorageEntity impls + AppCache + storage size constants
    let mut storage_impls: Vec<TokenStream> = Vec::new();
    let mut cache_fields: Vec<TokenStream> = Vec::new();
    let mut cache_defaults: Vec<TokenStream> = Vec::new();
    let mut max_size_stmts: Vec<TokenStream> = Vec::new();
    let mut usage_terms: Vec<TokenStream> = Vec::new();
    let mut init_info_entries: Vec<TokenStream> = Vec::new();
    let mut serialize_arms: Vec<TokenStream> = Vec::new();
    // STORAGE_KEY for each entity is generated as a chained const expression so that
    // Rust evaluates it correctly even when the count is a named constant (not a literal).
    //   Entry 0: STORAGE_KEY = 1
    //   Entry N: STORAGE_KEY = <PrevTy as StorageEntity>::STORAGE_KEY
    //                        + <PrevTy as StorageEntity>::INSTANCE_COUNT as u16
    // This means NUM_PROFILES=64 produces the correct key (not the 256 that a macro-time
    // reservation would give), because INSTANCE_COUNT is resolved by Rust's const eval.
    let mut prev_ty: Option<&syn::Path> = None;

    for (entry_idx, entry) in input.registry.entries.iter().enumerate() {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let instances = entry.instances;
        let instances_ts = &entry.instances_ts;
        let is_multi = instances != 1;

        // STORAGE_KEY as a Rust const expression (no macro-time literal needed)
        let storage_key_expr: TokenStream = if let Some(prev) = prev_ty {
            quote! {
                <#prev as kameno_protocol::storage::StorageEntity>::STORAGE_KEY
                    + <#prev as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT as u16
            }
        } else {
            quote! { 1u16 }
        };

        // init_info_entries: use the const expression for the key
        init_info_entries.push(quote! { (#storage_key_expr, 1usize) });
        serialize_arms.push(quote! {
            #entry_idx => postcard::to_slice(&#ty::const_default(), __buf).map(|b| b.len()).unwrap_or(0)
        });

        if !is_multi {
            storage_impls.push(quote! {
                impl kameno_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key_expr;
                    fn decode_stored(bytes: &[u8]) -> Option<Self> {
                        Self::from_stored_bytes(bytes)
                    }
                }
            });
            cache_fields.push(quote! { pub #field_name: #ty });
            cache_defaults.push(quote! { #field_name: #ty::const_default() });
        } else {
            storage_impls.push(quote! {
                impl kameno_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key_expr;
                    fn decode_stored(bytes: &[u8]) -> Option<Self> {
                        Self::from_stored_bytes(bytes)
                    }
                    const IS_INSTANCED: bool = true;
                    const INSTANCE_COUNT: usize = #instances_ts;
                }
            });
            let active_name = format_ident!("active_{}", field_name);
            cache_fields.push(quote! { pub #active_name: #ty });
            cache_defaults.push(quote! { #active_name: #ty::const_default() });
        }

        max_size_stmts.push(quote! {
            { let s = <#ty as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE; if s > __max { __max = s; } }
        });
        usage_terms.push(quote! {
            + __aligned(<#ty as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE)
              * <#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT
        });

        prev_ty = Some(ty);
    }

    // _SelectionState storage key: chains from the last user entity, also using const eval.
    let selection_storage_key_expr: TokenStream = if let Some(prev) = prev_ty {
        quote! {
            <#prev as kameno_protocol::storage::StorageEntity>::STORAGE_KEY
                + <#prev as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT as u16
        }
    } else {
        quote! { 1u16 }
    };

    let n_entries = input.registry.entries.len() + 1; // +1 for _SelectionState
    // Add _SelectionState to storage/cache/init infrastructure.
    // (sel_group_idx, sel_cumul, sel_end, selection_n_fields_lit defined above at meta_list time)
    let sel_field_names: Vec<Ident> = multi_entries.iter().map(|e| e.field_name.clone()).collect();
    let sel_field_tys: Vec<TokenStream> = sel_field_names.iter().map(|_| quote! { u8 }).collect();
    let sel_defaults: Vec<TokenStream> =
        sel_field_names.iter().map(|n| quote! { #n: 0u8 }).collect();
    let sel_n_last = input.registry.entries.len(); // index in serialize_arms
    init_info_entries.push(quote! { (#selection_storage_key_expr, 1usize) });
    serialize_arms.push(quote! {
        #sel_n_last => postcard::to_slice(&_SelectionState::const_default(), __buf).map(|b| b.len()).unwrap_or(0)
    });
    max_size_stmts.push(quote! {
        { let s = <_SelectionState as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE; if s > __max { __max = s; } }
    });
    usage_terms.push(quote! {
        + __aligned(<_SelectionState as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE)
    });
    storage_impls.push(quote! {
        impl kameno_protocol::storage::StorageEntity for _SelectionState {
            const STORAGE_KEY: u16 = #selection_storage_key_expr;
        }
    });
    cache_fields.push(quote! { pub _selection: _SelectionState });
    cache_defaults.push(quote! { _selection: _SelectionState::const_default() });

    let selection_state_def = quote! {
        #[derive(
            Copy, Clone, Debug,
            serde::Serialize, serde::Deserialize,
            postcard::experimental::max_size::MaxSize,
        )]
        #[repr(C)]
        pub struct _SelectionState {
            #( pub #sel_field_names: #sel_field_tys ),*
        }
        impl _SelectionState {
            pub const fn const_default() -> Self { Self { #(#sel_defaults),* } }
        }
        impl Default for _SelectionState { fn default() -> Self { Self::const_default() } }
        impl _SelectionState {
            pub fn validate(self) -> Self { self }
        }
    };

    let core_entity_init_support = quote! {
        pub const CORE_ENTITY_INIT_INFO: [(u16, usize); #n_entries] = [#(#init_info_entries),*];

        pub fn serialize_core_entity_default(entity_idx: usize, __buf: &mut [u8]) -> usize {
            match entity_idx {
                #(#serialize_arms,)*
                _ => 0,
            }
        }
    };

    let storage_size_consts = quote! {
        /// Maximum serialized size of any single storage entity. Used as the flash buffer size.
        pub const MAX_ENTITY_SIZE: usize = {
            let mut __max = 0usize;
            #(#max_size_stmts)*
            __max
        };

        /// Estimated total flash usage across all storage entities and their instances.
        pub const ESTIMATED_STORAGE_USAGE: usize = {
            const __OVERHEAD: usize = 8;
            const __ALIGN: usize = 4;
            const fn __aligned(n: usize) -> usize {
                (n + __OVERHEAD).div_ceil(__ALIGN) * __ALIGN
            }
            0usize #(#usage_terms)*
        };
    };

    let app_cache = quote! {
        #[derive(Copy, Clone)]
        pub struct AppCache {
            #(#cache_fields),*
        }
        impl AppCache {
            pub const fn const_default() -> Self {
                Self { #(#cache_defaults),* }
            }
        }
        impl Default for AppCache {
            fn default() -> Self { Self::const_default() }
        }
    };

    let dispatch = generate_dispatch(&input.registry, selection_group_idx)?;
    let extra_impls = &input.extra_impls;

    // +1 for _SelectionState group
    let entity_group_count = input.registry.entries.len() as u8 + 1u8;
    let entity_group_count_usize = entity_group_count as usize;
    let next_id_val = next_id;
    let meta_constants = quote! {
        /// Total number of setting descriptors defined in this invocation.
        pub const SETTINGS_DESCRIPTOR_COUNT: usize = #total_descriptor_count;
        /// First setting ID available for extension (next after all defined settings).
        pub const SETTINGS_NEXT_ID: u16 = #next_id_val;
        /// First storage key available for extension (next after all defined entities).
        pub const SETTINGS_NEXT_STORAGE_KEY: u16 =
            <_SelectionState as kameno_protocol::storage::StorageEntity>::STORAGE_KEY + 1u16;
        /// Number of entity groups defined in this invocation.
        pub const SETTINGS_ENTITY_GROUP_COUNT: u8 = #entity_group_count;
    };

    // (name, entity_group) pairs for all core groups, including _SelectionState.
    // Names starting with '_' are internal and should not be shown in GUIs.
    let mut group_name_entries: Vec<TokenStream> = Vec::new();
    for (group_idx, entry) in input.registry.entries.iter().enumerate() {
        let name_str = entry.field_name.to_string();
        let group_u8 = group_idx as u8;
        group_name_entries.push(quote! { (#name_str, #group_u8) });
    }
    let sel_idx = selection_group_idx;
    group_name_entries.push(quote! { ("_selection", #sel_idx) });
    let entity_group_names_static = quote! {
        pub const ENTITY_GROUP_NAMES: [(&'static str, u8); #entity_group_count_usize] = [
            #(#group_name_entries),*
        ];
    };

    let count_assertions: Vec<TokenStream> = input
        .structs
        .iter()
        .flat_map(|s| collect_count_assertions(&s.fields))
        .collect();

    // ===== Bridge macros for extend_registry! =====
    // Generated from the registry; use $crate for settings types (resolves to kameno_core at
    // invocation, since lib.rs has `pub use settings::*`).
    // Use bare `crate` for firmware paths (resolves at the call site: the kameno binary).

    let mut bridge_accessor_items: Vec<TokenStream> = Vec::new();
    let mut bridge_queue_wrapper_items: Vec<TokenStream> = Vec::new();
    let mut bridge_load_stmts: Vec<TokenStream> = Vec::new();
    let mut bridge_dispatch_arms: Vec<TokenStream> = Vec::new();

    for entry in &input.registry.entries {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let is_multi = entry.instances != 1;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let entity_group_const = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        let update_fn = format_ident!("update_and_queue_{}", field_name);
        let apply_fn = format_ident!("apply_{}_setting", field_name);
        let dispatch_helper_fn = format_ident!("__kameno_apply_single_{}", field_name);

        let cache_field: Ident = if !is_multi {
            field_name.clone()
        } else {
            format_ident!("active_{}", field_name)
        };

        let accessor_name = format_ident!("get_cached_{}", cache_field);
        bridge_accessor_items.push(quote! {
            pub fn #accessor_name() -> $crate::#ty {
                crate::settings::storage::read_cached(|cache| cache.#cache_field)
            }
        });

        if !is_multi {
            bridge_queue_wrapper_items.push(quote! {
                pub async fn #update_fn<F>(updater: F)
                    -> crate::settings::storage::StorageResult<()>
                where
                    F: FnOnce(&mut $crate::#ty),
                {
                    crate::settings::storage::update_and_queue_entity(
                        |_| kameno_protocol::storage::entity_key::<$crate::#ty>(None),
                        |cache| cache.#field_name,
                        |cache, val| { cache.#field_name = val; },
                        updater,
                    ).await
                }
            });
            bridge_load_stmts.push(quote! {
                let #field_name = crate::settings::storage::load_value::<$crate::#ty>(
                    kameno_protocol::storage::entity_key::<$crate::#ty>(None)
                ).await.unwrap_or_default().validate();
            });
            bridge_dispatch_arms.push(quote! {
                __eg if __eg == $crate::#entity_group_const => {
                    // Prevents `dispatch_apply_setting`'s `match` from inlining
                    // every registry entry's update-and-queue call into one
                    // shared frame.
                    #[inline(never)]
                    async fn #dispatch_helper_fn(
                        id: u16,
                        bytes: &[u8],
                    ) -> crate::settings::storage::StorageResult<()> {
                        #update_fn(|__t| { $crate::#apply_fn(id, bytes, __t); }).await
                    }
                    #dispatch_helper_fn($id, $bytes).await
                }
            });
        } else {
            // Multi-instance: active index lives in _selection.field_name
            bridge_queue_wrapper_items.push(quote! {
                pub async fn #update_fn<F>(updater: F)
                    -> crate::settings::storage::StorageResult<()>
                where
                    F: FnOnce(&mut $crate::#ty),
                {
                    crate::settings::storage::update_and_queue_entity(
                        |cache| kameno_protocol::storage::entity_key::<$crate::#ty>(Some(cache._selection.#field_name as usize)),
                        |cache| cache.#cache_field,
                        |cache, val| { cache.#cache_field = val; },
                        updater,
                    ).await
                }
            });
            bridge_load_stmts.push(quote! {
                let #cache_field = crate::settings::storage::load_value::<$crate::#ty>(
                    kameno_protocol::storage::entity_key::<$crate::#ty>(
                        Some(_selection.#field_name as usize)
                    )
                ).await.unwrap_or_default().validate();
            });
            bridge_dispatch_arms.push(quote! {
                __eg if __eg == $crate::#entity_group_const => {
                    // Prevents `dispatch_apply_setting`'s `match` from inlining
                    // every registry entry's update-and-queue call into one
                    // shared frame.
                    #[inline(never)]
                    async fn #dispatch_helper_fn(
                        id: u16,
                        bytes: &[u8],
                    ) -> crate::settings::storage::StorageResult<()> {
                        #update_fn(|__t| { $crate::#apply_fn(id, bytes, __t); }).await
                    }
                    #dispatch_helper_fn($id, $bytes).await
                }
            });
        }
    }

    // Accessor and dispatch for _SelectionState.
    // Writing a _SelectionState field triggers set_active_<entry_name>.
    bridge_accessor_items.push(quote! {
        pub fn get_cached__selection() -> $crate::_SelectionState {
            crate::settings::storage::read_cached(|cache| cache._selection)
        }
    });
    // _selection must be loaded FIRST — multi-instance entries use it to pick their active slot.
    bridge_load_stmts.insert(
        0,
        quote! {
            let _selection = crate::settings::storage::load_value::<$crate::_SelectionState>(
                kameno_protocol::storage::entity_key::<$crate::_SelectionState>(None)
            ).await.unwrap_or_default();
        },
    );

    // Core cache struct fields (for AppCache construction in macros)
    let bridge_core_cache_fields: Vec<Ident> = input
        .registry
        .entries
        .iter()
        .map(|e| {
            if e.instances == 1 {
                e.field_name.clone()
            } else {
                format_ident!("active_{}", e.field_name)
            }
        })
        .chain(std::iter::once(format_ident!("_selection")))
        .collect();

    // Flash-write statements for reset_all_to_defaults
    let mut bridge_reset_write_stmts: Vec<TokenStream> = Vec::new();
    // +1 for _SelectionState
    let reset_write_count = input.registry.entries.len() + 1;
    let reset_count_lit = proc_macro2::Literal::usize_unsuffixed(reset_write_count);

    for entry in &input.registry.entries {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let is_multi = entry.instances != 1;
        let cache_field: Ident = if !is_multi {
            field_name.clone()
        } else {
            format_ident!("active_{}", field_name)
        };

        if !is_multi {
            bridge_reset_write_stmts.push(quote! {
                __batch.push(
                    kameno_protocol::storage::entity_key::<$crate::#ty>(None),
                    &__default_core.#field_name,
                )?;
            });
        } else {
            // Reset the default selected instance so cache and persisted selection agree.
            bridge_reset_write_stmts.push(quote! {
                {
                    let __reset_idx = __default_core._selection.#field_name as usize;
                    __batch.push(
                        kameno_protocol::storage::entity_key::<$crate::#ty>(Some(__reset_idx)),
                        &__default_core.#cache_field,
                    )?;
                }
            });
        }
    }
    // Also reset _SelectionState itself
    bridge_reset_write_stmts.push(quote! {
        __batch.push(
            kameno_protocol::storage::entity_key::<$crate::_SelectionState>(None),
            &__default_core._selection,
        )?;
    });

    // set_active_<field_name> functions: called when a _SelectionState field is written.
    // Active index now lives in _selection; no more parent entity writes needed.
    let mut bridge_set_active_fns: Vec<TokenStream> = Vec::new();
    for entry in input.registry.entries.iter().filter(|e| e.instances != 1) {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let cache_field = format_ident!("active_{}", field_name);
        let set_fn_name = format_ident!("set_active_{}", field_name);

        bridge_set_active_fns.push(quote! {
            pub async fn #set_fn_name(new_index: u8)
                -> crate::settings::storage::StorageResult<()>
            {
                use crate::settings::storage::StorageError;
                if new_index as usize
                    >= <$crate::#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT
                {
                    return Err(StorageError::InvalidProfileIndex);
                }
                let __mutation = crate::settings::storage::StorageMutation::new().await;
                let mut __cache = crate::settings::storage::get_cached_app_cache();
                if __cache._selection.#field_name == new_index { return Ok(()); }
                crate::settings::storage::wait_for_flash_queue_empty().await?;
                let __new_val = crate::settings::storage::load_value::<$crate::#ty>(
                    kameno_protocol::storage::entity_key::<$crate::#ty>(Some(new_index as usize))
                ).await.unwrap_or_default().validate();
                __cache._selection.#field_name = new_index;
                __cache.#cache_field = __new_val;
                crate::settings::storage::try_queue_flash_write(
                    kameno_protocol::storage::entity_key::<$crate::_SelectionState>(None),
                    &__cache._selection,
                )?;
                __mutation.replace(__cache);
                Ok(())
            }
        });
    }
    // __kameno_core_dispatch! arm for _SelectionState: routes writes to set_active_<field> fns.
    {
        let sel_eg = selection_group_idx;
        let mut sel_arms: Vec<TokenStream> = Vec::new();
        for entry in multi_entries.iter() {
            let fname = &entry.field_name;
            let fname_upper = fname.to_string().to_uppercase();
            let setting_id_const = format_ident!("SELECTION_STATE_{}_SETTING_ID", fname_upper);
            let set_fn_name = format_ident!("set_active_{}", fname);
            sel_arms.push(quote! {
                if $id == $crate::#setting_id_const && !$bytes.is_empty() {
                    return #set_fn_name($bytes[0]).await;
                }
            });
        }
        bridge_dispatch_arms.push(quote! {
            __eg if __eg == #sel_eg => {
                #(#sel_arms)*
                Err(crate::settings::storage::StorageError::StorageFailed)
            }
        });
    }

    // __kameno_batch_apply_core!($items, $count, $active, $success, $failed_mask, $failed_count)
    // Expands the per-entity batching passes for all core registry entries.
    // Called from extend_registry!-generated dispatch_set_multiple.
    let mut bridge_batch_indexed_arms: Vec<TokenStream> = Vec::new();
    let mut bridge_batch_entity_arms: Vec<TokenStream> = Vec::new();

    // _SelectionState writes → call set_active_<field>
    for entry in multi_entries.iter() {
        let fname = &entry.field_name;
        let fname_upper = fname.to_string().to_uppercase();
        let setting_id_const = format_ident!("SELECTION_STATE_{}_SETTING_ID", fname_upper);
        let set_fn_name = format_ident!("set_active_{}", fname);
        bridge_batch_indexed_arms.push(quote! {
            for __i in 0..$count {
                if !$active[__i] { continue; }
                let (__id, __len, __value) = $items[__i];
                if __id == $crate::#setting_id_const && __len > 0 {
                    $active[__i] = false;
                    match #set_fn_name(__value[0]).await {
                        Ok(()) => $success += 1,
                        Err(_) => { $failed_mask |= 1u16 << __i; $failed_count += 1; }
                    }
                }
            }
        });
    }

    for entry in &input.registry.entries {
        let field_name = &entry.field_name;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let entity_group_const = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        let update_fn = format_ident!("update_and_queue_{}", field_name);
        let apply_fn = format_ident!("apply_{}_setting", field_name);
        let batch_helper_fn = format_ident!("__kameno_apply_batch_{}", field_name);

        bridge_batch_entity_arms.push(quote! {
            {
                // `#[inline(never)]` plus a real function boundary (not just
                // an inner block): this call's own `.await` would otherwise
                // flatten straight into `dispatch_set_multiple`'s async
                // state, and with one such call generated per registered
                // entity group, their locals stack up (the compiler can't
                // prove enough about disjoint sequential await-spanning
                // locals to reuse one slot) instead of each being freed on
                // return.
                #[inline(never)]
                async fn #batch_helper_fn(
                    items: &[(u16, u8, [u8; 8]); 16],
                    count: usize,
                    active: &mut [bool; 16],
                    success: &mut u8,
                    failed_mask: &mut u16,
                    failed_count: &mut u8,
                ) {
                    let __ok = #update_fn(|__entity| {
                        for __i in 0..count {
                            if !active[__i] { continue; }
                            let (__id, __len, __value) = items[__i];
                            if find_setting_descriptor(__id)
                                .is_some_and(|__d| __d.entity_group == $crate::#entity_group_const)
                            {
                                $crate::#apply_fn(__id, &__value[..__len as usize], __entity);
                            }
                        }
                    }).await.is_ok();
                    for __i in 0..count {
                        if !active[__i] { continue; }
                        let (__id, _, _) = items[__i];
                        if find_setting_descriptor(__id)
                            .is_some_and(|__d| __d.entity_group == $crate::#entity_group_const)
                        {
                            active[__i] = false;
                            if __ok { *success += 1; } else { *failed_mask |= 1u16 << __i; *failed_count += 1; }
                        }
                    }
                }

                let __has = (0..$count).any(|__i| {
                    $active[__i] && find_setting_descriptor($items[__i].0)
                        .is_some_and(|__d| __d.entity_group == $crate::#entity_group_const)
                });
                if __has {
                    #batch_helper_fn(
                        &$items,
                        $count,
                        &mut $active,
                        &mut $success,
                        &mut $failed_mask,
                        &mut $failed_count,
                    ).await;
                }
            }
        });
    }

    let bridge_batch_apply_core_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_batch_apply_core {
            ($items:ident, $count:ident, $active:ident, $success:ident, $failed_mask:ident, $failed_count:ident) => {
                #(#bridge_batch_indexed_arms)*
                #(#bridge_batch_entity_arms)*
            };
        }
    };

    // __kameno_core_fns!() — no ext-field dependency
    let bridge_core_fns_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_core_fns {
            () => {
                #(#bridge_accessor_items)*
                #(#bridge_queue_wrapper_items)*

                pub async fn check_storage_version() -> bool {
                    crate::settings::storage::load_value::<$crate::GlobalSettings>(
                        kameno_protocol::storage::entity_key::<$crate::GlobalSettings>(None)
                    ).await
                    .map(|__s| __s.version == $crate::VERSION)
                    .unwrap_or(false)
                }
            };
        }
    };

    // __kameno_active_fns!({ ext_fields }) — needs ext fields for AppCache construction
    let bridge_active_fns_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_active_fns {
            ({ $($ext_fields_snapshot:tt)* }) => {
                #(#bridge_set_active_fns)*

                pub async fn reset_all_to_defaults()
                    -> crate::settings::storage::StorageResult<()>
                {
                    use crate::settings::storage::StorageError;
                    let __mutation = crate::settings::storage::StorageMutation::new().await;
                    if crate::settings::storage::flash_queue_len() + #reset_count_lit
                        > crate::settings::storage::FLASH_QUEUE_CAPACITY
                    {
                        return Err(StorageError::QueueFull);
                    }
                    let __default_core = $crate::AppCache::default();
                    let mut __batch = crate::settings::storage::FlashBatch::new();
                    #(#bridge_reset_write_stmts)*
                    __batch.commit()?;
                    __mutation.replace(AppCache {
                        core: __default_core,
                        $($ext_fields_snapshot)*
                    });
                    Ok(())
                }
            };
        }
    };

    // __kameno_load_core!() — block expr returning CoreAppCache loaded from flash
    let bridge_load_core_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_load_core {
            () => {{
                #(#bridge_load_stmts)*
                $crate::AppCache { #(#bridge_core_cache_fields),* }
            }};
        }
    };

    // __kameno_core_dispatch!($id, $bytes) — dispatch block for core entities
    let bridge_core_dispatch_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_core_dispatch {
            ($id:expr, $bytes:expr) => {{
                let __desc = find_setting_descriptor($id)
                    .ok_or(crate::settings::storage::StorageError::StorageFailed)?;
                match __desc.entity_group {
                    #(#bridge_dispatch_arms,)*
                    _ => Err(crate::settings::storage::StorageError::StorageFailed),
                }
            }};
        }
    };

    // __kameno_set_instance!(group, instance_idx, id, bytes)
    // Write `bytes` to field `id` in instance `instance_idx` of entity group `group`.
    // One arm per multi-instance core registry entry.  Each arm:
    //   1. Bounds-checks instance_idx
    //   2. Loads the entity from flash
    //   3. Applies the field change in-place
    //   4. Queues a flash write back
    //   5. If this is the active slot, also updates the live cache
    // Falls through to Err(StorageFailed) when no arm matches (non-instanced entity_group).
    let mut set_instance_arms: Vec<TokenStream> = Vec::new();
    for entry in multi_entries.iter() {
        let field_name = &entry.field_name;
        let ty = &entry.ty;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let entity_group_const = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        let apply_fn = format_ident!("apply_{}_setting", field_name);
        let cache_field = format_ident!("active_{}", field_name);

        set_instance_arms.push(quote! {
            if $group == $crate::#entity_group_const {
                let __idx = $instance_idx as usize;
                if __idx >= <$crate::#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT {
                    return Err(crate::settings::storage::StorageError::InvalidProfileIndex);
                }
                let __mutation = crate::settings::storage::StorageMutation::new().await;
                crate::settings::storage::wait_for_flash_queue_empty().await?;
                let mut __cache = crate::settings::storage::get_cached_app_cache();
                let __key = kameno_protocol::storage::entity_key::<$crate::#ty>(Some(__idx));
                let __active = __idx == __cache._selection.#field_name as usize;
                let mut __entity = if __active { __cache.#cache_field } else {
                    crate::settings::storage::load_value::<$crate::#ty>(__key).await.unwrap_or_default().validate()
                };
                $crate::#apply_fn($id, $bytes, &mut __entity);
                crate::settings::storage::try_queue_flash_write(__key, &__entity)?;
                if __active {
                    __cache.#cache_field = __entity;
                    __mutation.replace(__cache);
                }
                return Ok(());
            }
        });
    }
    let bridge_set_instance_macro = quote! {
        #[allow(clippy::crate_in_macro_def)]
        #[macro_export]
        macro_rules! __kameno_set_instance {
            ($group:expr, $instance_idx:expr, $id:expr, $bytes:expr) => {{
                #(#set_instance_arms)*
                Err(crate::settings::storage::StorageError::StorageFailed)
            }};
        }
    };

    let bridge_macros = quote! {
        #bridge_core_fns_macro
        #bridge_active_fns_macro
        #bridge_load_core_macro
        #bridge_core_dispatch_macro
        #bridge_batch_apply_core_macro
        #bridge_set_instance_macro
    };

    Ok(quote! {
        #(#struct_tokens)*
        #selection_state_def
        #(#extra_impls)*
        #(#count_assertions)*
        #all_descriptors_static
        #(#protocol_impls)*
        #(#storage_impls)*
        #storage_size_consts
        #app_cache
        #(#id_constants)*
        #schema_hash_const
        #meta_constants
        #entity_group_names_static
        #core_entity_init_support
        #dispatch
        #bridge_macros
    })
}
