# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds supren-rescue (p4/rust) with cargo and links the static library,
# as firmware/components/supren_rust does for Supren.

idf_component_register(REQUIRES app_update esp_partition efuse hal)

if(CMAKE_BUILD_EARLY_EXPANSION)
    return()
endif()

set(RUST_DIR "${CMAKE_CURRENT_LIST_DIR}/../../../rust")
set(RUST_TARGET "riscv32imafc-unknown-none-elf")
set(RUST_TARGET_DIR "${CMAKE_BINARY_DIR}/rust-target")
set(RUST_LIB "${RUST_TARGET_DIR}/${RUST_TARGET}/release/libsupren_rescue.a")

find_program(CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)

add_custom_target(rescue_rust_build
    COMMAND ${CMAKE_COMMAND} -E env "CARGO_TARGET_DIR=${RUST_TARGET_DIR}"
            ${CARGO} build -Zbuild-std=core --release --target ${RUST_TARGET} -p supren-rescue
    WORKING_DIRECTORY "${RUST_DIR}"
    BYPRODUCTS "${RUST_LIB}"
    USES_TERMINAL
    COMMENT "Building rescue Rust library"
)

add_prebuilt_library(rescue_rust_lib "${RUST_LIB}" REQUIRES app_update esp_partition efuse hal)
add_dependencies(rescue_rust_lib rescue_rust_build)
target_link_libraries(${COMPONENT_LIB} INTERFACE rescue_rust_lib "-u supren_rescue_run")
