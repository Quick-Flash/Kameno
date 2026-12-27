#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Run public feature tests relevant to Mario/Pokemon/Zelda GB/GBC support.

No commercial ROMs required. A pass is feature evidence, not game certification.
This strict diagnostic exits 1 while any selected upstream expectation fails.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import sys
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / 'gb-public-coverage.json'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=['build', 'fetch', 'run'])
    parser.add_argument('--candidate', type=Path, action='append', default=[])
    parser.add_argument('--out', type=Path, default=HERE.parent.parent.parent / 'target/emulators/gb-public-coverage.json')
    args = parser.parse_args()
    if args.command == 'run':
        # A failed preflight/interrupted run must not leave an older green report.
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(dict(schema=1, status='incomplete',
                                          game_compatibility_proven=False)) + '\n')
    if args.command == 'build':
        root = HERE.parent.parent.parent
        env = os.environ.copy()
        # Host core uses unwinding; workspace firmware uses immediate-abort.
        env['CARGO_PROFILE_RELEASE_PANIC'] = 'abort'
        for profile in ['debug', 'release']:
            command = ['cargo', 'build', '--locked', '--offline', '--manifest-path',
                       str(root / 'firmware/emulators/gb/Cargo.toml'), '--target-dir',
                       str(root / 'target/emulators/gb-rust'), '--bin', 'gb_reference']
            if profile == 'release':
                command.append('--release')
            subprocess.run(command, cwd=root, env=env, check=True)
        return
    spec = importlib.util.spec_from_file_location('gb_hwsuites', HERE / 'gb-hwsuites.py')
    hw = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(hw)
    manifest = json.loads(MANIFEST.read_text())
    if (manifest['schema'], manifest['release'], manifest['archive_sha256']) != (1, hw.RELEASE, hw.SHA256):
        parser.error('manifest/cache contract mismatch')
    if args.command == 'fetch':
        hw.fetch()
    elif not args.candidate:
        parser.error('run requires --candidate')
    cases = manifest['cases']
    if not cases:
        parser.error('empty coverage manifest')
    identities = [(c['rom'], c['model']) for c in cases]
    if len(set(identities)) != len(identities):
        parser.error('duplicate coverage case')
    for case in cases:
        budget = 1200 if case['protocol'] == 'status' else hw.GAMBATTE_FRAMES if case['protocol'] == 'hex' else hw.REGISTER_FRAMES
        if case['frames'] != budget:
            parser.error('runner frame budget changed: ' + case['rom'])
        path = hw.SUITES / case['rom']
        if not path.is_file() or digest(path) != case['sha256']:
            parser.error('missing/mismatched public ROM; run fetch: ' + case['rom'])
    if args.command == 'fetch':
        print(f'{len(cases)} pinned public ROMs verified')
        return
    binaries = [p.resolve() for p in args.candidate]
    for binary in binaries:
        if not binary.is_file():
            parser.error('candidate missing: ' + str(binary))
    report = dict(schema=1, manifest_sha256=digest(MANIFEST),
                  archive_sha256=hw.SHA256, game_compatibility_proven=False,
                  uncovered=['MBC3/RTC public ROMs need input/screenshot automation',
                             'joypad gameplay input', 'serial-link trading/battling',
                             'offline RTC advancement', 'device storage and RP2350 execution'],
                  candidates=[])
    failures = 0
    with tempfile.TemporaryDirectory(prefix='gb-public-') as scratch:
        for binary in binaries:
            def run(case):
                outcome = hw.run_case(binary, (case['suite'], hw.SUITES / case['rom'],
                    case['model'], case['protocol'], case['expected']), scratch)
                return dict(case, result=outcome)
            with concurrent.futures.ThreadPoolExecutor(max_workers=min(8, os.cpu_count() or 1)) as pool:
                results = list(pool.map(run, cases))
            table = collections.defaultdict(lambda: [0, 0])
            for result in results:
                table[result['group']][0] += result['result'] == 'pass'
                table[result['group']][1] += 1
            passed = sum(r['result'] == 'pass' for r in results)
            failures += len(results) - passed
            report['candidates'].append(dict(binary=str(binary), binary_sha256=digest(binary),
                                            passed=passed, total=len(results), results=results))
            print(binary, flush=True)
            for group, (count, total) in sorted(table.items()):
                print(f'  {group:22} {count}/{total}', flush=True)
            print(f'  total                  {passed}/{len(results)}', flush=True)
    report['status'] = 'failed' if failures else 'passed'
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(report, indent=2) + '\n')
    print('Report:', args.out, flush=True)
    print('Model labels describe upstream expectations; core does not select silicon revisions.', flush=True)
    sys.exit(1 if failures else 0)


if __name__ == '__main__':
    main()
