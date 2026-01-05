MEMORY {
    /*
     * Adafruit RP2350 Boards have 8MB of Flash.
     */
    FLASH : ORIGIN = 0x10000000, LENGTH = 8192K - 256K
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
    /* ### Boot ROM info
     *
     * Goes after .vector_table, to keep it in the first 4K of flash
     * where the Boot ROM (and picotool) can find it
     */
    .start_block : ALIGN(4)
    {
        __start_block_addr = .;
        KEEP(*(.start_block));
        KEEP(*(.boot_info));
    } > FLASH
} INSERT AFTER .vector_table;

SECTIONS {
    .task_handles : ALIGN(4)
    {
        __start___task_handles = .;
        KEEP(*(.task_handles))
        __stop___task_handles = .;
    } > FLASH
} INSERT BEFORE .data;

/* move .text to start /after/ the boot info */
_stext = ADDR(.start_block) + SIZEOF(.start_block);

SECTIONS {
    /* ### Picotool 'Binary Info' Entries
     *
     * Picotool looks through this block (as we have pointers to it in our
     * header) to find interesting information.
     */
    .bi_entries : ALIGN(4)
    {
        /* We put this in the header */
        __bi_entries_start = .;
        /* Here are the entries */
        KEEP(*(.bi_entries));
        /* Keep this block a nice round size */
        . = ALIGN(4);
        /* We put this in the header */
        __bi_entries_end = .;
    } > FLASH
} INSERT AFTER .text;

SECTIONS {
    .ram : ALIGN(4)
    {
        __ram_start = .;
        *(.ram*)
        __ram_end = .;
    } > RAM AT > FLASH

    .fast_core_0_ram : ALIGN(4)
    {
        __fast_core_0_ram_start = .;
        *(.fast_core_0_ram*)
        __fast_core_0_ram_end = .;
    } > SRAM8 AT > FLASH

    .fast_core_1_ram : ALIGN(4)
    {
        __fast_core_1_ram_start = .;
        *(.fast_core_1_ram*)
        __fast_core_1_ram_end = .;
    } > SRAM9 AT > FLASH
} INSERT AFTER .text;

SECTIONS {
    /* ### Boot ROM extra info
     *
     * Goes after everything in our program, so it can contain a signature.
     */
    .end_block : ALIGN(4)
    {
        __end_block_addr = .;
        KEEP(*(.end_block));
    } > FLASH

} INSERT AFTER .uninit;

PROVIDE(start_to_end = __end_block_addr - __start_block_addr);
PROVIDE(end_to_start = __start_block_addr - __end_block_addr);