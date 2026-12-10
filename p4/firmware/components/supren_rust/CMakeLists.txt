# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the Rust workspace in p4/rust with cargo and links the resulting
# static library (libsupren_p4.a) into the application. Cargo runs on every
# build; it is incremental, so an unchanged tree costs about a second.

# Board drivers implementing supren_board.h. One board per build for now;
# a second board adds its component here behind a build option.
set(SUPREN_BOARD_COMPONENT board_crowpanel7)

idf_component_register(LDFRAGMENTS "linker.lf" REQUIRES supren_shim esp_mm ${SUPREN_BOARD_COMPONENT} app_update esp_partition)

if(CMAKE_BUILD_EARLY_EXPANSION)
    return()
endif()

set(RUST_DIR "${CMAKE_CURRENT_LIST_DIR}/../../../rust")
set(RUST_TARGET "riscv32imafc-unknown-none-elf")
set(RUST_PROFILE "release")
set(RUST_TARGET_DIR "${CMAKE_BINARY_DIR}/rust-target")
set(RUST_LIB "${RUST_TARGET_DIR}/${RUST_TARGET}/${RUST_PROFILE}/libsupren_p4.a")

find_program(CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)

# Cargo features of supren-p4, comma-separated (sched-probe, update-selftest).
set(SUPREN_P4_FEATURES "" CACHE STRING "Cargo features for supren-p4")
set(RUST_FEATURES)
if(SUPREN_P4_FEATURES)
    set(RUST_FEATURES --features "${SUPREN_P4_FEATURES}")
endif()

add_custom_target(supren_rust_build
    COMMAND ${CMAKE_COMMAND} -E env "CARGO_TARGET_DIR=${RUST_TARGET_DIR}"
            ${CARGO} build -Zbuild-std=core,alloc --profile ${RUST_PROFILE} --target ${RUST_TARGET} -p supren-p4 ${RUST_FEATURES}
    WORKING_DIRECTORY "${RUST_DIR}"
    BYPRODUCTS "${RUST_LIB}"
    USES_TERMINAL
    COMMENT "Building Supren Rust library"
)

add_prebuilt_library(supren_rust_lib "${RUST_LIB}" REQUIRES supren_shim esp_mm ${SUPREN_BOARD_COMPONENT} app_update esp_partition)
add_dependencies(supren_rust_lib supren_rust_build)
target_link_libraries(${COMPONENT_LIB} INTERFACE supren_rust_lib)
# The shim links after this archive and calls back into Rust; force those
# entry points to be pulled in when the archive is scanned.
target_link_libraries(${COMPONENT_LIB} INTERFACE
    "-u supren_core_entry" "-u supren_alarm_fired" "-u supren_display_vsync" "-u supren_audio_tx_ready"
    "-u supren_wifi_event" "-u supren_gamepad_event" "-u supren_usb_rx")
