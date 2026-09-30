# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Apply documented byte restorations to decoded development payloads.

Original Lua is never rewritten. Known discrepancies require exact hashes;
new differences fail instead of silently choosing secondary source.
"""

import argparse
import hashlib
import json
from pathlib import Path

from audit_source import inventory, payload_literals, literals as source_literals
from source_bytes import decode_literal, repair_mojibake


ALIASES = {'dg': 'def_str', 'dx': 'loc_tbl', 'id': 'entity_obs', 'd_': 'tracks', 'tq': 'soundfx', 'demo_held': '_btn', 'demo_pressed': '_btnp'}


def restore(directory):
    manifest = json.loads((directory / 'PAYLOAD_RESTORATIONS.json').read_text())
    for filename, expected in manifest['inputs'].items():
        if hashlib.sha256((directory / filename).read_bytes()).hexdigest() != expected:
            raise ValueError(f'Restoration input changed: {filename}')
    _, literals = inventory(directory / 'mario_readable.lua')
    primary_source = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    reference_source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    corrections = {(entry['payload'], entry['literal_index']): entry for entry in manifest['corrections']}
    restored, used = {}, set()
    for name, alias in ALIASES.items():
        if name in ('demo_held', 'demo_pressed'):
            first, following = ('n2', 'ti') if name == 'demo_held' else ('ti', 'l')
            start = primary_source.index('function ' + first + '(')
            end = primary_source.index('function ' + following + '(', start)
            values = [value for _, value in source_literals(primary_source[start:end]) if len(value) > 16]
            start = reference_source.index('function ' + alias + '(')
            following = '_btnp' if name == 'demo_held' else 'e_id'
            end = reference_source.index('function ' + following + '(', start)
            expected_values = [value for _, value in source_literals(reference_source[start:end]) if len(value) > 16]
        else:
            values = literals[name]
            expected_values = payload_literals(reference_source, alias)
        source = [decode_literal(repair_mojibake(value)) for value in values]
        reference = [decode_literal(value) for value in expected_values]
        if len(source) != len(reference):
            raise ValueError(f'Payload literal count mismatch: {name}')
        restored[name] = []
        for index, (value, expected) in enumerate(zip(source, reference)):
            key = name, index
            if key in corrections:
                correction = corrections[key]
                if hashlib.sha256(value).hexdigest() != correction['source_sha256']:
                    raise ValueError(f'Source payload changed: {key}')
                if hashlib.sha256(expected).hexdigest() != correction['restored_sha256']:
                    raise ValueError(f'Reference payload changed: {key}')
                result = bytearray(value)
                for edit in reversed(correction['edits']):
                    start, end = edit['source_range']
                    if result[start:end] != bytes.fromhex(edit['source_hex']):
                        raise ValueError(f'Restoration edit does not match: {key}')
                    result[start:end] = bytes.fromhex(edit['restored_hex'])
                value = bytes(result)
                used.add(key)
            if value != expected:
                raise ValueError(f'Undocumented payload discrepancy: {key}')
            restored[name].append(value)
    if used != set(corrections):
        raise ValueError('Unused restoration entries')
    if any(len(value) != 68 for value in restored['tq']):
        raise ValueError('Restored SFX must occupy one 68-byte record')
    for index, value in enumerate(restored['d_']):
        if len(value) % (68 if index % 2 == 0 else 4):
            raise ValueError('Restored music must contain complete SFX/pattern records')
    return restored


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, help='Explicit staging directory; omit to verify only')
    args = parser.parse_args()
    payloads = restore(Path(__file__).parent)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
        for name, values in payloads.items():
            for index, value in enumerate(values):
                (args.output / f'{name}_{index:02d}.bin').write_bytes(value)
    print(f'Verified {sum(map(len, payloads.values()))} restored payload literals; original Lua unchanged.')
