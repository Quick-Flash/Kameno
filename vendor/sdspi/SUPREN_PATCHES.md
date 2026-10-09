# Supren patches to `sdspi`

`sdspi` from `MabezDev/embedded-fatfs` at 919e569, with one patch (search
`SUPREN PATCH` in `src/lib.rs`):

- `SdSpi::set_block_crc16(fn(&[u8]) -> u16)` replaces the per-block CRC-16 source,
  used for both the check after a block read and the CRC sent after a block write.
  `crc16` is now `pub` and stays the default. `supren/src/driver/sd_spi.rs`
  supplies the RP2350 DMA sniffer's result instead, avoiding a software CRC over
  every 512-byte block.

`Cargo.toml` points `block-device-driver` at the same git repository instead of a
relative path.
