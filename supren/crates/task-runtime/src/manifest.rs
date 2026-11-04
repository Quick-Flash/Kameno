/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Compile-time task topology with one-time activation through Embassy.
//!
//! IDs identify permanent application slots, independently of Embassy's pointer
//! IDs in the queue backend. Compact workers use the same slots for scheduler
//! and trace identities. Existing boot-pin releases still control migration;
//! the generated movable constructors require complete Send futures.

use core::sync::atomic::{AtomicBool, Ordering};

#[doc(hidden)]
pub use embassy_executor::task;
#[cfg(feature = "static-tasks")]
#[doc(hidden)]
pub use embassy_executor::{_export as embassy_export, raw};
pub use embassy_executor::{SendSpawner, Spawner};

pub const NORMAL: u8 = 1;
pub const MASS_STORAGE: u8 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Policy {
    Movable,
    Affine,
    Startup,
    Interrupt,
}

#[derive(Clone, Copy, Debug)]
pub struct TaskDescriptor {
    pub id: u8,
    pub name: &'static str,
    pub initial_core: u8,
    pub policy: Policy,
    pub profiles: u8,
    pub telemetry: bool,
}

/// Read-only mapping from application task IDs to telemetry handles.
pub struct StaticTraceTable {
    pub handles: [Option<&'static crate::task_handle::TaskHandle>; 16],
}

impl StaticTraceTable {
    #[supren_no_panic::no_panic]
    pub const fn new(handles: &[Option<&'static crate::task_handle::TaskHandle>]) -> Self {
        assert!(handles.len() <= 16);
        let mut result = Self {
            handles: [None; 16],
        };
        let mut index = 0;
        while index < handles.len() {
            result.handles[index] = handles[index];
            index += 1;
        }
        result
    }
}

#[cfg(feature = "static-tasks")]
#[supren_no_panic::no_panic]
pub fn static_trace_table() -> &'static StaticTraceTable {
    unsafe extern "Rust" {
        static __supren_static_task_handles: StaticTraceTable;
    }
    // SAFETY: one application manifest exports a table with this exact type.
    unsafe { &__supren_static_task_handles }
}

#[cfg(feature = "static-tasks")]
#[supren_no_panic::no_panic]
pub fn static_handle_for_id(id: u32) -> Option<&'static crate::task_handle::TaskHandle> {
    let slot = embassy_executor::raw::static_slot_from_id(id)?;
    static_trace_table().handles.get(slot).copied().flatten()
}

/// A permanent slot can publish its handle only once, even after completion.
pub struct Activation(AtomicBool);

impl Activation {
    #[supren_no_panic::no_panic]
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    #[supren_no_panic::no_panic]
    pub fn claim(&self) -> bool {
        self.0
            .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    }
}

impl Default for Activation {
    #[supren_no_panic::no_panic]
    fn default() -> Self {
        Self::new()
    }
}

/// Declare all application slots and generate typed one-time spawn functions.
///
/// `tracked` tasks take a TaskHandle as their first argument and supply normal
/// telemetry rows. `services` use `with_handle` or `plain` and have no telemetry
/// row. `external` describes identities initialized outside these wrappers.
/// Each entry declares a stable enum variant and its generated module name.
/// Worker entries name future constructors; interrupt entries retain Embassy
/// task factories. This macro owns either the worker's Embassy wrapper or its
/// compact static storage, and requires complete movable futures to be Send.
///
/// A movable slot rejects a non-Send future at compile time:
///
/// ```compile_fail
/// async fn local_task(_handle: &'static task_runtime::task_handle::TaskHandle) {
///     let local = std::rc::Rc::new(1);
///     core::future::pending::<()>().await;
///     drop(local);
/// }
/// task_runtime::define_task_manifest! {
///     mod app {
///         cores: 2;
///         tracked {
///             Local => local {
///                 name: "LOCAL", core: 0, policy: Movable, profiles: 1,
///                 task: crate::local_task, args: ()
///             }
///         }
///         services {} external {}
///     }
/// }
/// fn main() {}
/// ```
///
/// The same future is valid in an affine slot:
///
/// ```no_run
/// async fn local_task(_handle: &'static task_runtime::task_handle::TaskHandle) {
///     let local = std::rc::Rc::new(1);
///     core::future::pending::<()>().await;
///     drop(local);
/// }
/// task_runtime::define_task_manifest! {
///     mod app {
///         cores: 2;
///         tracked {
///             Local => local {
///                 name: "LOCAL", core: 0, policy: Affine, profiles: 1,
///                 task: crate::local_task, args: ()
///             }
///         }
///         services {} external {}
///     }
/// }
/// fn main() {}
/// ```
///
/// An initial core outside the declared topology is rejected:
///
/// ```compile_fail
/// task_runtime::define_task_manifest! {
///     mod app {
///         cores: 2;
///         tracked {} services {}
///         external {
///             Boot { name: "BOOT", core: 2, policy: Affine, profiles: 1 }
///         }
///     }
/// }
/// fn main() {}
/// ```
#[macro_export]
macro_rules! define_task_manifest {
    (
        $visibility:vis mod $module:ident {
            cores: $cores:expr;
            tracked { $(
                $id:ident => $slot:ident {
                    name: $name:literal, core: $core:expr, policy: $policy:ident,
                    profiles: $profiles:expr,
                    task: $task:path,
                    args: ( $( $arg:ident : $arg_ty:ty ),* $(,)? )
                }
            )* }
            services { $(
                $service_id:ident => $service_slot:ident {
                    name: $service_name:literal, core: $service_core:expr,
                    policy: $service_policy:ident, profiles: $service_profiles:expr,
                    task: $service_task:path, arguments: $arguments:ident,
                    args: ( $( $service_arg:ident : $service_arg_ty:ty ),* $(,)? )
                }
            )* }
            external { $(
                $external_id:ident {
                    name: $external_name:literal, core: $external_core:expr,
                    policy: $external_policy:ident, profiles: $external_profiles:expr
                }
            )* }
        }
    ) => {
        $visibility mod $module {
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            #[repr(u8)]
            pub enum TaskId { $( $id, )* $( $service_id, )* $( $external_id, )* }

            pub const CORE_COUNT: usize = $cores;
            pub const TASK_COUNT: usize = $crate::__count_tasks!( $( { $id } )* $( { $service_id } )* $( { $external_id } )* );
            pub const TELEMETRY_COUNT: usize = $crate::__count_tasks!( $( { $id } )* );
            pub const DESCRIPTORS: [$crate::manifest::TaskDescriptor; TASK_COUNT] = [
                $( $crate::__task_descriptor!($slot::ID, $name, $core, $policy, $profiles, true), )*
                $( $crate::__task_descriptor!($service_slot::ID, $service_name, $service_core, $service_policy, $service_profiles, false), )*
                $( $crate::__task_descriptor!(TaskId::$external_id, $external_name, $external_core, $external_policy, $external_profiles, false), )*
            ];
            pub const WORKER_COUNT: usize = {
                let mut workers = 0;
                let mut tracked = 0;
                let mut index = 0;
                while index < TASK_COUNT {
                    let descriptor = &DESCRIPTORS[index];
                    assert!(descriptor.id as usize == index && !descriptor.name.is_empty());
                    assert!((descriptor.initial_core as usize) < CORE_COUNT);
                    assert!(descriptor.profiles != 0 && descriptor.profiles & !3 == 0);
                    if !matches!(descriptor.policy, $crate::manifest::Policy::Interrupt) {
                        workers += 1;
                    }
                    tracked += descriptor.telemetry as usize;
                    index += 1;
                }
                assert!(tracked == TELEMETRY_COUNT);
                workers
            };
            pub const IRQ_COUNT: usize = TASK_COUNT - WORKER_COUNT;
            const _: () = assert!(TASK_COUNT <= 32 && CORE_COUNT > 0 && CORE_COUNT <= $crate::trace::MAX_CORES && WORKER_COUNT <= TASK_COUNT);

            // One ordered array replaces independently linked spawn-site rows.
            #[used]
            #[unsafe(link_section = ".task_handles")]
            pub static TELEMETRY_HANDLES: [&'static $crate::task_handle::TaskHandle; TELEMETRY_COUNT] = [
                $( &$slot::HANDLE, )*
            ];

            $(
                pub mod $slot {
                    pub const ID: super::TaskId = super::TaskId::$id;
                    pub static HANDLE: $crate::task_handle::TaskHandle = $crate::task_handle::TaskHandle::new($name);
                    $crate::__manifest_spawn!($task, $policy, with_handle, $name, ( $( $arg : $arg_ty ),* ));
                }
            )*
            $(
                pub mod $service_slot {
                    pub const ID: super::TaskId = super::TaskId::$service_id;
                    $crate::__manifest_handle!($arguments, $service_name);
                    $crate::__manifest_spawn!($service_task, $service_policy, $arguments, $service_name, ( $( $service_arg : $service_arg_ty ),* ));
                }
            )*
            $crate::__manifest_tables!(
                tracked: [ $( ($slot, $policy) )* ],
                services: [ $( ($service_slot, $service_policy, $arguments) )* ],
                external: [ $( $external_id )* ]
            );
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __task_descriptor {
    ($id:expr, $name:expr, $core:expr, $policy:ident, $profiles:expr, $telemetry:expr) => {
        $crate::manifest::TaskDescriptor {
            id: $id as u8,
            name: $name,
            initial_core: $core,
            policy: $crate::manifest::Policy::$policy,
            profiles: $profiles,
            telemetry: $telemetry,
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_handle {
    (with_handle, $name:expr) => {
        pub static HANDLE: $crate::task_handle::TaskHandle =
            $crate::task_handle::TaskHandle::new($name);
    };
    (plain, $name:expr) => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_token {
    (with_handle, $task:path, $( $arg:ident ),*) => { $task(&HANDLE, $( $arg ),*) };
    (plain, $task:path, $( $arg:ident ),*) => { $task($( $arg ),*) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_bind {
    (with_handle, $token:ident) => {{
        HANDLE.set_task_id($token.id());
        $crate::trace::register_task_handle($token.id(), &HANDLE);
    }};
    (plain, $token:ident) => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_publish {
    (Movable, $spawner:ident, $token:ident) => {
        $spawner.make_send().spawn($token)
    };
    (Affine, $spawner:ident, $token:ident) => {
        $spawner.spawn($token)
    };
    (Interrupt, $spawner:ident, $token:ident) => {
        $spawner.spawn($token)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_spawn {
    ($task:path, Startup, $arguments:ident, $name:expr, ($($args:tt)*)) => {
        $crate::__manifest_startup!($task, $arguments, $name, ($($args)*));
    };
    ($task:path, Interrupt, $arguments:ident, $name:expr, ($($args:tt)*)) => {
        $crate::__manifest_legacy_spawn!($task, Interrupt, $arguments, $name, ($($args)*));
    };
    ($task:path, $policy:ident, $arguments:ident, $name:expr, ($($args:tt)*)) => {
        $crate::__manifest_worker!($task, $policy, $arguments, $name, ($($args)*));
    };
}

#[cfg(not(feature = "stack-startup"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_startup {
    ($task:path, $arguments:ident, $name:expr, ($($args:tt)*)) => {
        $crate::__manifest_worker!($task, Affine, $arguments, $name, ($($args)*));
    };
}

#[cfg(feature = "stack-startup")]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_startup {
    ($task:path, $arguments:ident, $name:expr, ($( $arg:ident : $arg_ty:ty ),* $(,)?)) => {
        $crate::__manifest_future!([] future, $task, Affine, $arguments, ($( $arg : $arg_ty ),*));
        static STORAGE: $crate::manifest::raw::StaticStartupStorage = $crate::manifest::raw::StaticStartupStorage::new();
        // Read on every claim and wake: keep it in SRAM, not XIP flash.
        #[cfg_attr(target_os = "none", unsafe(link_section = ".data.static_tasks"))]
        pub static TASK: $crate::manifest::raw::StaticTaskDescriptor = unsafe {
            // SAFETY: this permanent slot is activated only by run below.
            $crate::__manifest_trace_descriptor!(STORAGE.descriptor(future, ID as u8, super::DESCRIPTORS[ID as usize].initial_core), $arguments)
        };
        $crate::__manifest_recipient!();
        /// # Safety
        /// Call in this worker's startup closure, before its outer run loop.
        /// `wait` must preserve wake notifications until the next poll.
        pub unsafe fn run(executor: &'static $crate::manifest::raw::Executor, wait: impl FnMut(), $( $arg: $arg_ty ),*) -> bool {
            let initialized = unsafe {
                // SAFETY: exact factory/layout above, called before this worker's
                // outer run loop. Startup is affine and its identity is permanent.
                $crate::manifest::raw::run_static_startup(&TASK, executor, future,
                    move || $crate::__manifest_construct!($arguments, future, $( $arg ),*), wait)
            };
            if !initialized { $crate::macros::report_spawn_failure($name); }
            initialized
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_future {
    ([$($attributes:tt)*] $function:ident, $task:path, $policy:ident, with_handle, ($($args:tt)*)) => {
        $crate::__manifest_future!([$($attributes)*] $function, $task, $policy, plain,
            (handle: &'static $crate::task_handle::TaskHandle, $($args)*));
    };
    ([$($attributes:tt)*] $function:ident, $task:path, Movable, plain, ($( $arg:ident : $arg_ty:ty ),* $(,)?)) => {
        $($attributes)*
        #[allow(clippy::manual_async_fn)]
        pub fn $function($( $arg : $arg_ty ),*) -> impl core::future::Future<Output = ()> + Send {
            $task($( $arg ),*)
        }
    };
    ([$($attributes:tt)*] $function:ident, $task:path, Affine, plain, ($( $arg:ident : $arg_ty:ty ),* $(,)?)) => {
        $($attributes)*
        #[allow(clippy::manual_async_fn)]
        pub fn $function($( $arg : $arg_ty ),*) -> impl core::future::Future<Output = ()> {
            $task($( $arg ),*)
        }
    };
}

#[cfg(not(feature = "static-tasks"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_worker {
    ($task:path, $policy:ident, $arguments:ident, $name:expr, ($($args:tt)*)) => {
        $crate::__manifest_future!([#[$crate::manifest::task]] embassy_task, $task, $policy, $arguments, ($($args)*));
        $crate::__manifest_legacy_spawn!(self::embassy_task, $policy, $arguments, $name, ($($args)*));
    };
}

#[cfg(feature = "static-tasks")]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_worker {
    ($task:path, $policy:ident, $arguments:ident, $name:expr, ($( $arg:ident : $arg_ty:ty ),* $(,)?)) => {
        $crate::__manifest_future!([] future, $task, $policy, $arguments, ($( $arg : $arg_ty ),*));
        static STORAGE: $crate::manifest::embassy_export::TaskPoolHolder<
            {$crate::manifest::raw::static_task_size(future)},
            {$crate::manifest::raw::static_task_align(future)}
        > = unsafe {
            // SAFETY: size/alignment and initial image all use the same future
            // constructor. This is Embassy's opaque pool-holder representation.
            core::mem::transmute($crate::manifest::raw::static_task_new(future))
        };
        // Read on every claim and wake: keep it in SRAM, not XIP flash.
        #[cfg_attr(target_os = "none", unsafe(link_section = ".data.static_tasks"))]
        pub static TASK: $crate::manifest::raw::StaticTaskDescriptor = unsafe {
            // SAFETY: permanent typed storage and poll entry share `future`.
            $crate::__manifest_trace_descriptor!($crate::manifest::raw::StaticTaskDescriptor::new(
                STORAGE.get(), $crate::manifest::raw::static_task_poll_fn(future), ID as u8,
                super::DESCRIPTORS[ID as usize].initial_core,
                $crate::__manifest_movable!($policy),
            ), $arguments)
        };
        $crate::__manifest_recipient!();
        pub fn spawn(spawner: $crate::manifest::Spawner, $( $arg: $arg_ty ),*) -> bool {
            let initialized = unsafe {
                // SAFETY: matching factory/layout above; the Movable factory
                // requires its complete future to be Send.
                $crate::manifest::raw::spawn_static(&TASK, spawner, future,
                    move || $crate::__manifest_construct!($arguments, future, $( $arg ),*))
            };
            if !initialized { $crate::macros::report_spawn_failure($name); }
            initialized
        }
    };
}

#[cfg(feature = "static-trace-context")]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_trace_descriptor {
    ($descriptor:expr, with_handle) => {
        $descriptor.with_trace_context(core::ptr::from_ref(&HANDLE).cast())
    };
    ($descriptor:expr, plain) => {
        $descriptor.with_trace_context(core::ptr::null())
    };
}

#[cfg(not(feature = "static-trace-context"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_trace_descriptor {
    ($descriptor:expr, $arguments:ident) => {
        $descriptor
    };
}

#[cfg(feature = "fixed-signals")]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_recipient {
    () => {
        pub struct Recipient;
        impl $crate::fixed_signal::Recipient for Recipient {
            fn descriptor() -> &'static $crate::manifest::raw::StaticTaskDescriptor {
                &TASK
            }
        }
    };
}

#[cfg(not(feature = "fixed-signals"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_recipient {
    () => {};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_construct {
    (with_handle, $future:path, $($arg:ident),*) => { $future(&HANDLE, $($arg),*) };
    (plain, $future:path, $($arg:ident),*) => { $future($($arg),*) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_legacy_spawn {
    ($task:path, $policy:ident, $arguments:ident, $name:expr, ( $( $arg:ident : $arg_ty:ty ),* )) => {
        static ACTIVATION: $crate::manifest::Activation = $crate::manifest::Activation::new();

        /// Activates this permanent slot once. Rejection preserves existing tasks.
        pub fn spawn(spawner: $crate::__manifest_spawner!($policy), $( $arg : $arg_ty ),*) -> bool {
            if !ACTIVATION.claim() {
                $crate::macros::report_spawn_failure($name);
                return false;
            }
            match $crate::__manifest_token!($arguments, $task, $( $arg ),*) {
                Ok(mut token) => {
                    token.set_static_slot(ID as usize, $crate::__manifest_movable!($policy));
                    $crate::__manifest_bind!($arguments, token);
                    $crate::__manifest_publish!($policy, spawner, token);
                    true
                }
                Err(_) => {
                    $crate::macros::report_spawn_failure($name);
                    false
                }
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_spawner {
    (Movable) => {
        $crate::manifest::Spawner
    };
    (Affine) => {
        $crate::manifest::Spawner
    };
    (Interrupt) => {
        $crate::manifest::SendSpawner
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_movable {
    (Movable) => {
        true
    };
    (Affine) => {
        false
    };
    (Interrupt) => {
        false
    };
}

#[cfg(not(feature = "static-tasks"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_tables {
    ($($declaration:tt)*) => {};
}

#[cfg(feature = "static-tasks")]
#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_tables {
    (tracked: [$(($slot:ident, $policy:ident))*],
     services: [$(($service:ident, $service_policy:ident, $arguments:ident))*],
     external: [$($external:ident)*]) => {
        #[used]
        #[unsafe(export_name = "__embassy_static_task_table")]
        #[cfg_attr(target_os = "none", unsafe(link_section = ".data.static_tasks"))]
        pub static STATIC_TASKS: $crate::manifest::raw::StaticTaskTable =
            $crate::manifest::raw::StaticTaskTable::new(&[
                $( $crate::__manifest_static_ref!($slot, $policy), )*
                $( $crate::__manifest_static_ref!($service, $service_policy), )*
                $( { let _ = TaskId::$external; None }, )*
            ]);
        #[used]
        #[unsafe(export_name = "__supren_static_task_handles")]
        #[cfg_attr(target_os = "none", unsafe(link_section = ".data.static_tasks"))]
        pub static STATIC_TRACE: $crate::manifest::StaticTraceTable =
            $crate::manifest::StaticTraceTable::new(&[
                $( Some(&$slot::HANDLE), )*
                $( $crate::__manifest_handle_ref!($service, $arguments), )*
                $( { let _ = TaskId::$external; None }, )*
            ]);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_static_ref {
    ($slot:ident, Interrupt) => {
        None
    };
    ($slot:ident, $worker:ident) => {
        Some(&$slot::TASK)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __manifest_handle_ref {
    ($slot:ident, with_handle) => {
        Some(&$slot::HANDLE)
    };
    ($slot:ident, plain) => {
        None
    };
}

#[cfg(all(test, not(feature = "static-tasks")))]
mod tests {
    extern crate std;

    use super::*;
    use core::sync::atomic::AtomicU32;
    use std::boxed::Box;

    static OBSERVED: AtomicU32 = AtomicU32::new(0);

    async fn tracked(_handle: &'static crate::task_handle::TaskHandle, value: u32) {
        OBSERVED.fetch_add(value, Ordering::Relaxed);
    }

    async fn plain() {
        OBSERVED.fetch_add(1, Ordering::Relaxed);
    }

    async fn delayed(_handle: &'static crate::task_handle::TaskHandle) {
        OBSERVED.fetch_add(10, Ordering::Relaxed);
    }

    crate::define_task_manifest! {
        mod app {
            cores: 2;
            tracked {
                Tracked => tracked {
                    name: "TRACKED", core: 0, policy: Movable, profiles: crate::manifest::NORMAL,
                    task: crate::manifest::tests::tracked, args: (value: u32)
                }
            }
            services {
                Plain => plain {
                    name: "PLAIN", core: 0, policy: Affine, profiles: crate::manifest::NORMAL,
                    task: crate::manifest::tests::plain, arguments: plain, args: ()
                }
                Delayed => delayed {
                    name: "DELAYED", core: 1, policy: Affine, profiles: crate::manifest::MASS_STORAGE,
                    task: crate::manifest::tests::delayed, arguments: with_handle, args: ()
                }
            }
            external {
                Boot { name: "BOOT", core: 0, policy: Interrupt, profiles: crate::manifest::NORMAL }
            }
        }
    }

    #[test]
    fn generated_slots_publish_handles_and_cannot_respawn_after_completion() {
        assert_eq!(
            (app::TASK_COUNT, app::WORKER_COUNT, app::IRQ_COUNT),
            (4, 3, 1)
        );
        assert_eq!(app::TELEMETRY_COUNT, 1);
        assert_eq!(
            app::DESCRIPTORS[app::TaskId::Delayed as usize].profiles,
            MASS_STORAGE
        );
        assert!(core::ptr::eq(
            app::TELEMETRY_HANDLES[0],
            &app::tracked::HANDLE
        ));

        let executor = Box::leak(Box::new(embassy_executor::Executor::new()));
        executor.run_until(
            |spawner| {
                assert!(app::tracked::spawn(spawner, 100));
                assert!(!app::tracked::spawn(spawner, 1_000));
                assert!(app::plain::spawn(spawner));
                assert_ne!(app::tracked::HANDLE.task_id(), 0);
            },
            || true,
        );
        assert_eq!(OBSERVED.load(Ordering::Relaxed), 101);

        // A new executor cannot reactivate a completed permanent slot. A
        // previously dormant service can still activate after initial startup.
        let executor = Box::leak(Box::new(embassy_executor::Executor::new()));
        executor.run_until(
            |spawner| {
                assert!(!app::tracked::spawn(spawner, 1_000));
                assert!(!app::plain::spawn(spawner));
                assert!(app::delayed::spawn(spawner));
            },
            || true,
        );
        assert_eq!(OBSERVED.load(Ordering::Relaxed), 111);
    }
}
