#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Exact original-C replay plus a separate, explicitly patched timing reference.

No expected Rust snapshots are generated. Original sources, fixtures, goldens
and check.py remain unchanged. C is used only by these host reference builds.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess

import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check

ROOT = check.ROOT
HERE = check.HERE
LEDGER = HERE / 'corrections/gb-timing.json'
SCRATCH = ROOT / 'target/emulators/gb-diagnosis/g2d-acceptance'


def write_json(path, value):
    with path.open('w', encoding='utf-8', newline='') as stream:
        stream.write(json.dumps(value, indent=2) + '\n')


def validate_inputs(ledger):
    if ledger['schema'] != 1 or ledger['profiles'] != ['debug', 'release']:
        raise RuntimeError('unsupported schema or profile membership')
    required_inputs = {
        'tools/emulators/sources.sha256.json', 'tools/emulators/fixtures.json',
        'tools/emulators/reference/walnut/walnut_cgb.h', 'tools/emulators/gb_binary_main.c',
        'tools/emulators/corrections/gb-timing.patch',
    }
    if set(ledger['inputs']) != required_inputs:
        raise RuntimeError('correction input membership changed')
    check.verify_sources()
    for name, expected in ledger['inputs'].items():
        if check.digest((ROOT / name).read_bytes()) != expected:
            raise RuntimeError('correction input identity mismatch: ' + name)
    fixtures = [case for case in json.loads((HERE / 'fixtures.json').read_text()) if case['core'] == 'gb']
    if fixtures != ledger['cases'] or len(fixtures) != 16 or sum(c['required'] for c in fixtures) != 14:
        raise RuntimeError('GB fixture membership or contract changed')
    for case in fixtures:
        if check.digest((check.OUT / 'fixtures' / case['file']).read_bytes()) != case['sha256']:
            raise RuntimeError('fixture identity mismatch: ' + case['id'])
    return fixtures


def validate_profiles(candidates, ledger):
    profiles = [path.parent.name for path in candidates]
    if sorted(profiles) != sorted(ledger['profiles']):
        raise RuntimeError('supply exactly one debug and one release candidate')
    if any(not path.is_file() for path in candidates):
        raise RuntimeError('missing candidate binary')


def build_reference(directory, header=None, sanitize=False):
    entries = check.commands('gb', directory, sanitize=sanitize)
    binary = directory / ('reference.exe' if os.name == 'nt' else 'reference')
    command = entries[0]['arguments'][:-4]
    if header is not None:
        command.insert(1, '-I' + str(header.parent))
    command += ['-Dmain=gb_original_main']
    command += [entry['file'] for entry in entries]
    command += [str(HERE / 'gb_binary_main.c'), '-o', str(binary)]
    write_json(directory / 'command.json', command)
    with (directory / 'build.log').open('w', newline='') as stream:
        subprocess.run(command, cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT, check=True, timeout=180)
    return binary


def corrected_header(directory, ledger):
    directory.mkdir(parents=True, exist_ok=True)
    header = directory / 'walnut_cgb.h'
    # The frozen vendor file has CRLF. Normalize only this derived source copy
    # to the LF patch's explicitly pinned input; leave all frozen bytes intact.
    source = (ROOT / 'tools/emulators/reference/walnut/walnut_cgb.h').read_bytes().replace(b'\r\n', b'\n')
    if check.digest(source) != ledger['patch_input_header_sha256']:
        raise RuntimeError('patch input header identity mismatch')
    header.write_bytes(source)
    # Git applies and verifies every context line; no fuzzy or custom patcher.
    command = ['git', 'apply', '--directory=' + directory.relative_to(ROOT).as_posix(),
               str(HERE / 'corrections/gb-timing.patch')]
    subprocess.run(command, cwd=ROOT, check=True, capture_output=True, timeout=30)
    if check.digest(header.read_bytes()) != ledger['corrected_header_sha256']:
        raise RuntimeError('corrected reference header identity mismatch')
    return header


def capture(binary, case, directory):
    directory.mkdir(parents=True, exist_ok=True)
    image = directory / (case['id'] + '.raw')
    command = [str(binary), str(check.OUT / 'fixtures' / case['file']), str(case['frames']), str(image)]
    result = subprocess.run(command, capture_output=True, check=True, timeout=180)
    output = dict(trace=result.stdout, serial=result.stderr, image=image.read_bytes())
    for key, suffix in [('trace', '.trace'), ('serial', '.serial')]:
        (directory / (case['id'] + suffix)).write_bytes(output[key])
    repeat = subprocess.run(command, capture_output=True, check=True, timeout=180)
    again = dict(trace=repeat.stdout, serial=repeat.stderr, image=image.read_bytes())
    if output != again:
        raise RuntimeError(case['id'] + ': nondeterministic trace, serial or native image')
    return output


def assert_protocol(case, output):
    if len(output['trace'].splitlines()) != case['frames']:
        raise RuntimeError(case['id'] + ': wrong frame count')
    if len(output['image']) != 160 * 144 * 2:
        raise RuntimeError(case['id'] + ': wrong native image length')
    if case['protocol'] == 'gb-serial':
        passed = b'Passed' in output['serial'] and b'Failed' not in output['serial']
    elif case['protocol'] == 'gb-memory':
        passed = b'status=0 ' in output['serial']
    else:
        passed = output['image'] == (HERE / 'expected' / (case['id'] + '.raw')).read_bytes()
        original = (HERE / 'expected' / (case['id'] + '.trace')).read_bytes().splitlines()
        current = output['trace'].splitlines()
        passed = passed and [row.split()[12] for row in current] == [row.split()[12] for row in original]
    if not passed:
        raise RuntimeError(case['id'] + ': original pass protocol or Acid2 frame images failed')


def compare_artifacts(case, reference, candidate):
    assert_protocol(case, reference)
    assert_protocol(case, candidate)
    mismatch = check.difference(reference['trace'], candidate['trace'])
    if mismatch:
        raise RuntimeError(case['id'] + ': ' + mismatch)
    for key in ('serial', 'image'):
        if reference[key] != candidate[key]:
            first = next((i for i, pair in enumerate(zip(reference[key], candidate[key])) if pair[0] != pair[1]),
                         min(len(reference[key]), len(candidate[key])))
            raise RuntimeError(f"{case['id']}: {key} differs at byte {first}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--candidate', type=Path, action='append', required=True)
    parser.add_argument('--sanitize-references', action='store_true', help='fatal ASan/UBSan for both C references')
    args = parser.parse_args()
    candidates = [path.resolve() for path in args.candidate]
    ledger = json.loads(LEDGER.read_text())
    output_root = SCRATCH.with_name(SCRATCH.name + '-san') if args.sanitize_references else SCRATCH
    output_root.mkdir(parents=True, exist_ok=True)
    # Every run starts without a prior success record, even if compilation fails.
    report = dict(status='running', sanitized_references=args.sanitize_references,
                  ledger_sha256=check.digest(LEDGER.read_bytes()),
                  original=[], corrected=[], candidates={})
    report_path = output_root / 'results.json'
    write_json(report_path, report)
    try:
        cases = validate_inputs(ledger)
        validate_profiles(candidates, ledger)
        original_directory = output_root / 'original'
        original = build_reference(original_directory, sanitize=args.sanitize_references)
        for case in cases:
            result = check.check_case(original, case, original_directory)
            if not result['passed']:
                raise RuntimeError(case['id'] + ': original C protocol failed')
            report['original'].append(result)
        print('Original C: 14/14 required + 2/2 optional, frozen replay PASS', flush=True)
        header = corrected_header(output_root / 'corrected', ledger)
        reference_binary = build_reference(header.parent, header, sanitize=args.sanitize_references)
        reference = {}
        for case in cases:
            output = capture(reference_binary, case, header.parent)
            assert_protocol(case, output)
            reference[case['id']] = output
            report['corrected'].append(dict(id=case['id'], trace_sha256=check.digest(output['trace'])))
        for binary in candidates:
            profile = binary.parent.name
            results = []
            report['candidates'][profile] = dict(binary_sha256=check.digest(binary.read_bytes()), cases=results)
            for case in cases:
                actual = capture(binary, case, output_root / profile)
                compare_artifacts(case, reference[case['id']], actual)
                results.append(dict(id=case['id'], required=case['required'], frames=case['frames'],
                                    trace_sha256=check.digest(actual['trace']), passed=True))
                print('PASS', profile, case['id'], flush=True)
        validate_inputs(ledger)
        report['status'] = 'passed'
        print('Corrected exact replay: 16/16 debug + 16/16 release PASS', flush=True)
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        report['status'] = 'failed'
        report['error'] = str(error)
        raise
    finally:
        write_json(report_path, report)
        print('Report:', report_path, flush=True)


if __name__ == '__main__':
    main()
