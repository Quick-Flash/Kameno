# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import json
import shutil
import tempfile
import unittest
from pathlib import Path

from restore_payloads import restore


class RestorePayloadTests(unittest.TestCase):
    def test_restored_audio_records_and_object_definitions(self):
        payloads = restore(Path(__file__).parent)
        self.assertEqual(len(payloads['dg'][0]), 500)
        self.assertEqual(len(payloads['tq']), 18)
        self.assertTrue(all(len(value) == 68 for value in payloads['tq']))
        self.assertEqual(len(payloads['d_']), 22)
        self.assertTrue(all(len(value) % 68 == 0 for value in payloads['d_'][::2]))
        self.assertTrue(all(len(value) % 4 == 0 for value in payloads['d_'][1::2]))

    def test_changed_input_fails_before_restoration(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            for name in ('mario_readable.lua', 'smbp8.p8', 'PAYLOAD_RESTORATIONS.json'):
                shutil.copyfile(Path(__file__).parent / name, directory / name)
            path = directory / 'mario_readable.lua'
            path.write_bytes(path.read_bytes() + b'\n')
            with self.assertRaisesRegex(ValueError, 'Restoration input changed'):
                restore(directory)

    def test_bad_correction_fails_instead_of_using_reference_silently(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            for name in ('mario_readable.lua', 'smbp8.p8', 'PAYLOAD_RESTORATIONS.json'):
                shutil.copyfile(Path(__file__).parent / name, directory / name)
            path = directory / 'PAYLOAD_RESTORATIONS.json'
            manifest = json.loads(path.read_text())
            manifest['corrections'][0]['edits'][0]['restored_hex'] = 'ff'
            path.write_text(json.dumps(manifest))
            with self.assertRaisesRegex(ValueError, 'Undocumented payload discrepancy'):
                restore(directory)


if __name__ == '__main__':
    unittest.main()
