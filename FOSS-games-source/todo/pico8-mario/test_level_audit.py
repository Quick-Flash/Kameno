# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import unittest
from pathlib import Path

from level_audit import LevelData, audit


def decoder_for(objects, definitions):
    # One level: header type=1, background=12, width=16, then object nibbles.
    nibbles = bytes([1, 12, 0, 0, *objects, 0, 0])
    assets = {'level_nibbles.bin': nibbles, 'map_tiles.bin': bytes([7, 8, 9]),
              'sprite_flags.bin': bytes(256)}
    return LevelData(bytes(definitions), [1, len(nibbles)], assets, {'map_dimensions': [3, 1]})


class LevelAuditTests(unittest.TestCase):
    def test_variable_width_and_border_sampling(self):
        # Kind 9 consumes one extra nibble; middle repeats, final border differs.
        decoder = decoder_for([0, 0, 0, 0, 4], [14, 1, 74, 0, 0, 0, 144])
        rows, result = decoder.decode(1)
        self.assertEqual([rows[0][column] // 16 for column in range(5)], [7, 8, 8, 8, 9])
        self.assertEqual(result['records'][0]['width'], 5)

    def test_block_metadata_survives_and_repeat_uses_48_columns(self):
        definitions = [14, 1, 74] + [0] * (66 * 4)
        # Object 65: one tile, no extra data, metadata=1/16.
        rows, _ = decoder_for([4, 1, 2, 0], definitions).decode(1, repeat=1)
        self.assertEqual(rows[0][2], 7 * 16 + 1)
        self.assertEqual(rows[0][50], 7 * 16 + 1)

    def test_spawn_records_preserve_parameters_and_screen_deltas(self):
        definitions = [14, 1, 74] + [0] * (76 * 4)
        definitions[75 * 4 + 6] = 7 * 16
        # Object 75, x=2, y=13 means advance one screen; next y=3.
        rows, result = decoder_for([4, 11, 2, 13, 3, 4, 5], definitions).decode(1)
        self.assertEqual(result['spawns'], [{'pattern': 1, 'x': 18 * 8, 'y': 24, 'xv': 4, 'yv': 5}])
        self.assertEqual(rows[3][18], 7 * 16)

    def test_flags_skip_entity_marker_tiles(self):
        decoder = decoder_for([0, 0, 0, 0], [14, 1, 74, 0, 0, 0, 0])
        decoder.flags = bytes([0] * 7 + [128] + [0] * 248)
        rows, _ = decoder.decode(1)
        self.assertEqual(rows[0], {})

    def test_invalid_offset_and_object_data_fail(self):
        decoder = decoder_for([0, 1, 0, 0], [14, 1, 74, 0, 0, 0, 0])
        with self.assertRaises(ValueError):
            decoder.decode(1)
        with self.assertRaises(ValueError):
            decoder.decode(0)

    def test_all_maps_compose_and_spawn_patterns_expand(self):
        report = audit(Path(__file__).parent)
        self.assertEqual(len(report['levels']), 43)
        self.assertFalse(any('error' in level for level in report['levels']))
        self.assertEqual(len(report['compositions']), 38)
        self.assertEqual(max(level['width_tiles'] for level in report['levels']), 480)
        first = report['levels'][0]
        self.assertEqual(first['width_tiles'], 240)
        self.assertEqual(len(first['spawns']), 14)
        self.assertGreater(first['metadata_tile_count'], 0)
        self.assertTrue(report['compositions'][0]['potential_entities'])


if __name__ == '__main__':
    unittest.main()
