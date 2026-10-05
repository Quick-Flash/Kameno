# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Strict decoding for Mario's quoted PICO-8 source payloads.

Character indices checked against Shrinko8 pico_defs.py and named cart:
https://github.com/thisismypassport/shrinko8/blob/main/pico_defs.py
Unknown glyphs and escapes fail rather than silently emit UTF-8 bytes.
"""

import re


CONTROL_GLYPHS = '\0¹²³⁴⁵⁶⁷⁸\t\nᵇᶜ\rᵉᶠ▮■□⁙⁘‖◀▶「」¥•、。゛゜'
HIGH_GLYPHS = (
    '█▒🐱⬇░✽●♥☉웃⌂⬅😐♪🅾◆'
    '…➡★⧗⬆ˇ∧❎▤▥あいうえおか'
    'きくけこさしすせそたちつてとなに'
    'ぬねのはひふへほまみむめもやゆよ'
    'らりるれろわをんっゃゅょアイウエ'
    'オカキクケコサシスセソタチツテト'
    'ナニヌネノハヒフヘホマミムメモヤ'
    'ユヨラリルレロワヲンッャュョ◜◝'
)
assert len(CONTROL_GLYPHS) == 32
assert len(HIGH_GLYPHS) == 128
GLYPH_BYTES = {ch: i for i, ch in enumerate(CONTROL_GLYPHS)}
GLYPH_BYTES.update({ch: i + 128 for i, ch in enumerate(HIGH_GLYPHS)})
GLYPH_BYTES['○'] = 127
ESCAPES = {'a': 7, 'b': 8, 'f': 12, 'n': 10, 'r': 13, 't': 9,
           'v': 11, '\\': 92, '"': 34, "'": 39}


def repair_mojibake(value):
    """Reverse observed mixed Latin-1/Windows-1252 decoding, once.

    Comparison only. This does not restore changed payload whitespace.
    """
    raw = bytearray()
    for char in value:
        try:
            raw.extend(char.encode('latin-1'))
        except UnicodeEncodeError:
            raw.extend(char.encode('cp1252'))
    return raw.decode('utf-8')


def decode_literal(value):
    """Decode preserved escape text into one-byte PICO-8 characters."""
    result = bytearray()
    i = 0
    while i < len(value):
        char = value[i]
        if char == '\\':
            i += 1
            if i == len(value):
                raise ValueError('Trailing escape')
            match = re.match(r'[0-9]{1,3}', value[i:])
            if match:
                number = int(match.group())
                if number > 255:
                    raise ValueError(f'Byte escape exceeds 255: {number}')
                result.append(number)
                i += len(match.group())
                continue
            if value[i] not in ESCAPES:
                raise ValueError(f'Unsupported escape: {value[i]!r}')
            result.append(ESCAPES[value[i]])
        elif ord(char) < 128:
            result.append(ord(char))
        elif char in GLYPH_BYTES:
            result.append(GLYPH_BYTES[char])
            if i + 1 < len(value) and value[i + 1] == '\ufe0f':
                i += 1
        else:
            raise ValueError(f'Unknown PICO-8 glyph: {char!r}')
        i += 1
    return bytes(result)
