/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

ENTRY(_start)

MEMORY
{
  FLASH (rx)  : ORIGIN = 0x10000000, LENGTH = 8M
  RAM   (rwx) : ORIGIN = 0x20000000, LENGTH = 0x00082000
}

_stack_top = 0x20080000;

SECTIONS
{
  .text : ALIGN(4)
  {
    KEEP(*(.text._start))
    *(.text .text.*)
    *(.rodata .rodata.*)
    *(.ARM.extab .ARM.extab.*)
    *(.eh_frame .eh_frame.*)
  } > FLASH

  .ARM.exidx : ALIGN(4)
  {
    *(.ARM.exidx .ARM.exidx.*)
  } > FLASH

  .nes_ramfunc : ALIGN(4)
  {
    _nes_ramfunc_start = .;
    *(.nes_ramfunc .nes_ramfunc.*)
    _nes_ramfunc_end = .;
  } > RAM AT > FLASH
  _nes_ramfunc_load = LOADADDR(.nes_ramfunc);

  .data : ALIGN(4)
  {
    _data_start = .;
    *(.data .data.*)
    _data_end = .;
  } > RAM AT > FLASH
  _data_load = LOADADDR(.data);

  .bss (NOLOAD) : ALIGN(4)
  {
    _bss_start = .;
    *(.bss .bss.*)
    *(COMMON)
    _bss_end = .;
  } > RAM

  .nes_bench_config 0x20081000 (NOLOAD) :
  {
    _bench_config_start = .;
    KEEP(*(.nes_bench_config))
    _bench_config_end = .;
  } > RAM

  .nes_bench_result 0x20081020 (NOLOAD) :
  {
    _bench_result_start = .;
    KEEP(*(.nes_bench_result))
    _bench_result_end = .;
  } > RAM

  ASSERT(_nes_ramfunc_end <= 0x20070000, ".nes_ramfunc overlaps reserved stack")
  ASSERT(_data_end <= 0x20070000, ".data overlaps reserved stack")
  ASSERT(_bss_end <= 0x20070000, ".bss overlaps reserved stack")
  ASSERT(_stack_top - 0x20070000 >= 0x10000, "less than 64 KiB reserved for stack")
  ASSERT(_bench_config_start >= _stack_top, "bench config must sit above stack")
  ASSERT(_bench_result_start >= _stack_top, "bench result must sit above stack")

  /DISCARD/ : { *(.comment .note .note.*) }
}
