# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

import unittest
from pathlib import Path

from audit_source import audit, literals, payload_literals
from source_bytes import decode_literal, repair_mojibake


class SourceBytesTests(unittest.TestCase):
    def test_escaped_quotes_comments_and_payload_whitespace(self):
        source = '-- "ignored"\nx="a\\\"b  c" y=\'d\''
        self.assertEqual([v for _, v in literals(source)], ['a\\"b  c', 'd'])
        self.assertEqual(decode_literal('a  b\tc'), b'a  b\tc')

    def test_glyphs_and_variation_selectors_are_single_bytes(self):
        self.assertEqual(decode_literal('ᵉ¹…オ⬇️🅾️'), bytes([14, 1, 144, 208, 131, 142]))

    def test_decimal_escape_consumes_at_most_three_digits(self):
        self.assertEqual(decode_literal(r'\0002\255\0\n\\'), b'\0' + b'2\xff\0\n\\')

    def test_invalid_payload_fails(self):
        for value in ('\\', r'\256', r'\q', '☃'):
            with self.subTest(value=value), self.assertRaises(ValueError):
                decode_literal(value)
        with self.assertRaises(ValueError):
            literals('x="unterminated')

    def test_mixed_encoding_repair_does_not_change_spaces(self):
        self.assertEqual(repair_mojibake('â€¦ã\x81\x82  '), '…あ  ')

    def test_payload_lookup_ignores_fields_strings_and_braces_in_strings(self):
        source = 'o.id=1 x="id=\\\"wrong\\\"" id={"}","x=y",{ "nested" }} next="excluded"'
        self.assertEqual(payload_literals(source, 'id'), ['}', 'x=y', 'nested'])

    def test_checked_in_sources_expose_damaged_audio(self):
        report = audit(Path(__file__).parent)
        self.assertTrue(report['payloads']['dx']['exact_match'])
        self.assertTrue(report['payloads']['dq']['exact_match'])
        self.assertTrue(report['payloads']['id']['decoded_comparison']['source_matches_named'])
        sfx = report['payloads']['tq']['decoded_comparison']
        self.assertEqual(sfx['named_sizes'], [68] * 18)
        self.assertEqual(sfx['source_sizes'][9], 74)
        self.assertEqual(sfx['source_sizes'][16:], [83, 83])
        self.assertFalse(sfx['source_matches_named'])


if __name__ == '__main__':
    unittest.main()
