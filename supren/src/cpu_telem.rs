/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Last-known per-task CPU snapshot, written by the display task on each
//! `CPU_STATE` update and read by the USB task when serving `GetTaskStatsReq`.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::mutex::Mutex;
use task_runtime::cpu_monitor::CpuStats;

use crate::{TOTAL_CORES, TOTAL_TASKS};

pub static LAST_CPU_SNAPSHOT: Mutex<
    CriticalSectionRawMutex,
    Option<CpuStats<TOTAL_TASKS, TOTAL_CORES>>,
> = Mutex::new(None);
