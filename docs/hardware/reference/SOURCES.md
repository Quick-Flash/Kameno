<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Waveshare ESP32-P4-WIFI6-Touch-LCD-7B reference sources

Collected 2026-12-10.

## Files and folders

- `bsp/` : ESP-IDF BSP component `waveshare/esp32_p4_wifi6_touch_lcd_7b`, version 3.0.2 (latest on registry, created 2026-12-04; `idf_component.yml` pins `version: 3.0.2`, repo commit `fb1948e5d82a6b979b2a410f8680f6600e9e8723`).
  - Source: https://components-file.espressif.com/components/waveshare/esp32_p4_wifi6_touch_lcd_7b/3.0.2/waveshare__esp32_p4_wifi6_touch_lcd_7b-v3.0.2.zip
  - Metadata: https://components.espressif.com/api/components/waveshare/esp32_p4_wifi6_touch_lcd_7b
  - Checksums: https://components-file.espressif.com/components/waveshare/esp32_p4_wifi6_touch_lcd_7b/3.0.2/CHECKSUMS.json
- `esp_lcd_ek79007/` : LCD panel driver dependency `espressif/esp_lcd_ek79007`, version 2.0.2~1 (BSP dependency spec `^2.0.2~1`; the only matching release is 2.0.2~1).
  - Source: https://components-file.espressif.com/components/espressif/esp_lcd_ek79007/2.0.2~1/espressif__esp_lcd_ek79007-v2.0.2_1.zip
  - Metadata: https://components.espressif.com/api/components/espressif/esp_lcd_ek79007
- `schematic.pdf` : "ESP32-P4-WIFI6-Touch-LCD-7B Schematic", 2 pages, Altium Designer PDF. Linked from the wiki's Resources > Schematic Diagram section.
  - Source: https://files.waveshare.com/wiki/ESP32-P4-WIFI6-Touch-LCD-7B/ESP32-P4-WIFI6-Touch-LCD-7B.pdf
- `wiki.txt` : Plain text of the Waveshare wiki page, HTML stripped, tables kept as `| a | b |` rows (25 table rows, including the onboard interface and header tables).
  - Source: https://www.waveshare.com/wiki/ESP32-P4-WIFI6-Touch-LCD-7B

## Not obtained

- `docs.waveshare.com/ESP32-P4-WIFI6-Touch-LCD-7B` returns the same product wiki but has no schematic link, so `wiki.txt` comes from the www.waveshare.com copy.
- `api.components.espressif.com` does not resolve from this machine. The metadata came from `components.espressif.com/api/...` instead. Download URLs are in the metadata as `url` (the `download_url` field is null).
- Not fetched (not asked for): other BSP dependencies `esp_lcd_touch_gt911` (^1), `esp_codec_dev` (~1.5), `esp_lvgl_adapter`, `usb`, and `lvgl` 9.5.
- The schematic PDF was checked with `file` and `pdfinfo` only. Its pages were not inspected visually.
- Wiki tables: the text extraction is structural only. Some pin tables may be flattened onto one line.
