use crate::task_handle::TaskHandle;

pub fn all_task_handles() -> &'static [&'static TaskHandle] {
    unsafe extern "Rust" {
        #[link_name = "__start___task_handles"]
        static START: ();
        #[link_name = "__stop___task_handles"]
        static END: ();
    }

    unsafe {
        let start = &START as *const _ as *const &'static TaskHandle;
        let end = &END as *const _ as *const &'static TaskHandle;
        let len = end.offset_from(start) as usize;
        core::slice::from_raw_parts(start, len)
    }
}
