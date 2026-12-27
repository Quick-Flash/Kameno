#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Pinned CGB-C hardware-result STOP/KEY1 tests; native pixels, no new goldens."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

ROOT = Path(__file__).resolve().parents[3]
MANIFEST = ROOT / 'tools/emulators/gb/gb-stop-cgb-tests.json'
OUT = ROOT / 'target/emulators/gb-diagnosis/gb-stop-cgb'


def digest(data):
    return hashlib.sha256(data).hexdigest()


def write_json(path, value):
    with path.open('w', encoding='utf-8', newline='') as stream:
        stream.write(json.dumps(value, indent=2) + '\n')


def validate_contract(manifest):
    if (manifest['schema'], manifest['model'], manifest['frames']) != (1, 'CGB-C', 15):
        raise RuntimeError('hardware-test schema/model/frame contract changed')
    if len(manifest['cases']) != 11 or len({c['file'] for c in manifest['cases']}) != 11:
        raise RuntimeError('hardware-test case membership changed')
    for case in manifest['cases']:
        match = re.search(r'cgb04c_out([0-9A-Fa-f]+)\.asm$', case['file'])
        if match is None or match[1].upper() != case['expected']:
            raise RuntimeError('expected value differs from upstream hardware-result filename')
        name = 'test/hwtests/speedchange/' + case['file']
        if name not in manifest['sources']:
            raise RuntimeError('missing pinned test source: ' + name)


def sources(manifest, fetch=False):
    directory = OUT / 'sources'
    directory.mkdir(parents=True, exist_ok=True)
    for name, record in manifest['sources'].items():
        path = directory / Path(name).name
        if fetch and (not path.is_file() or digest(path.read_bytes()) != record['sha256']):
            with urllib.request.urlopen(record['url'], timeout=30) as response:
                data = response.read()
            if digest(data) != record['sha256']:
                raise RuntimeError('download identity mismatch: ' + name)
            path.write_bytes(data)
        if not path.is_file() or digest(path.read_bytes()) != record['sha256']:
            raise RuntimeError('missing/mismatched source; run explicit fetch: ' + name)
    return directory


def verify_rom(case, data):
    if digest(data) != case['rom_sha256']:
        raise RuntimeError('assembled ROM identity mismatch: ' + case['file'])


def decode(image, rom, digits):
    if len(image) != 160 * 144 * 2:
        raise RuntimeError('wrong native image size')
    font = rom[0x7a00:0x7b00]
    if len(font) != 256:
        raise RuntimeError('missing upstream hexadecimal font')
    value = ''
    for digit in range(digits):
        matches = []
        for nibble in range(16):
            same = True
            for y in range(8):
                low, high = font[nibble * 16 + y * 2:nibble * 16 + y * 2 + 2]
                for x in range(8):
                    shade = ((low >> (7-x)) & 1) | (((high >> (7-x)) & 1) << 1)
                    expected = 0 if shade == 3 else 0xffff
                    offset = (y * 160 + digit * 8 + x) * 2
                    same &= int.from_bytes(image[offset:offset+2], 'little') == expected
            if same:
                matches.append(f'{nibble:X}')
        value += matches[0] if len(matches) == 1 else '?'
    return value


def negative_controls(manifest, case, rom, image):
    changed = bytes([image[0] ^ 1]) + image[1:]
    if decode(changed, rom, len(case['expected'])) == case['expected']:
        raise RuntimeError('native-pixel corruption was accepted')
    try:
        verify_rom(case, bytes([rom[0] ^ 1]) + rom[1:])
    except RuntimeError:
        pass
    else:
        raise RuntimeError('ROM corruption was accepted')
    for alteration in ('model', 'frames', 'cases', 'expected'):
        changed_manifest = copy.deepcopy(manifest)
        if alteration == 'cases':
            changed_manifest['cases'].pop()
        elif alteration == 'expected':
            changed_manifest['cases'][0]['expected'] = 'DEAD'
        else:
            changed_manifest[alteration] = 'invalid'
        try:
            validate_contract(changed_manifest)
        except RuntimeError:
            pass
        else:
            raise RuntimeError('contract corruption was accepted: ' + alteration)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=['fetch', 'test'])
    parser.add_argument('--candidate', type=Path, action='append', default=[])
    args = parser.parse_args()
    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    validate_contract(manifest)
    directory = sources(manifest, fetch=args.command == 'fetch')
    if args.command == 'fetch':
        print('Pinned hardware-test sources verified:', len(manifest['sources']))
        return
    candidates = [path.resolve() for path in args.candidate]
    if sorted(path.parent.name for path in candidates) != ['debug', 'release']:
        raise RuntimeError('exactly one debug and one release candidate required')
    report = dict(status='running', manifest_sha256=digest(MANIFEST.read_bytes()), profiles={})
    write_json(OUT / 'results.json', report)
    try:
        with (OUT / 'assemble.log').open('wb') as log:
            subprocess.run([sys.executable, '-B', str(directory / 'qdgbas.py'),
                            *[str(directory / c['file']) for c in manifest['cases']]],
                           stdout=log, stderr=subprocess.STDOUT, check=True, timeout=30)
        reference_runs = {}
        for binary in candidates:
            profile = binary.parent.name
            output = OUT / profile
            output.mkdir(exist_ok=True)
            results = []
            report['profiles'][profile] = dict(binary_sha256=digest(binary.read_bytes()), cases=results)
            for case in manifest['cases']:
                rom = (directory / case['file']).with_suffix('.gbc')
                data = rom.read_bytes()
                verify_rom(case, data)
                image = output / (rom.stem + '.raw')
                command = [str(binary), str(rom), str(manifest['frames']), str(image)]
                run = subprocess.run(command, capture_output=True, check=True, timeout=30)
                pixels = image.read_bytes()
                (output / (rom.stem + '.trace')).write_bytes(run.stdout)
                actual = decode(pixels, data, len(case['expected']))
                if actual != case['expected'] or len(run.stdout.splitlines()) != manifest['frames']:
                    raise RuntimeError(f"{case['file']}: expected {case['expected']}, actual {actual}")
                negative_controls(manifest, case, data, pixels)
                repeat = subprocess.run(command, capture_output=True, check=True, timeout=30)
                artifact = (run.stdout, run.stderr, pixels)
                if artifact != (repeat.stdout, repeat.stderr, image.read_bytes()):
                    raise RuntimeError('nondeterministic hardware test: ' + case['file'])
                if case['file'] in reference_runs and reference_runs[case['file']] != artifact:
                    raise RuntimeError('debug/release artifact mismatch: ' + case['file'])
                reference_runs[case['file']] = artifact
                results.append(dict(file=case['file'], expected=case['expected'], actual=actual, passed=True))
                print('PASS', profile, case['file'], actual, flush=True)
        sources(manifest)
        report['status'] = 'passed'
        print('CGB-C hardware results: 11/11 per profile; corruption/repeat checks PASS', flush=True)
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        report['status'] = 'failed'
        report['error'] = str(error)
        raise
    finally:
        write_json(OUT / 'results.json', report)


if __name__ == '__main__':
    main()
