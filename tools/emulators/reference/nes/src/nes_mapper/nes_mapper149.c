/*
 * Copyright PeakRacing
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

#include "nes.h"

/*
 * Mapper 149 - Sachen SA-0036 (台湾麻雀 等).
 * Authority: Mesen2 Core/NES/Mappers/Sachen/Sachen_149.h.
 *
 * 32KB of PRG is fixed at $8000 and only the two 8KB CHR banks switch - the bank
 * number is bit 7 of the written byte (NOT the low bits, which the earlier
 * implementation used: those images have 16KB of CHR = 2 banks, so bit 7 is the only
 * bit the board actually wires up).
 */

typedef struct {
    uint8_t chr;
} mapper149_register_t;

static void mapper149_update(nes_t* nes) {
    mapper149_register_t* r = (mapper149_register_t*)nes->nes_mapper.mapper_register;
    if (nes->nes_rom.chr_rom_size > 0) {
        nes_load_chrrom_8k(nes, 0, r->chr);
    }
}

static void nes_mapper_init(nes_t* nes) {
    if (nes->nes_mapper.mapper_register == NULL) {
        nes->nes_mapper.mapper_register = nes_mapper_register_alloc(nes, (uint16_t)sizeof(mapper149_register_t));
        if (nes->nes_mapper.mapper_register == NULL) return;
    }
    mapper149_register_t* r = (mapper149_register_t*)nes->nes_mapper.mapper_register;
    nes_memset(r, 0, sizeof(mapper149_register_t));

    nes_load_prgrom_32k(nes, 0, 0);
    nes_load_chrrom_8k(nes, 0, 0);
    mapper149_update(nes);
}

static void nes_mapper_write(nes_t* nes, uint16_t address, uint8_t data) {
    mapper149_register_t* r = (mapper149_register_t*)nes->nes_mapper.mapper_register;
    (void)address;
    r->chr = (uint8_t)((data >> 7) & 0x01u);
    mapper149_update(nes);
}

static void nes_mapper_state_reapply(nes_t* nes) {
    mapper149_update(nes);
}

int nes_mapper149_init(nes_t* nes) {
    nes->nes_mapper.mapper_init          = nes_mapper_init;
    nes->nes_mapper.mapper_write         = nes_mapper_write;
    nes->nes_mapper.mapper_state_reapply = nes_mapper_state_reapply;
    return NES_OK;
}
