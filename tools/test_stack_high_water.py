# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import unittest

from stack_high_water import stack_margin


class StackMarginTests(unittest.TestCase):
    def test_margin_stops_at_first_touched_word_not_later_paint(self):
        self.assertEqual(stack_margin(b"\xcc" * 8193 + b"\x00" + b"\xcc" * 6), 8192)

    def test_overflow_into_stack_bottom_has_no_margin(self):
        self.assertEqual(stack_margin(b"\x00" + b"\xcc" * 8191), 0)

    def test_invalid_or_unused_dump_cannot_pass_gate(self):
        for data in (b"", b"\x00" * 3, b"\xcc" * 8192):
            with self.assertRaises(ValueError):
                stack_margin(data)


if __name__ == "__main__":
    unittest.main()
