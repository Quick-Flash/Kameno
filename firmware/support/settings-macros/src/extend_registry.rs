/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::{Ident, Path, Result, Token, Visibility, parse::Parse, parse::ParseStream};

use crate::define_settings::{
    LeafSpec, StructDef, collect_count_assertions, collect_leaves, fnv1a_feed,
    generate_leaf_offset, generate_struct, leaf_constraints_bytes, leaf_flags_byte, leaf_name_str,
    to_screaming_snake, validate_struct_fields,
};

pub fn extend_registry_impl(input: TokenStream) -> TokenStream {
    let parsed = match syn::parse2::<ExtendInput>(input) {
        Ok(p) => p,
        Err(e) => return e.to_compile_error(),
    };
    generate(parsed).unwrap_or_else(|e| e.to_compile_error())
}

// ============================================================================
// IR
// ============================================================================

struct ExtendInput {
    base_path: Path,
    structs: Vec<StructDef>,
    registry: Vec<ExtendEntry>,
}

struct ExtendEntry {
    field_name: Ident,
    ty: Path,
    instances: usize,
    instances_ts: TokenStream,
}

// ============================================================================
// Parse
// ============================================================================

impl Parse for ExtendInput {
    fn parse(input: ParseStream) -> Result<Self> {
        let kw: Ident = input.parse()?;
        if kw != "base" {
            return Err(syn::Error::new(kw.span(), "expected `base`"));
        }
        input.parse::<Token![=]>()?;
        let base_path: Path = input.parse()?;
        input.parse::<Token![,]>()?;

        let mut structs = Vec::new();
        let mut registry = None;

        while !input.is_empty() {
            let fork = input.fork();
            let _ = fork.parse::<Visibility>();
            if fork.peek(Token![struct]) {
                structs.push(input.parse::<StructDef>()?);
            } else {
                let kw2: Ident = input.parse()?;
                if kw2 != "registry" {
                    return Err(syn::Error::new(kw2.span(), "expected `registry`"));
                }
                let content;
                syn::braced!(content in input);
                let mut entries = Vec::new();
                while !content.is_empty() {
                    let field_name: Ident = content.parse()?;
                    content.parse::<Token![:]>()?;
                    let ty: Path = content.parse()?;
                    let (instances, instances_ts) = if content.peek(syn::token::Bracket) {
                        let bracket;
                        syn::bracketed!(bracket in content);
                        if bracket.peek(syn::LitInt) {
                            let n: syn::LitInt = bracket.parse()?;
                            let v = n.base10_parse::<usize>()?;
                            (v, quote! { #n })
                        } else {
                            let const_path: syn::Path = bracket.parse()?;
                            if bracket.peek(Token![=]) {
                                bracket.parse::<Token![=]>()?;
                                let hint: syn::LitInt = bracket.parse()?;
                                let v = hint.base10_parse::<usize>()?;
                                (v, quote! { #const_path })
                            } else {
                                (0usize, quote! { #const_path })
                            }
                        }
                    } else {
                        (1usize, quote! { 1usize })
                    };
                    entries.push(ExtendEntry {
                        field_name,
                        ty,
                        instances,
                        instances_ts,
                    });
                    if content.peek(Token![,]) {
                        content.parse::<Token![,]>()?;
                    }
                }
                registry = Some(entries);
                break;
            }
        }

        let registry = registry.ok_or_else(|| input.error("expected `registry` block"))?;
        Ok(ExtendInput {
            base_path,
            structs,
            registry,
        })
    }
}

// ============================================================================
// Code generation
// ============================================================================

fn generate(input: ExtendInput) -> Result<TokenStream> {
    for s in &input.structs {
        validate_struct_fields(&s.fields)?;
    }

    for entry in &input.registry {
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        if !input.structs.iter().any(|s| s.name == ty_name) {
            return Err(syn::Error::new_spanned(
                &entry.ty,
                format!("no struct `{}` found in extend_registry!", ty_name),
            ));
        }
    }

    let base = &input.base_path;

    // Extract base crate ident for macro_rules! invocations (e.g. kameno_core)
    let base_crate = input.base_path.segments.first().unwrap().ident.clone();

    // Struct definitions
    let mut struct_tokens: Vec<TokenStream> = Vec::new();
    for s in &input.structs {
        struct_tokens.push(generate_struct(s)?);
    }

    // Single pass over registry entries — builds hw descriptors + impls together
    let mut hw_descriptor_tokens: Vec<TokenStream> = Vec::new();
    let mut protocol_impls: Vec<TokenStream> = Vec::new();
    let mut storage_impls: Vec<TokenStream> = Vec::new();
    let mut apply_fns: Vec<TokenStream> = Vec::new();
    let mut static_defaults: Vec<TokenStream> = Vec::new();
    let mut get_arms: Vec<TokenStream> = Vec::new();
    let mut default_arms: Vec<TokenStream> = Vec::new();
    let mut group_constants: Vec<TokenStream> = Vec::new();
    let mut id_constants: Vec<TokenStream> = Vec::new();
    let mut max_size_stmts: Vec<TokenStream> = Vec::new();
    let mut usage_terms: Vec<TokenStream> = Vec::new();

    let mut hw_schema_hash: u32 = 0x811c9dc5;
    let mut running_leaf: u16 = 0; // leaves seen so far within hw extension
    let mut storage_key_offset: u16 = 0;
    let mut ext_init_blocks: Vec<TokenStream> = Vec::new();
    let mut update_fns: Vec<TokenStream> = Vec::new();
    let mut dispatch_arms: Vec<TokenStream> = Vec::new();

    // Extension entity accessor fns and load blocks (for refresh_cache)
    let mut ext_accessor_fns: Vec<TokenStream> = Vec::new();
    let mut ext_load_blocks: Vec<TokenStream> = Vec::new();
    // Fields to snapshot for AppCache construction in __kameno_active_fns! / __kameno_load_core!
    // e.g. `hardware_settings: crate::settings::storage::get_cached_app_cache().hardware_settings,`
    let mut ext_fields_snapshot_ts: Vec<TokenStream> = Vec::new();
    // ext cache field names (for AppCache construction in refresh_cache)
    let mut ext_cache_field_names: Vec<proc_macro2::Ident> = Vec::new();
    // Extension entity batch arms for dispatch_set_multiple
    let mut ext_batch_arms: Vec<TokenStream> = Vec::new();
    // Arms for entity_instance_count (extended groups)
    let mut ext_instance_count_arms: Vec<TokenStream> = Vec::new();
    // Arms for load_instance_into_cache (extended groups, instanced only)
    let mut ext_load_instance_arms: Vec<TokenStream> = Vec::new();
    // Arms for dispatch_set_instance (extended multi-instance groups only)
    let mut ext_set_instance_arms: Vec<TokenStream> = Vec::new();

    for (group_offset_usize, entry) in input.registry.iter().enumerate() {
        let group_offset = group_offset_usize as u8;
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        let instances = entry.instances;
        let instances_ts = &entry.instances_ts;
        let ty_name = entry.ty.segments.last().unwrap().ident.to_string();
        let s = input.structs.iter().find(|s| s.name == ty_name).unwrap();
        let struct_ident = &s.name;

        // Entity group expression (references base const at Rust compile time)
        let entity_group_ts = quote! { #base::SETTINGS_ENTITY_GROUP_COUNT + #group_offset };
        let storage_key_ts = quote! { #base::SETTINGS_NEXT_STORAGE_KEY + #storage_key_offset };

        let leaf_count_before = running_leaf;

        // Generate hardware descriptor entries for this struct's leaves
        for field in &s.fields {
            for leaf in collect_leaves(field) {
                let leaf_idx = running_leaf;
                let id_ts = quote! { #base::SETTINGS_NEXT_ID + #leaf_idx };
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

                // Feed this leaf into the schema hash (entity_group uses relative group_offset)
                fnv1a_feed(&mut hw_schema_hash, (leaf_idx & 0xFF) as u8);
                fnv1a_feed(&mut hw_schema_hash, (leaf_idx >> 8) as u8);
                fnv1a_feed(&mut hw_schema_hash, group_offset);
                fnv1a_feed(&mut hw_schema_hash, flags);
                for &b in &cbs {
                    fnv1a_feed(&mut hw_schema_hash, b);
                }
                fnv1a_feed(&mut hw_schema_hash, name_str.len().min(255) as u8);
                for b in name_str.bytes() {
                    fnv1a_feed(&mut hw_schema_hash, b);
                }

                hw_descriptor_tokens.push(quote! {
                    kameno_protocol::SettingDescriptor {
                        id: #id_ts,
                        name: #name_str,
                        entity_group: #entity_group_ts,
                        flags: #flags,
                        field_offset: #offset_ts,
                        constraints: [#(#cbs),*],
                        enum_variants: #enum_variants_expr,
                    }
                });

                running_leaf += 1;
            }
        }

        let leaf_count = (running_leaf - leaf_count_before) as usize;

        // ProtocolSettings impl — slice into combined _DESCRIPTORS_STATIC
        let start_in_combined =
            quote! { #base::SETTINGS_DESCRIPTOR_COUNT + #leaf_count_before as usize };
        let end_in_combined =
            quote! { #base::SETTINGS_DESCRIPTOR_COUNT + #leaf_count_before as usize + #leaf_count };
        protocol_impls.push(quote! {
            impl kameno_protocol::ProtocolSettings for #ty {
                const DESCRIPTOR_COUNT: usize = #leaf_count;
                fn settings() -> &'static [kameno_protocol::SettingDescriptor] {
                    &_DESCRIPTORS_STATIC[#start_in_combined..#end_in_combined]
                }
                fn groups() -> &'static [kameno_protocol::GroupInfo] { &[] }
            }
        });

        // StorageEntity impl
        if instances == 1 {
            storage_impls.push(quote! {
                impl kameno_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key_ts;
                    fn decode_stored(bytes: &[u8]) -> Option<Self> {
                        Self::from_stored_bytes(bytes)
                    }
                }
            });
        } else {
            storage_impls.push(quote! {
                impl kameno_protocol::storage::StorageEntity for #ty {
                    const STORAGE_KEY: u16 = #storage_key_ts;
                    fn decode_stored(bytes: &[u8]) -> Option<Self> {
                        Self::from_stored_bytes(bytes)
                    }
                    const IS_INSTANCED: bool = true;
                    const INSTANCE_COUNT: usize = #instances_ts;
                }
            });
        }

        // Entity group constant
        let group_const_ident = format_ident!("{}_ENTITY_GROUP", to_screaming_snake(&ty_name));
        group_constants.push(quote! {
            pub const #group_const_ident: u8 = #base::SETTINGS_ENTITY_GROUP_COUNT + #group_offset;
        });

        // Setting ID constants for single-leaf fields
        let struct_prefix = to_screaming_snake(&ty_name);
        let mut id_cursor = leaf_count_before;
        for field in &s.fields {
            let leaves = collect_leaves(field);
            if leaves.len() == 1 {
                let field_upper = field.name.to_string().to_uppercase();
                let const_ident =
                    format_ident!("{}_{}_{}", struct_prefix, field_upper, "SETTING_ID");
                id_constants.push(quote! {
                    pub const #const_ident: u16 = #base::SETTINGS_NEXT_ID + #id_cursor;
                });
            }
            id_cursor += leaves.len() as u16;
        }

        // Dispatch support
        let default_static_name =
            format_ident!("HW_DEFAULT_{}", field_name.to_string().to_uppercase());
        static_defaults.push(quote! {
            static #default_static_name: #ty = #ty::const_default();
        });

        let cache_field = if instances == 1 {
            quote! { cache.#field_name }
        } else {
            let active_name = format_ident!("active_{}", field_name);
            quote! { cache.#active_name }
        };

        get_arms.push(quote! {
            g if g == #entity_group_ts => {
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let base_ptr = &#cache_field as *const #ty as *const u8;
                let bytes = unsafe { core::slice::from_raw_parts(base_ptr.add(offset), size) };
                kameno_protocol::EntityValue::from_bytes(dt, bytes)
            }
        });

        default_arms.push(quote! {
            g if g == #entity_group_ts => {
                let offset = desc.field_offset as usize;
                let dt = desc.data_type();
                let size = dt.size().unwrap_or_else(|| desc.bytes_len() as usize);
                let base_ptr = &#default_static_name as *const #ty as *const u8;
                let bytes = unsafe { core::slice::from_raw_parts(base_ptr.add(offset), size) };
                kameno_protocol::EntityValue::from_bytes(dt, bytes)
            }
        });

        let apply_fn_name = format_ident!("apply_{}_setting", field_name);
        apply_fns.push(quote! {
            pub fn #apply_fn_name(id: u16, bytes: &[u8], target: &mut #ty) -> bool {
                let desc = match find_setting_descriptor(id) {
                    Some(d) if d.entity_group == #entity_group_ts => d,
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

        // Storage size contributions
        max_size_stmts.push(quote! {
            { let s = <#ty as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE;
              if s > __max { __max = s; } }
        });
        usage_terms.push(quote! {
            + __aligned(<#ty as postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE) * #instances
        });

        // Init block: store default(s) to flash
        if instances == 1 {
            ext_init_blocks.push(quote! {
                crate::settings::storage::store_value(
                    kameno_protocol::storage::entity_key::<#ty>(None),
                    &#ty::const_default(),
                ).await.ok();
            });
        } else {
            ext_init_blocks.push(quote! {
                for __i in 0usize..<#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT {
                    crate::settings::storage::store_value(
                        kameno_protocol::storage::entity_key::<#ty>(Some(__i)),
                        &#ty::const_default(),
                    ).await.ok();
                }
            });
        }

        let update_fn_name = format_ident!("update_and_queue_{}", field_name);
        let apply_fn_name = format_ident!("apply_{}_setting", field_name);
        let dispatch_helper_fn = format_ident!("__kameno_apply_single_ext_{}", field_name);

        // Extension entity cache field and accessor
        let ext_cache_field: proc_macro2::Ident = if instances == 1 {
            field_name.clone()
        } else {
            format_ident!("active_{}", field_name)
        };

        let ext_accessor_name = format_ident!("get_cached_{}", ext_cache_field);
        ext_accessor_fns.push(quote! {
            pub fn #ext_accessor_name() -> #ty {
                crate::settings::storage::read_cached(|cache| cache.#ext_cache_field)
            }
        });

        // Load block for refresh_cache
        if instances == 1 {
            ext_load_blocks.push(quote! {
                let #field_name = {
                    let __key = kameno_protocol::storage::entity_key::<#ty>(None);
                    match crate::settings::storage::load_value::<#ty>(__key).await {
                        Some(v) => v.validate(),
                        None => {
                            // Schema changed or first boot: write defaults so the next
                            // boot finds valid data rather than falling back forever.
                            let __default = #ty::const_default();
                            crate::settings::storage::store_value(__key, &__default).await.ok();
                            __default
                        }
                    }
                };
            });
            ext_cache_field_names.push(field_name.clone());
        } else {
            // Instanced extension entries: load using instance count (simplified: just load slot 0)
            // For a full implementation, would need indexed_by; current usage has no instanced ext
            ext_load_blocks.push(quote! {
                let #ext_cache_field = crate::settings::storage::load_value::<#ty>(
                    kameno_protocol::storage::entity_key::<#ty>(Some(0))
                ).await.unwrap_or_default().validate();
            });
            ext_cache_field_names.push(ext_cache_field.clone());
        }

        // Snapshot token for __kameno_active_fns! / __kameno_load_core! macro parameters
        ext_fields_snapshot_ts.push(quote! {
            #ext_cache_field: crate::settings::storage::get_cached_app_cache().#ext_cache_field,
        });

        // update_and_queue wrapper (non-instanced only)
        if instances == 1 {
            update_fns.push(quote! {
                pub async fn #update_fn_name<F>(updater: F) -> crate::settings::storage::StorageResult<()>
                where
                    F: FnOnce(&mut #ty),
                {
                    crate::settings::storage::update_and_queue_entity(
                        |_| kameno_protocol::storage::entity_key::<#ty>(None),
                        |cache| cache.#field_name,
                        |cache, val| { cache.#field_name = val; },
                        updater,
                    )
                    .await
                }
            });
        }

        // Dispatch arm for dispatch_apply_setting
        dispatch_arms.push(quote! {
            g if g == #entity_group_ts => {
                // Prevents `dispatch_apply_setting`'s `match` from inlining
                // every registry entry's update-and-queue call into one
                // shared frame.
                #[inline(never)]
                async fn #dispatch_helper_fn(
                    id: u16,
                    bytes: &[u8],
                ) -> crate::settings::storage::StorageResult<()> {
                    #update_fn_name(|target| {
                        #apply_fn_name(id, bytes, target);
                    })
                    .await
                }
                #dispatch_helper_fn(id, bytes).await
            }
        });

        // Batch arm for dispatch_set_multiple
        ext_batch_arms.push(quote! {
            {
                let __has = (0..count).any(|__i| {
                    active[__i] && find_setting_descriptor(items[__i].0)
                        .is_some_and(|__d| __d.entity_group == #entity_group_ts)
                });
                if __has {
                    let __ok = #update_fn_name(|__entity| {
                        for __i in 0..count {
                            if !active[__i] { continue; }
                            let (__id, __len, __value) = items[__i];
                            if find_setting_descriptor(__id)
                                .is_some_and(|__d| __d.entity_group == #entity_group_ts)
                            {
                                #apply_fn_name(__id, &__value[..__len as usize], __entity);
                            }
                        }
                    }).await.is_ok();
                    for __i in 0..count {
                        if !active[__i] { continue; }
                        let (__id, _, _) = items[__i];
                        if find_setting_descriptor(__id)
                            .is_some_and(|__d| __d.entity_group == #entity_group_ts)
                        {
                            active[__i] = false;
                            if __ok { success_count += 1; } else { failed_mask |= 1u16 << __i; failed_count += 1; }
                        }
                    }
                }
            }
        });

        let key_advance: u16 = if instances > 0 {
            instances as u16
        } else {
            256u16
        };
        storage_key_offset += key_advance;

        // entity_instance_count arm for this extended group (generated into regular fn, no $crate)
        ext_instance_count_arms.push(quote! {
            #group_offset => <#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT
        });

        // load_instance_into_cache / dispatch_set_instance arms — only for multi-instance extended groups
        if instances != 1 {
            let active_field = format_ident!("active_{}", field_name);
            let apply_fn = format_ident!("apply_{}_setting", field_name);
            let update_fn = format_ident!("update_and_queue_{}", field_name);

            ext_load_instance_arms.push(quote! {
                #group_offset => {
                    if __idx < <#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT {
                        let __key = kameno_protocol::storage::entity_key::<#ty>(Some(__idx));
                        if let Some(__val) = crate::settings::storage::load_value::<#ty>(__key).await {
                            cache.#active_field = __val;
                        }
                    }
                }
            });

            ext_set_instance_arms.push(quote! {
                if __local == #group_offset {
                    let __idx = instance_idx as usize;
                    if __idx >= <#ty as kameno_protocol::storage::StorageEntity>::INSTANCE_COUNT {
                        return Err(crate::settings::storage::StorageError::InvalidProfileIndex);
                    }
                    let __key = kameno_protocol::storage::entity_key::<#ty>(Some(__idx));
                    let mut __entity = crate::settings::storage::load_value::<#ty>(__key)
                        .await
                        .unwrap_or_default()
                        .validate();
                    #apply_fn(id, &__entity);
                    crate::settings::storage::try_queue_flash_write(__key, &__entity)?;
                    // Note: extended entities don't use _SelectionState for active tracking.
                    // If the entity is always single-active, update the cache directly.
                    let _ = #update_fn(|__p| *__p = __entity).await;
                    return Ok(());
                }
            });
        }
    }

    let hw_total_leaves = running_leaf as usize;
    let hw_count_lit = Literal::usize_unsuffixed(hw_total_leaves);

    // Extension entity group names — one entry per hw registry entry.
    // Base group names come from #base::ENTITY_GROUP_NAMES; no runtime copying needed.
    let hw_group_count = input.registry.len();
    let hw_group_count_lit = Literal::usize_unsuffixed(hw_group_count);
    let mut hw_group_name_entries: Vec<TokenStream> = Vec::new();
    for (group_offset_usize, entry) in input.registry.iter().enumerate() {
        let name_str = entry.field_name.to_string();
        let offset_u8 = group_offset_usize as u8;
        hw_group_name_entries.push(quote! {
            (#name_str, #base::SETTINGS_ENTITY_GROUP_COUNT + #offset_u8)
        });
    }
    let all_entity_group_names = quote! {
        static _EXT_ENTITY_GROUP_NAMES: [(&'static str, u8); #hw_group_count_lit] = [
            #(#hw_group_name_entries),*
        ];
        pub fn all_entity_group_names()
            -> core::iter::Chain<
                core::iter::Copied<core::slice::Iter<'static, (&'static str, u8)>>,
                core::iter::Copied<core::slice::Iter<'static, (&'static str, u8)>>,
            >
        {
            #base::ENTITY_GROUP_NAMES.iter().copied()
                .chain(_EXT_ENTITY_GROUP_NAMES.iter().copied())
        }
    };

    // Combined descriptor const + static
    let combined_descriptors = quote! {
        static HARDWARE_SETTING_DESCRIPTORS: [kameno_protocol::SettingDescriptor; #hw_count_lit] = [
            #(#hw_descriptor_tokens),*
        ];

        pub const ALL_SETTING_DESCRIPTORS: [kameno_protocol::SettingDescriptor;
            #base::SETTINGS_DESCRIPTOR_COUNT + #hw_count_lit] = {
            const ZERO: kameno_protocol::SettingDescriptor = kameno_protocol::SettingDescriptor {
                id: 0,
                name: "",
                entity_group: 0,
                flags: 0,
                field_offset: 0,
                constraints: [0u8; 16],
                enum_variants: None,
            };
            let mut arr = [ZERO; #base::SETTINGS_DESCRIPTOR_COUNT + #hw_count_lit];
            let mut i = 0usize;
            while i < #base::SETTINGS_DESCRIPTOR_COUNT {
                arr[i] = #base::ALL_SETTING_DESCRIPTORS[i];
                i += 1;
            }
            while i < #base::SETTINGS_DESCRIPTOR_COUNT + #hw_count_lit {
                arr[i] = HARDWARE_SETTING_DESCRIPTORS[i - #base::SETTINGS_DESCRIPTOR_COUNT];
                i += 1;
            }
            arr
        };
        static _DESCRIPTORS_STATIC: [kameno_protocol::SettingDescriptor;
            #base::SETTINGS_DESCRIPTOR_COUNT + #hw_count_lit] = ALL_SETTING_DESCRIPTORS;
    };

    // Extended AppCache with Deref to core
    let mut cache_fields: Vec<TokenStream> = Vec::new();
    let mut cache_defaults: Vec<TokenStream> = Vec::new();
    for entry in &input.registry {
        let ty = &entry.ty;
        let field_name = &entry.field_name;
        if entry.instances == 1 {
            cache_fields.push(quote! { pub #field_name: #ty });
            cache_defaults.push(quote! { #field_name: #ty::const_default() });
        } else {
            let active_name = format_ident!("active_{}", field_name);
            cache_fields.push(quote! { pub #active_name: #ty });
            cache_defaults.push(quote! { #active_name: #ty::const_default() });
        }
    }
    // _selection is in the base AppCache (accessed via Deref); no extra field needed here.

    let app_cache = quote! {
        #[derive(Copy, Clone)]
        pub struct AppCache {
            pub core: #base::AppCache,
            #(#cache_fields),*
        }
        impl AppCache {
            pub const fn const_default() -> Self {
                Self {
                    core: #base::AppCache::const_default(),
                    #(#cache_defaults),*
                }
            }
        }
        impl Default for AppCache {
            fn default() -> Self { Self::const_default() }
        }
        impl core::ops::Deref for AppCache {
            type Target = #base::AppCache;
            fn deref(&self) -> &Self::Target { &self.core }
        }
        impl core::ops::DerefMut for AppCache {
            fn deref_mut(&mut self) -> &mut Self::Target { &mut self.core }
        }
    };

    // Schema hash: XOR core hash with hw partial hash
    let schema_hash = quote! {
        pub const SCHEMA_HASH: u32 = #base::SCHEMA_HASH ^ #hw_schema_hash;
    };

    // Storage size constants extending core values
    let storage_size_consts = quote! {
        pub const MAX_ENTITY_SIZE: usize = {
            let mut __max = #base::MAX_ENTITY_SIZE;
            #(#max_size_stmts)*
            __max
        };
        pub const ESTIMATED_STORAGE_USAGE: usize = {
            const __OVERHEAD: usize = 8;
            const __ALIGN: usize = 4;
            const fn __aligned(n: usize) -> usize {
                (n + __OVERHEAD).div_ceil(__ALIGN) * __ALIGN
            }
            #base::ESTIMATED_STORAGE_USAGE #(#usage_terms)*
        };
    };

    // Count assertions for [T; CONST = literal] array fields
    let count_assertions: Vec<TokenStream> = input
        .structs
        .iter()
        .flat_map(|s| collect_count_assertions(&s.fields))
        .collect();

    // Init function — writes defaults for all entities (core + extension) to flash.
    // Called by init_storage on first boot or firmware version change.
    let init_fn = quote! {
        pub async fn init_entity_defaults() {
            let mut __buf = [0u8; MAX_ENTITY_SIZE];
            for (__eidx, &(base_key, instance_count)) in #base::CORE_ENTITY_INIT_INFO.iter().enumerate() {
                for __i in 0usize..instance_count {
                    let __len = #base::serialize_core_entity_default(__eidx, &mut __buf);
                    crate::settings::storage::store_value_bytes(base_key + __i as u16, &__buf[..__len]).await.ok();
                }
            }
            #(#ext_init_blocks)*
        }
    };

    // Generated update_and_queue wrappers for extension entities
    let update_fns_block = quote! { #(#update_fns)* };

    // ext_fields_snapshot for passing to bridge macros
    let ext_fields_snapshot = quote! { #(#ext_fields_snapshot_ts)* };

    // dispatch_apply_setting: delegates core entities via __kameno_core_dispatch! bridge macro,
    // dispatches extension entities to their generated update_and_queue wrappers.
    let dispatch_apply = quote! {
        pub async fn dispatch_apply_setting(
            id: u16,
            bytes: &[u8],
        ) -> crate::settings::storage::StorageResult<()> {
            if id < #base::SETTINGS_NEXT_ID {
                return #base_crate::__kameno_core_dispatch!(id, bytes);
            }
            let desc = find_setting_descriptor(id)
                .ok_or(crate::settings::storage::StorageError::StorageFailed)?;
            match desc.entity_group {
                #(#dispatch_arms,)*
                _ => Err(crate::settings::storage::StorageError::StorageFailed),
            }
        }
    };

    // Core entity functions (accessors, queue wrappers, check_storage_version) via bridge macro
    let core_fns = quote! {
        #base_crate::__kameno_core_fns!();
    };

    // Active profile switching and reset via bridge macro (pass ext field snapshots)
    let active_fns = quote! {
        #base_crate::__kameno_active_fns!({ #ext_fields_snapshot });
    };

    // dispatch_set_multiple: entity-aware batched SetMultiple — one flash write per entity group.
    // Core entity passes are generated by __kameno_batch_apply_core!; ext passes are appended here.
    let dispatch_set_multiple_fn = quote! {
        pub async fn dispatch_set_multiple(
            items: [(u16, u8, [u8; 8]); 16],
            count: usize,
        ) -> (u8, u8, u16) {
            let mut active = [false; 16usize];
            let mut failed_mask: u16 = 0u16;
            let mut failed_count: u8 = 0u8;
            let mut success_count: u8 = 0u8;

            for __i in 0..count {
                let (__id, __len, __value) = items[__i];
                let __bytes = &__value[..__len as usize];
                if find_setting_descriptor(__id)
                    .is_some_and(|__d| __d.validate_bytes(__bytes).is_ok())
                {
                    active[__i] = true;
                } else {
                    failed_mask |= 1u16 << __i;
                    failed_count += 1;
                }
            }

            #base_crate::__kameno_batch_apply_core!(items, count, active, success_count, failed_mask, failed_count);
            #(#ext_batch_arms)*

            (success_count, failed_count, failed_mask)
        }
    };

    // refresh_cache: load all entities and build the full AppCache
    let refresh_cache_fn = quote! {
        pub async fn refresh_cache() {
            let __mutation = crate::settings::storage::StorageMutation::new().await;
            let __core = #base_crate::__kameno_load_core!();
            #(#ext_load_blocks)*
            let __new_cache = AppCache {
                core: __core,
                #(#ext_cache_field_names),*
            };
            __mutation.replace(__new_cache);
        }
    };

    // Dispatch functions (extend core's + add hw arms)
    let dispatch = quote! {
        #(#static_defaults)*

        pub fn find_setting_descriptor(id: u16) -> Option<&'static kameno_protocol::SettingDescriptor> {
            let idx = id.wrapping_sub(1) as usize;
            _DESCRIPTORS_STATIC.get(idx).filter(|d| d.id == id)
        }

        pub fn all_setting_descriptors() -> &'static [kameno_protocol::SettingDescriptor] {
            &_DESCRIPTORS_STATIC
        }

        pub fn dispatch_get<'a>(
            id: u16,
            cache: &'a AppCache,
        ) -> Option<kameno_protocol::EntityValue<'a>> {
            if id < #base::SETTINGS_NEXT_ID {
                return #base::dispatch_get(id, &cache.core);
            }
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#get_arms,)*
                _ => None,
            }
        }

        pub fn dispatch_get_default(id: u16) -> Option<kameno_protocol::EntityValue<'static>> {
            if id < #base::SETTINGS_NEXT_ID {
                return #base::dispatch_get_default(id);
            }
            let desc = find_setting_descriptor(id)?;
            match desc.entity_group {
                #(#default_arms,)*
                _ => None,
            }
        }

        pub fn validate_setting(id: u16, bytes: &[u8]) -> Result<(), &'static str> {
            let desc = find_setting_descriptor(id).ok_or("unknown setting id")?;
            desc.validate_bytes(bytes)
        }

        /// Returns the number of instances for a given entity group index (base + extended).
        pub fn entity_instance_count(group: u8) -> usize {
            if group < #base::SETTINGS_ENTITY_GROUP_COUNT {
                return #base::entity_instance_count(group);
            }
            let local = group - #base::SETTINGS_ENTITY_GROUP_COUNT;
            match local {
                #(#ext_instance_count_arms,)*
                _ => 0,
            }
        }

        /// Mutates `cache` so that the given (entity_group, instance_idx) is the active instance.
        /// For non-instanced groups this is a no-op.
        pub async fn load_instance_into_cache(group: u8, idx: usize, cache: &mut AppCache) {
            if group < #base::SETTINGS_ENTITY_GROUP_COUNT {
                #base_crate::__kameno_load_instance!(group, idx, &mut cache.core);
                return;
            }
            let __local = group - #base::SETTINGS_ENTITY_GROUP_COUNT;
            let __idx = idx;
            match __local {
                #(#ext_load_instance_arms,)*
                _ => {}
            }
        }

        #(#apply_fns)*

        /// Write `bytes` to field `id` in instance `instance_idx` of `entity_group`.
        /// Caller (protocol engine) is responsible for descriptor validation.
        /// Returns `InvalidProfileIndex` if `instance_idx` is out of range,
        /// or `StorageFailed` if the entity_group is not multi-instance.
        pub async fn dispatch_set_instance(
            entity_group: u8,
            instance_idx: u8,
            id: u16,
            bytes: &[u8],
        ) -> crate::settings::storage::StorageResult<()> {
            // Core multi-instance entities (e.g. Profile)
            if entity_group < #base::SETTINGS_ENTITY_GROUP_COUNT {
                return #base_crate::__kameno_set_instance!(entity_group, instance_idx, id, bytes);
            }
            // Extended multi-instance entities
            let __local = entity_group - #base::SETTINGS_ENTITY_GROUP_COUNT;
            #(#ext_set_instance_arms)*
            Err(crate::settings::storage::StorageError::StorageFailed)
        }
    };

    Ok(quote! {
        #(#struct_tokens)*
        #(#count_assertions)*
        #combined_descriptors
        #(#protocol_impls)*
        #(#storage_impls)*
        #(#group_constants)*
        #(#id_constants)*
        #schema_hash
        #storage_size_consts
        #app_cache
        #dispatch
        #all_entity_group_names
        #init_fn
        #update_fns_block
        #(#ext_accessor_fns)*
        #dispatch_apply
        #dispatch_set_multiple_fn
        #core_fns
        #active_fns
        #refresh_cache_fn
    })
}
