# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Audit source literals without decoding P8 bytes or modifying assets."""

import hashlib
import json
import re
from pathlib import Path

from source_bytes import decode_literal, repair_mojibake


def literals(source):
    """Return quoted literals with offsets; preserve escapes and whitespace."""
    result = []
    i = 0
    while i < len(source):
        if source.startswith("--", i):
            if source.startswith("--[[", i):
                end = source.find("]]", i + 4)
                if end < 0:
                    raise ValueError("Unterminated block comment")
                i = end + 2
            else:
                end = source.find("\n", i)
                i = len(source) if end < 0 else end + 1
        elif source[i] in "\"'":
            start, quote = i, source[i]
            i += 1
            while i < len(source):
                if source[i] == "\\":
                    i += 2
                elif source[i] == quote:
                    result.append((start, source[start + 1:i]))
                    i += 1
                    break
                else:
                    i += 1
            else:
                raise ValueError(f"Unterminated string at {start}")
        elif source.startswith("[[", i):
            raise ValueError("Long string requires explicit audit support")
        else:
            i += 1
    return result


def encoding_candidate(value):
    """Try observed encoding repair for comparison only, never asset output."""
    try:
        return repair_mojibake(value)
    except (UnicodeEncodeError, UnicodeDecodeError):
        return value


def payload_literals(source, name):
    """Find literal/table assignment without treating fields as payloads."""
    strings = literals(source)
    spans = {offset: offset + len(value) + 2 for offset, value in strings}
    candidates = re.finditer(r"(?<![\w.])" + re.escape(name) + r"\s*=\s*(?=[\"'{]|split[\"'])", source)
    match = next((m for m in candidates if not any(start <= m.start() < end for start, end in spans.items())), None)
    if match is None:
        raise ValueError(f"Missing payload {name}")
    start = match.end()
    if source[start] != '{':
        return [next(value for offset, value in strings if offset >= start)]
    depth, i = 1, start + 1
    while depth and i < len(source):
        if i in spans:
            i = spans[i]
            continue
        if source.startswith('--', i):
            end = source.find('\n', i)
            i = len(source) if end < 0 else end + 1
            continue
        depth += (source[i] == '{') - (source[i] == '}')
        i += 1
    if depth:
        raise ValueError(f"Unterminated table {name}")
    return [value for offset, value in strings if start < offset < i]


def inventory(path):
    raw = path.read_bytes()
    source = raw.decode("utf-8")
    payloads = {name: payload_literals(source, name) for name in ("dg", "dx", "dq", "id", "d_", "tq")}
    return {
        "file": path.name,
        "sha256": hashlib.sha256(raw).hexdigest(),
        "bytes": len(raw),
        "functions": re.findall(r"\bfunction\s+([a-z_][a-z_0-9]*)\s*\(", source),
        "literal_count": len(literals(source)),
    }, payloads


def audit(directory):
    readable, source_payloads = inventory(directory / "mario_readable.lua")
    generated, cart_payloads = inventory(directory / "mario.p8")
    named_path = directory / 'smbp8.p8'
    named_source = named_path.read_text(encoding='utf-8')
    comparisons = {}
    for name, source in source_payloads.items():
        cart = cart_payloads[name]
        repaired = [encoding_candidate(value) for value in source]
        mismatches = []
        for index in range(max(len(source), len(cart))):
            left = repaired[index] if index < len(repaired) else None
            right = cart[index] if index < len(cart) else None
            if left != right:
                first = None
                if left is not None and right is not None:
                    first = next((i for i, pair in enumerate(zip(left, right)) if pair[0] != pair[1]), min(len(left), len(right)))
                mismatches.append({"literal_index": index, "source_characters": len(left) if left is not None else None, "generated_characters": len(right) if right is not None else None, "first_difference": first})
        comparisons[name] = {
            "source_literals": len(source),
            "generated_literals": len(cart),
            "exact_match": source == cart,
            "match_after_encoding_candidate": repaired == cart,
            "mismatches": mismatches,
        }
        aliases = {'dg': 'def_str', 'dx': 'loc_tbl', 'id': 'entity_obs', 'd_': 'tracks', 'tq': 'soundfx'}
        if name in aliases:
            named = [decode_literal(value) for value in payload_literals(named_source, aliases[name])]
            source_bytes = [decode_literal(value) for value in repaired]
            generated_bytes = [decode_literal(value) for value in cart]
            comparisons[name]['decoded_comparison'] = {
                'source_sizes': list(map(len, source_bytes)),
                'generated_sizes': list(map(len, generated_bytes)),
                'named_sizes': list(map(len, named)),
                'source_matches_named': source_bytes == named,
                'generated_matches_named': generated_bytes == named,
                'named_sha256': [hashlib.sha256(value).hexdigest() for value in named],
            }
    return {"inputs": [readable, generated], "payloads": comparisons,
            'named_cart': {'file': named_path.name, 'sha256': hashlib.sha256(named_path.read_bytes()).hexdigest()},
            "limitation": "Source repair is comparison only. Decoded differences remain; no pipeline equivalence or gameplay parity established."}


if __name__ == "__main__":
    print(json.dumps(audit(Path(__file__).parent), indent=2))
