# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import unittest
from pathlib import Path

from cart_memory import Bits, px9, reconstruct, text_memory


def pack_bits(fields):
    bits = [((value >> bit) & 1) for value, count in fields for bit in range(count)]
    output = bytearray((len(bits) + 7) // 8)
    for index, value in enumerate(bits):
        output[index // 8] |= value << (index % 8)
    return bytes(output)


class CartMemoryTests(unittest.TestCase):
    def test_bit_reads_cross_bytes_lsb_first_and_reject_truncation(self):
        stream = Bits(bytes([0x81, 0x03]), 0)
        self.assertEqual(stream.read(7), 1)
        self.assertEqual(stream.read(3), 7)
        with self.assertRaises(ValueError):
            stream.read(7)

    def test_prediction_and_nonprediction_use_one_based_symbol_indices(self):
        # 2x1, two 2-bit symbols [1, 2], one predicted then one explicit.
        data = pack_bits([(1, 1), (0, 2), (0, 1), (1, 1), (0, 2),
                          (1, 1), (0, 2), (1, 2), (2, 2),
                          (0, 1), (0, 1), (0, 1)])
        self.assertEqual(px9(data, 0, 2, 1, 3), (2, 1, bytes([1, 2])))
        with self.assertRaises(ValueError):
            px9(data, 0, 1, 1, 3)
        with self.assertRaises(ValueError):
            px9(data[:1], 0, 2, 1, 3)

    def test_context_uses_previously_decoded_row(self):
        # 1x2, symbols [1, 2], predicted run covering both rows.
        data = pack_bits([(0, 1), (1, 1), (0, 2), (1, 1), (0, 2),
                          (1, 1), (0, 2), (1, 2), (2, 2), (1, 1), (0, 2)])
        self.assertEqual(px9(data, 0, 1, 2, 3), (1, 2, bytes([1, 1])))

    def test_initialization_reconstructs_graphics_and_flags_after_decoding(self):
        directory = Path(__file__).parent
        artifacts, report = reconstruct(directory)
        self.assertTrue(report['text_png_initialization_bytes_match'])
        self.assertEqual(report['map_dimensions'], [109, 14])
        self.assertEqual(report['gfx_dimensions'], [128, 128])
        memory = text_memory(directory / 'smbp8.p8')
        self.assertEqual(artifacts['sprite_flags.bin'], memory[0x4200:0x4300])
        self.assertNotEqual(artifacts['sprite_flags.bin'], memory[0x3000:0x3100])
        self.assertEqual(len(artifacts['level_nibbles.bin']), 8620)
        self.assertEqual(artifacts['level_nibbles.bin'][:2], bytes([memory[0x2000] >> 4, memory[0x2000] & 15]))


if __name__ == '__main__':
    unittest.main()
