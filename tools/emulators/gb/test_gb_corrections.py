#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Negative controls use immutable old fixtures, never captured Rust output."""
import copy
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
spec = importlib.util.spec_from_file_location('gb_corrections', HERE / 'gb-corrections.py')
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class CorrectionGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ledger = json.loads(gate.LEDGER.read_text(encoding='utf-8'))
        cls.case = next(c for c in cls.ledger['cases'] if c['id'] == 'dmg-acid2')
        cls.original = dict(
            trace=(HERE.parent / 'expected/dmg-acid2.trace').read_bytes(),
            serial=b'', image=(HERE.parent / 'expected/dmg-acid2.raw').read_bytes(),
        )

    def test_unchanged_frozen_artifacts_pass(self):
        gate.compare_artifacts(self.case, self.original, self.original)

    def test_all_trace_fields_are_enforced(self):
        lines = self.original['trace'].splitlines(keepends=True)
        first = lines[0].split()
        self.assertEqual(len(first), 14)
        for field in range(14):
            with self.subTest(field=field):
                changed = list(first)
                changed[field] = b'1' if first[field] == b'0' else b'0'
                actual = dict(self.original, trace=b' '.join(changed) + b'\n' + b''.join(lines[1:]))
                with self.assertRaises(RuntimeError):
                    gate.compare_artifacts(self.case, self.original, actual)

    def test_late_checkpoint_cannot_escape_comparison(self):
        lines = self.original['trace'].splitlines(keepends=True)
        last = lines[-1].split()
        last[2] = b'0000' if last[2] != b'0000' else b'0010'
        actual = dict(self.original, trace=b''.join(lines[:-1]) + b' '.join(last) + b'\n')
        with self.assertRaises(RuntimeError):
            gate.compare_artifacts(self.case, self.original, actual)

    def test_missing_or_extra_frame_rejected(self):
        lines = self.original['trace'].splitlines(keepends=True)
        for trace in (b''.join(lines[:-1]), self.original['trace'] + lines[-1]):
            with self.subTest(length=len(trace)), self.assertRaises(RuntimeError):
                gate.compare_artifacts(self.case, self.original, dict(self.original, trace=trace))

    def test_byte_encoding_changes_rejected(self):
        actual = dict(self.original, trace=self.original['trace'].replace(b'\n', b'\r\n'))
        with self.assertRaises(RuntimeError):
            gate.compare_artifacts(self.case, self.original, actual)

    def test_native_image_and_audio_output_are_enforced(self):
        for key in ('image', 'serial'):
            with self.subTest(key=key):
                value = self.original[key]
                changed = bytes([value[0] ^ 1]) + value[1:] if value else b'\x01'
                with self.assertRaises(RuntimeError):
                    gate.compare_artifacts(self.case, self.original, dict(self.original, **{key: changed}))
        # The PCM hash is additionally covered by trace column 13 above.

    def test_original_input_identities_and_membership_pass(self):
        self.assertEqual(len(gate.validate_inputs(self.ledger)), 16)

    def test_each_pinned_source_identity_is_enforced(self):
        for name in self.ledger['inputs']:
            with self.subTest(name=name):
                altered = copy.deepcopy(self.ledger)
                altered['inputs'][name] = '0' * 64
                with self.assertRaisesRegex(RuntimeError, 'identity mismatch'):
                    gate.validate_inputs(altered)

    def test_missing_source_or_case_rejected(self):
        for field in ('inputs', 'cases'):
            altered = copy.deepcopy(self.ledger)
            if field == 'inputs':
                altered[field].pop(next(iter(altered[field])))
            else:
                altered[field].pop()
            with self.subTest(field=field), self.assertRaisesRegex(RuntimeError, 'membership'):
                gate.validate_inputs(altered)

    def test_case_contract_changes_rejected(self):
        for field, value in [('required', False), ('frames', 1), ('sha256', '0' * 64)]:
            altered = copy.deepcopy(self.ledger)
            altered['cases'][0][field] = value
            with self.subTest(field=field), self.assertRaisesRegex(RuntimeError, 'contract changed'):
                gate.validate_inputs(altered)

    def test_invalid_profile_contract_rejected(self):
        altered = copy.deepcopy(self.ledger)
        altered['profiles'] = ['release']
        with self.assertRaisesRegex(RuntimeError, 'profile membership'):
            gate.validate_inputs(altered)

    def test_wrong_patch_result_or_input_identity_rejected(self):
        gate.SCRATCH.mkdir(parents=True, exist_ok=True)
        for field in ('corrected_header_sha256', 'patch_input_header_sha256'):
            altered = copy.deepcopy(self.ledger)
            altered[field] = '0' * 64
            with tempfile.TemporaryDirectory(dir=gate.SCRATCH) as name:
                with self.subTest(field=field), self.assertRaisesRegex(RuntimeError, 'identity mismatch'):
                    gate.corrected_header(Path(name), altered)

    def test_both_distinct_profiles_required(self):
        gate.SCRATCH.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=gate.SCRATCH) as name:
            root = Path(name)
            debug, release = root / 'debug/runner', root / 'release/runner'
            for path in (debug, release):
                path.parent.mkdir()
                path.write_bytes(b'test binary')
            gate.validate_profiles([debug, release], self.ledger)
            for paths in ([debug], [debug, debug], [release, release], [debug, release, release]):
                with self.subTest(paths=paths), self.assertRaises(RuntimeError):
                    gate.validate_profiles(paths, self.ledger)


if __name__ == '__main__':
    unittest.main()
