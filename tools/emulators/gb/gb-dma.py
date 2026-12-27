#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Check pinned CGB DMA data/register tests; timing coverage remains incomplete.

Fetch cached ROMs first with gb-hwsuites.py fetch. This gate checks hardware
suite expectations, not identity against the inaccurate original emulator.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--candidate', type=Path, action='append', required=True)
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location('gb_hwsuites', HERE / 'gb-hwsuites.py')
    hw = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(hw)
    manifest = json.loads((HERE.parent / 'corrections/gb-dma.json').read_text())
    if (manifest['schema'], manifest['release'], manifest['archive_sha256']) != (1, hw.RELEASE, hw.SHA256):
        sys.exit('DMA manifest/cache contract mismatch')
    cases = manifest['cases']
    for case in cases:
        path = hw.SUITES / case['rom']
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != case['sha256']:
            sys.exit('DMA ROM missing or identity mismatch: ' + str(path))
    failures = 0
    with tempfile.TemporaryDirectory(prefix='gb-dma-') as scratch:
        for binary in args.candidate:
            binary = binary.resolve()
            passed = 0
            for case in cases:
                result = hw.run_case(binary, (case['suite'], hw.SUITES / case['rom'],
                    case['model'], case['protocol'], case['expected']), scratch)
                if result == 'pass':
                    passed += 1
                else:
                    failures += 1
                    print('FAIL', binary, case['rom'], result, flush=True)
            print(f'{binary}: {passed}/{len(cases)} DMA data/register cases', flush=True)
    sys.exit(1 if failures else 0)


if __name__ == '__main__':
    main()
