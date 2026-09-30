# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Decode named-cart level records without dropping fractional block metadata.

Diagnostic only: readable-source object payload still requires restoration.
"""

import argparse
import hashlib
import json
from pathlib import Path

from audit_source import payload_literals
from cart_memory import reconstruct
from source_bytes import decode_literal, repair_mojibake
from restore_payloads import restore


TRAITS = ((1, 1, 2, 1, 3, 3), (7, 1, 2, 1, 3, 3),
          (1, 7, 2, 1, 3, 3), (7, 7, 2, 1, 3, 3),
          (7, 7, 1, 1, 2, 2), (7, 1, 1, 1, 5, 6),
          (1, 7, 1, 1, 5, 6), (7, 7, 1, 1, 5, 6), None,
          (7, 1, 1, 2, 4, 4), (1, 7, 1, 2, 4, 4),
          (7, 7, 1, 2, 4, 4), None,
          (7, 1, 1, 1, 5, 6), (1, 7, 1, 1, 5, 6),
          (7, 7, 1, 1, 5, 6))
REMAP = (21, 45, 83, 9, 24, 25, 28, 15)


class LevelData:
    def __init__(self, definitions, offsets, assets, report):
        self.definitions = definitions
        self.offsets = offsets
        self.nibbles = assets['level_nibbles.bin']
        self.tiles = assets['map_tiles.bin']
        # Include overwritten writes, not only final map contents, when
        # building firmware's lossless byte-sized tile dictionary.
        self.tile_values = {0}
        self.flags = assets['sprite_flags.bin']
        self.map_width, self.map_height = report['map_dimensions']
        if not all(a < b for a, b in zip(self.offsets, self.offsets[1:])):
            raise ValueError('Unordered level offsets')
        if self.offsets[0] < 1 or self.offsets[-1] > len(self.nibbles):
            raise ValueError('Level offsets out of bounds')

    def decode(self, level, repeat=0, rows=None):
        if not 1 <= level < len(self.offsets):
            raise ValueError('Level index out of bounds')
        rows = [{} for _ in range(14)] if rows is None or repeat else rows
        cursor, end = self.offsets[level - 1], self.offsets[level] - 1

        def read(count):
            nonlocal cursor
            if cursor + count > self.offsets[level]:
                raise ValueError(f'Level {level}: truncated object at nibble {cursor}')
            result = 0
            for _ in range(count):
                result = result * 16 + self.nibbles[cursor - 1]
                cursor += 1
            return result

        level_type, background, width = read(1), read(1), read(2) * 16 + 16
        screen, records, spawns = 0, [], []
        while cursor < end:
            position = cursor
            number = read(2)
            if number >= 128:
                x, y = number % 16, read(1)
                number = REMAP[number // 16 - 8]
            else:
                x, y = read(1), read(1)
            if y > 12:
                screen += y - 12
                y = read(1)
            x += screen * 16
            start = number * 4 + 3
            if start + 4 > len(self.definitions):
                raise ValueError(f'Level {level}: missing object definition {number}')
            sx, sy, dimensions, variant = self.definitions[start:start + 4]
            dw, dh, kind = dimensions // 16 + 1, dimensions % 16 + 1, variant // 16
            traits = TRAITS[kind]
            if traits is None:
                raise ValueError(f'Level {level}: unsupported object kind {kind} at nibble {position}')
            params = []
            for selector in traits:
                # Source evaluates t(z\7) even when selecting constant.
                extra = read(selector // 7)
                params.append((0, 1, 256, self.definitions[1], dw, dh, extra)[selector - 1])
            xv, yv, border_start, border_end, pxsize, pysize = params
            tw = max(dw + xv, xv * 16 * (kind // 13)) - 1
            th = max(dh + yv, yv * self.definitions[0] * (kind // 13)) - 1
            metadata = number - 64 if 65 <= number <= 74 else 0
            if 75 <= number <= 122:
                spawns.append({'pattern': number - 74, 'x': x * 8, 'y': y * 8, 'xv': xv, 'yv': yv})
            records.append({'nibble': position, 'object': number, 'x': x, 'y': y, 'width': tw + 1, 'height': th + 1, 'kind': kind})
            for repetition in range(repeat + 1):
                for column in range(tw + 1):
                    for row in range(th + 1):
                        px, py = (column - dw) % pxsize, (row - dh) % pysize
                        tx = sx + (border_start * dw + px + border_end * (column // tw * (pxsize - px) + dw) if column >= dw else column)
                        ty = sy + (border_start * dh + py + border_end * (row // th * (pysize - py) + dh) if row >= dh else row)
                        if not 0 <= tx < self.map_width or not 0 <= ty < self.map_height:
                            raise ValueError(f'Level {level}: lookup outside decoded map ({tx}, {ty})')
                        tile = self.tiles[ty * self.map_width + tx]
                        if self.flags[tile] < 128 and y + row < 14:
                            self.tile_values.add(tile * 16 + metadata)
                            rows[y + row][x + column + repetition * 48] = tile * 16 + metadata
        return rows, {'level': level, 'type': level_type, 'background': background, 'width_tiles': width,
                      'cursor': cursor, 'end': end, 'records': records, 'spawns': spawns}


def audit(directory):
    assets, report = reconstruct(directory)
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    payloads = restore(directory)
    decoder = LevelData(payloads['dg'][0], [int(value) for value in payloads['dx'][0].split(b',')], assets, report)
    results = []
    for level in range(1, len(decoder.offsets)):
        try:
            rows, result = decoder.decode(level)
            result['tile_count'] = sum(len(row) for row in rows)
            result['metadata_tile_count'] = sum(value % 16 != 0 for row in rows for value in row.values())
            results.append(result)
        except ValueError as error:
            results.append({'level': level, 'error': str(error)})
    background_start = source.index('bgnum=ord(')
    from audit_source import literals
    backgrounds = decode_literal(next(value for offset, value in literals(source) if offset > background_start))
    readable = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    readable_start = readable.index('tk=ord(')
    readable_backgrounds = decode_literal(repair_mojibake(next(value for offset, value in literals(readable) if offset > readable_start)))
    if readable_backgrounds != backgrounds:
        raise ValueError('Readable/named background mapping mismatch')
    spawn_patterns = decode_literal(repair_mojibake(payload_literals(readable, 'id')[0])).split(b':')
    if decode_literal(payload_literals(source, 'entity_obs')[0]).split(b':') != spawn_patterns:
        raise ValueError('Readable/named spawn pattern mismatch')
    compositions = []
    for level in range(1, 39):
        rows, background_result = decoder.decode(backgrounds[level - 1], repeat=8)
        rows, result = decoder.decode(level, rows=rows)
        expanded = []
        for spawn in background_result['spawns'] + result['spawns']:
            pattern = spawn_patterns[spawn['pattern'] - 1]
            parts = pattern.split(b',', 1)
            if len(parts) != 2 or len(parts[1]) % 2:
                raise ValueError(f'Invalid spawn pattern {spawn["pattern"]}')
            entity_id = int(parts[0])
            for index in range(0, len(parts[1]), 2):
                expanded.append({'entity': entity_id, 'x': spawn['x'] + parts[1][index],
                                 'y': spawn['y'] + parts[1][index + 1], 'pattern': spawn['pattern'],
                                 'cx': spawn['x'] + 4, 'cy': spawn['y'] + 4,
                                 'index': index // 2, 'xv': spawn['xv'], 'yv': spawn['yv']})
        compositions.append({'map': level, 'background_map': backgrounds[level - 1],
                             'width_tiles': result['width_tiles'],
                             'stored_columns': max(max(row, default=-1) for row in rows) + 1,
                             'metadata_tile_count': sum(value % 16 != 0 for row in rows for value in row.values()),
                             'spawn_points': len(result['spawns']) + len(background_result['spawns']),
                             'potential_entities': expanded})
    return {'source_sha256': hashlib.sha256((directory / 'smbp8.p8').read_bytes()).hexdigest(),
            'definition_bytes': len(decoder.definitions), 'levels': results, 'compositions': compositions,
            'limitation': 'Development payloads restored through explicit manifest and checked against named-cart decoder. Runtime parity pending.'}


def preview(directory, output, level):
    from PIL import Image
    from audit_source import literals

    assets, report = reconstruct(directory)
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    payloads = restore(directory)
    decoder = LevelData(payloads['dg'][0], [int(value) for value in payloads['dx'][0].split(b',')], assets, report)
    start = source.index('bgnum=ord(')
    backgrounds = decode_literal(next(value for offset, value in literals(source) if offset > start))
    rows, _ = decoder.decode(backgrounds[level - 1], repeat=8)
    rows, result = decoder.decode(level, rows=rows)
    gfx = assets['gfx.bin']
    # Raw palette preview; source's per-level palette changes remain pending.
    palette = bytes.fromhex('0000001d2b537e2553008751ab52365f574fc2c3c7fff1e8ff004dffa300ffec2700e43629adff83769cff77a8ffccaa')
    rgb = bytearray()
    for y in range(112):
        for x in range(result['width_tiles'] * 8):
            value = rows[y // 8].get(x // 8, 0)
            tile = value // 16
            color = result['background']
            if tile:
                gx, gy = tile % 16 * 8 + x % 8, tile // 16 * 8 + y % 8
                byte = gfx[gy * 64 + gx // 2]
                pixel = byte >> 4 if gx % 2 == 0 else byte & 15
                if pixel != 12:
                    color = pixel
            rgb.extend(palette[color * 3:color * 3 + 3])
    Image.frombytes('RGB', (result['width_tiles'] * 8, 112), bytes(rgb)).save(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--preview', type=Path, help='Map 1 preview; raw palette, no entities')
    args = parser.parse_args()
    report = audit(Path(__file__).parent)
    if args.output:
        args.output.write_text(json.dumps(report, indent=2) + '\n')
    if args.preview:
        preview(Path(__file__).parent, args.preview, 1)
    failures = [level for level in report['levels'] if 'error' in level]
    print(json.dumps({'levels': len(report['levels']), 'failures': failures}, indent=2))
