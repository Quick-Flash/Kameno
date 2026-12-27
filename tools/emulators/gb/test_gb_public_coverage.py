#!/usr/bin/env python3
# This Source Code Form is subject to the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Exercise public coverage gate's input checks and failure exit status."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class CoverageGate(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix='gb-coverage-gate-')
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        shutil.copyfile(Path(__file__).with_name('gb-public-coverage.py'), self.root / 'gb-public-coverage.py')
        (self.root / 'roms').mkdir()
        (self.root / 'roms/test.gb').write_bytes(b'public test ROM')
        (self.root / 'candidate').write_text('pass')
        # Stub execution only: these tests validate gate mechanics, not emulation.
        (self.root / 'gb-hwsuites.py').write_text('''from pathlib import Path
RELEASE = 'v7.0'
SHA256 = 'a' * 64
REGISTER_FRAMES = 600
GAMBATTE_FRAMES = 15
SUITES = Path(__file__).parent / 'roms'
def run_case(binary, case, scratch):
    return binary.read_text()
''')
        self.manifest = dict(schema=1, release='v7.0', archive_sha256='a' * 64,
            cases=[dict(group='timer', suite='mooneye', rom='test.gb', model='DMG',
                        protocol='fib', expected=None, frames=600,
                        sha256=hashlib.sha256(b'public test ROM').hexdigest())])

    def run_gate(self):
        (self.root / 'gb-public-coverage.json').write_text(json.dumps(self.manifest))
        return subprocess.run([sys.executable, '-B', str(self.root / 'gb-public-coverage.py'),
            'run', '--candidate', str(self.root / 'candidate'), '--out', str(self.root / 'report.json')],
            capture_output=True, text=True, timeout=20)

    def test_pass_report(self):
        self.assertEqual(self.run_gate().returncode, 0)
        report = json.loads((self.root / 'report.json').read_text())
        self.assertEqual(report['status'], 'passed')
        self.assertEqual(report['candidates'][0]['passed'], 1)
        self.assertFalse(report['game_compatibility_proven'])

    def test_failed_expectation_exits_nonzero(self):
        (self.root / 'candidate').write_text('fail')
        self.assertEqual(self.run_gate().returncode, 1)
        self.assertEqual(json.loads((self.root / 'report.json').read_text())['status'], 'failed')

    def test_corrupt_rom_rejected(self):
        (self.root / 'roms/test.gb').write_bytes(b'changed')
        self.assertEqual(self.run_gate().returncode, 2)

    def test_failed_preflight_replaces_stale_success(self):
        self.assertEqual(self.run_gate().returncode, 0)
        (self.root / 'roms/test.gb').write_bytes(b'changed')
        self.assertEqual(self.run_gate().returncode, 2)
        self.assertEqual(json.loads((self.root / 'report.json').read_text())['status'], 'incomplete')

    def test_missing_rom_rejected(self):
        (self.root / 'roms/test.gb').unlink()
        self.assertEqual(self.run_gate().returncode, 2)

    def test_empty_manifest_rejected(self):
        self.manifest['cases'] = []
        self.assertEqual(self.run_gate().returncode, 2)

    def test_duplicate_case_rejected(self):
        self.manifest['cases'] *= 2
        self.assertEqual(self.run_gate().returncode, 2)

    def test_frame_budget_change_rejected(self):
        self.manifest['cases'][0]['frames'] = 1
        self.assertEqual(self.run_gate().returncode, 2)

    def test_archive_contract_change_rejected(self):
        self.manifest['archive_sha256'] = 'b' * 64
        self.assertEqual(self.run_gate().returncode, 2)


if __name__ == '__main__':
    unittest.main()
