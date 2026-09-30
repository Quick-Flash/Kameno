# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Reconstruct Mario initialization memory; validate text cart against PNG.

Pillow is already used by existing cart tools. Outputs are staging artifacts,
not replacements for runtime assets. Source-defined audio is audited separately.
"""

import argparse
import hashlib
import json
from pathlib import Path


class Bits:
    def __init__(self, data, address):
        self.data, self.position = data, address * 8

    def read(self, count):
        if count < 0 or self.position + count > len(self.data) * 8:
            raise ValueError('Truncated PX9 stream')
        value = 0
        for bit in range(count):
            value |= ((self.data[self.position // 8] >> (self.position % 8)) & 1) << bit
            self.position += 1
        return value

    def number(self, base):
        for count in range(1, 17):
            value = self.read(count)
            base += value
            if value < (1 << count) - 1:
                return base
        raise ValueError('PX9 number exceeds supported dimensions')


def px9(data, address, max_width, max_height, max_symbol):
    stream = Bits(data, address)
    width, height = stream.number(0) + 1, stream.number(0) + 1
    bits, count = stream.number(1), stream.number(1)
    if width > max_width or height > max_height or bits > 8 or count > 256:
        raise ValueError('Invalid PX9 header')
    symbols = [stream.read(bits) for _ in range(count)]
    if len(set(symbols)) != count or max(symbols) > max_symbol:
        raise ValueError('Invalid PX9 symbols')
    output, contexts = bytearray(width * height), {}
    remaining, predicted = 0, False
    for row in range(height):
        for column in range(width):
            remaining -= 1
            if remaining < 1:
                remaining = stream.number(1)
                predicted = not predicted
            above = output[(row - 1) * width + column] if row else 0
            choices = contexts.setdefault(above, symbols.copy())
            index = 0 if predicted else stream.number(2) - 1
            if index >= len(choices):
                raise ValueError('PX9 symbol index out of range')
            value = choices[index]
            choices.insert(0, choices.pop(index))
            symbols.insert(0, symbols.pop(symbols.index(value)))
            output[row * width + column] = value
    return width, height, bytes(output)


def sections(path):
    result, name = {}, None
    for line in path.read_text(encoding='utf-8').splitlines():
        if line.startswith('__') and line.endswith('__'):
            name = line
            result[name] = []
        elif name:
            result[name].append(line)
    return result


def text_memory(path):
    source = sections(path)
    memory = bytearray(0x4300)
    map_bytes = bytes.fromhex(''.join(source['__map__']))
    flags = bytes.fromhex(''.join(source['__gff__']))
    if len(map_bytes) != 4096 or len(flags) != 256:
        raise ValueError('Unexpected Mario map/flag section sizes')
    memory[0x2000:0x3000] = map_bytes
    memory[0x3000:0x3100] = flags
    rows = [line for line in source['__sfx__'] if line]
    if len(rows) != 64:
        raise ValueError('Expected 64 sound memory rows')
    for sound, row in enumerate(rows):
        if len(row) != 168:
            raise ValueError('Unexpected sound memory row length')
        address = 0x3200 + sound * 68
        memory[address + 64:address + 68] = bytes.fromhex(row[:8])
        for note in range(32):
            value = row[8 + note * 5:13 + note * 5]
            pitch, instrument, volume, effect = int(value[:2], 16), *[int(c, 16) for c in value[2:]]
            packed = pitch | ((instrument & 7) << 6) | (volume << 9) | (effect << 12) | ((instrument & 8) << 12)
            memory[address + note * 2:address + note * 2 + 2] = packed.to_bytes(2, 'little')
    rows = [line for line in source['__music__'] if line]
    if len(rows) != 64:
        raise ValueError('Expected 64 music memory rows')
    for pattern, row in enumerate(rows):
        flag_text, channels_text = row.split()
        flags = int(flag_text, 16)
        channels = bytearray.fromhex(channels_text)
        if len(channels) != 4:
            raise ValueError('Unexpected music memory row length')
        for channel in range(4):
            channels[channel] |= ((flags >> channel) & 1) << 7
        memory[0x3100 + pattern * 4:0x3104 + pattern * 4] = channels
    return memory


def reconstruct(directory):
    from PIL import Image

    png_path = directory / 'smbp8.p8.png'
    text_path = directory / 'smbp8.p8'
    with Image.open(png_path) as image:
        if image.size != (160, 205):
            raise ValueError('Unexpected cart PNG dimensions')
        image = image.convert('RGBA')
        pixels = image.get_flattened_data() if hasattr(image, 'get_flattened_data') else image.getdata()
        cart = bytes((b & 3) | ((g & 3) << 2) | ((r & 3) << 4) | ((a & 3) << 6) for r, g, b, a in pixels)
    initial = text_memory(text_path)
    if initial[0x2000:0x4300] != cart[0x2000:0x4300]:
        raise ValueError('Text/PNG initialization input mismatch')
    memory = bytearray(65536)
    memory[:0x4300] = cart[:0x4300]
    memory[32768:41728] = memory[8192:17152]
    nibble_source = bytes(memory[8192:12502])
    width, height, tiles = px9(memory, 37077, 128, 32, 255)
    for row in range(height):
        memory[0x2000 + row * 128:0x2000 + row * 128 + width] = tiles[row * width:(row + 1) * width]
    gfx_width, gfx_height, pixels = px9(memory, 37881, 128, 128, 15)
    for row in range(gfx_height):
        for column in range(gfx_width):
            address = row * 64 + column // 2
            shift = (column % 2) * 4
            memory[address] = (memory[address] & ~(15 << shift)) | (pixels[row * gfx_width + column] << shift)
    memory[12288:12544] = memory[16896:17152]
    artifacts = {
        'gfx.bin': bytes((value >> 4) | ((value & 15) << 4) for value in memory[:8192]),
        'map_tiles.bin': tiles,
        'sprite_flags.bin': bytes(memory[12288:12544]),
        'level_nibbles.bin': bytes(nibble for value in nibble_source for nibble in (value >> 4, value & 15)),
    }
    report = {
        'inputs': {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in (text_path, png_path)},
        'text_png_initialization_bytes_match': True,
        'map_dimensions': [width, height],
        'gfx_dimensions': [gfx_width, gfx_height],
        'artifacts': {name: {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()} for name, data in artifacts.items()},
        'limitation': 'Initialization data verified between named cart and PNG. Their correspondence to readable Lua game version and reference runtime remains pending.',
    }
    return artifacts, report


def previews(output, artifacts, report):
    from PIL import Image

    palette = bytes.fromhex('0000001d2b537e2553008751ab52365f574fc2c3c7fff1e8ff004dffa300ffec2700e43629adff83769cff77a8ffccaa')
    gfx = artifacts['gfx.bin']

    def pixel(x, y):
        value = gfx[y * 64 + x // 2]
        color = value >> 4 if x % 2 == 0 else value & 15
        return palette[color * 3:color * 3 + 3]

    image = Image.frombytes('RGB', (128, 128), b''.join(pixel(x, y) for y in range(128) for x in range(128)))
    image.save(output / 'gfx_preview.png')
    width, height = report['map_dimensions']
    tiles = artifacts['map_tiles.bin']
    rgb = bytearray()
    for y in range(height * 8):
        for x in range(width * 8):
            tile = tiles[(y // 8) * width + x // 8]
            rgb.extend(pixel((tile % 16) * 8 + x % 8, (tile // 16) * 8 + y % 8))
    Image.frombytes('RGB', (width * 8, height * 8), bytes(rgb)).save(output / 'map_tiles_preview.png')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, help='Explicit staging directory; omit to audit only')
    args = parser.parse_args()
    artifacts, report = reconstruct(Path(__file__).parent)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
        for name, data in artifacts.items():
            (args.output / name).write_bytes(data)
        (args.output / 'MEMORY_AUDIT.json').write_text(json.dumps(report, indent=2) + '\n')
        previews(args.output, artifacts, report)
    print(json.dumps(report, indent=2))
