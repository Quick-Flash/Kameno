/*
 * Memory configuration for build.rs parsing:
 * Ensure it stays updated to stay accurate
 * FLASH_SIZE = 8192K
 * BOOT_CONFIG_SIZE = 4K
 * STORAGE_SIZE = 16K
 */

MEMORY {
    /*
     * Adafruit RP2350 Boards have 8MB of Flash.
     * Layout: FLASH (8172K) | BOOT_CONFIG (4K) | PERSISTENT_FLASH (16K)
     */
    FLASH : ORIGIN = 0x10000000, LENGTH = 8192K - 4K - 16K
    BOOT_CONFIG : ORIGIN = 0x10000000 + 8192K - 4K - 16K, LENGTH = 4K
    PERSISTENT_FLASH : ORIGIN = 0x10000000 + 8192K - 16K, LENGTH = 16K
    /*
     * RAM consists of 8 banks, SRAM0-SRAM7, with a striped mapping.
     * This is usually good for performance, as it distributes load on
     * those banks evenly.
     */
    RAM : ORIGIN = 0x20000000, LENGTH = 512K
    /*
     * RAM banks 8 and 9 use a direct mapping. They can be used to have
     * memory areas dedicated for some specific job, improving predictability
     * of access times.
     * Example: Separate stacks for core0 and core1.
     */
    SRAM8 : ORIGIN = 0x20080000, LENGTH = 4K
    SRAM9 : ORIGIN = 0x20081000, LENGTH = 4K
}

SECTIONS {
    /* ### Boot ROM info */
    .start_block : ALIGN(4)
    {
        __start_block_addr = .;
        KEEP(*(.start_block));
        KEEP(*(.boot_info));
    } > FLASH
} INSERT AFTER .vector_table;

/* move .text to start /after/ the boot info, aligned to 8 bytes (Armv8-M requirement) */
_stext = ALIGN(ADDR(.start_block) + SIZEOF(.start_block), 8);

SECTIONS {
    /* ### Picotool 'Binary Info' Entries */
    .bi_entries : ALIGN(4)
    {
        __bi_entries_start = .;
        KEEP(*(.bi_entries));
        . = ALIGN(4);
        __bi_entries_end = .;
    } > FLASH
} INSERT AFTER .text;

SECTIONS {
    .task_handles : ALIGN(4)
    {
        __start___task_handles = .;
        KEEP(*(.task_handles))
        __stop___task_handles = .;
    } > FLASH
} INSERT BEFORE .data;

SECTIONS {
    .perf_zones : ALIGN(4)
    {
        __start___perf_zones = .;
        KEEP(*(.perf_zones))
        __stop___perf_zones = .;
    } > FLASH
} INSERT BEFORE .data;

SECTIONS {
    .perf_stats : ALIGN(4)
    {
        __start___perf_stats = .;
        KEEP(*(.perf_stats))
        __stop___perf_stats = .;
    } > FLASH
} INSERT BEFORE .data;

/* DMA ring needs 2 KiB alignment. Place first in main RAM so alignment
 * consumes no leading gap and no longer pads .data/.bss boundary. Audio
 * owner clears complete ring before DMA starts; reset need not zero it. */
SECTIONS {
    .audio_dma_ring (NOLOAD) : ALIGN(4096)
    {
        *(.audio_dma_ring);
    } > RAM
} INSERT BEFORE .data;

/* Compiler builtins (memcpy, memset, division, ...) run from RAM, copied at
 * boot with .data. RAM code then reaches them without linker thunks, which
 * matters for the session RAM code below. */
SECTIONS {
    .ram_text : ALIGN(4)
    {
        *libcompiler_builtins*:(.text .text.*)
        . = ALIGN(4);
    } > RAM AT > FLASH
} INSERT AFTER .data;

/* Session RAM code (supren_games::ram_code). Games that never run at the
 * same time share one RAM region: each image is linked to run at the
 * region's start, and a session copies its image in when it starts. The
 * images are stored in flash after `.end_block`, the last flash section, so
 * no other section's load address can overlap them. */
SECTIONS {
    OVERLAY : AT(ALIGN(ADDR(.end_block) + SIZEOF(.end_block), 8))
    {
        .gb_code { *(.gb_ramfunc .gb_ramfunc.*) }
        .nes_code { *(.nes_ramfunc .nes_ramfunc.*) }
        .drone_code { *(.drone_ramfunc .drone_ramfunc.*) }
        .pico8_code { *(.pico8_ramfunc .pico8_ramfunc.*) }
    } > RAM
    __gb_code_start = ADDR(.gb_code);
    __gb_code_end = ADDR(.gb_code) + SIZEOF(.gb_code);
    __gb_code_load = LOADADDR(.gb_code);
    __nes_code_start = ADDR(.nes_code);
    __nes_code_end = ADDR(.nes_code) + SIZEOF(.nes_code);
    __nes_code_load = LOADADDR(.nes_code);
    __drone_code_start = ADDR(.drone_code);
    __drone_code_end = ADDR(.drone_code) + SIZEOF(.drone_code);
    __drone_code_load = LOADADDR(.drone_code);
    __pico8_code_start = ADDR(.pico8_code);
    __pico8_code_end = ADDR(.pico8_code) + SIZEOF(.pico8_code);
    __pico8_code_load = LOADADDR(.pico8_code);
} INSERT BEFORE .bss;

/* SRAM8 - dedicated bank for core 0 */
SECTIONS {
    .sram8 : ALIGN(4)
    {
        . = ALIGN(4);
        __ssram8 = .;
        *(.sram8 .sram8.*);
        . = ALIGN(4);
        __esram8 = .;
    } > SRAM8 AT > FLASH

    __sisram8 = LOADADDR(.sram8);
} INSERT AFTER .bss;

/* SRAM9 - dedicated bank for core 1 */
SECTIONS {
    .sram9 : ALIGN(4)
    {
        . = ALIGN(4);
        __ssram9 = .;
        *(.sram9 .sram9.*);
        . = ALIGN(4);
        __esram9 = .;
    } > SRAM9 AT > FLASH

    __sisram9 = LOADADDR(.sram9);
} INSERT AFTER .sram8;

SECTIONS {
    /* ### Boot ROM extra info */
    .end_block : ALIGN(4)
    {
        __end_block_addr = .;
        KEEP(*(.end_block));
    } > FLASH
} INSERT AFTER .uninit;

PROVIDE(start_to_end = __end_block_addr - __start_block_addr);
PROVIDE(end_to_start = __start_block_addr - __end_block_addr);

ASSERT(__end_block_addr <= ORIGIN(BOOT_CONFIG), "Program overflowed into BOOT_CONFIG region");
ASSERT(ADDR(.audio_dma_ring) == ORIGIN(RAM), "Audio DMA ring must start main RAM");
ASSERT(SIZEOF(.audio_dma_ring) == 4K, "Audio DMA ring must remain exactly 4 KiB");
/* Core 0 executes migrated tasks too. Leave room for synchronous task frames
 * and IRQs; a successful data-region link alone does not reserve a stack. */
ASSERT(ORIGIN(RAM) + LENGTH(RAM) - __euninit >= 32K, "Core 0 stack reserve fell below 32 KiB");
ASSERT(LOADADDR(.pico8_code) + SIZEOF(.pico8_code) <= ORIGIN(BOOT_CONFIG), "RAM code images overflowed into BOOT_CONFIG region");
ASSERT(ORIGIN(BOOT_CONFIG) + LENGTH(BOOT_CONFIG) == ORIGIN(PERSISTENT_FLASH), "BOOT_CONFIG and PERSISTENT_FLASH must be adjacent");
