# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Differential check against named cart's original decoder in host Lua.

Only PICO-8 glyph strings, floor division, and += syntax are converted.
This is not a PICO-8 runtime and does not establish gameplay parity.
"""

import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import literals, payload_literals
from cart_memory import reconstruct
from level_audit import LevelData
from source_bytes import decode_literal
from restore_payloads import restore


def lua_string(data):
    return '"' + ''.join(f'\\{byte:03d}' for byte in data) + '"'


def convert_function(source, name, following):
    source = source[source.index('function ' + name + '('):source.index('function ' + following + '(')]
    strings = literals(source)
    # Protect converted strings from floor-division substitution.
    for index, (offset, value) in reversed(list(enumerate(strings))):
        source = source[:offset] + f'__STRING_{index}__' + source[offset + len(value) + 2:]
    source = source.replace('\\', '//')
    source = re.sub(r'\b([a-z_][a-z_0-9]*(?:\.[a-z_][a-z_0-9]*)*)\+=([^\n]+)', r'\1=\1+\2', source)
    for index, (_, value) in enumerate(strings):
        source = source.replace(f'__STRING_{index}__', lua_string(decode_literal(value)))
    return source


def verify(directory):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    assets, report = reconstruct(directory)
    restored = restore(directory)
    decoder = LevelData(restored['dg'][0], [int(value) for value in restored['dx'][0].split(b',')], assets, report)
    background_start = source.index('bgnum=ord(')
    backgrounds = decode_literal(next(value for offset, value in literals(source) if offset > background_start))
    expected = []
    requests = []
    # Foreground-only records, then complete background/foreground composition.
    for level in range(1, 44):
        rows, result = decoder.decode(level)
        expected.append((rows, result['spawns']))
        requests.append(f'array={{}} for row=0,13 do array[row]={{}} end spawnpoints={{}} build_level({level},0) emit()')
    for level in range(1, 39):
        rows, bg = decoder.decode(backgrounds[level - 1], repeat=8)
        rows, result = decoder.decode(level, rows=rows)
        expected.append((rows, bg['spawns'] + result['spawns']))
        requests.append(f'array={{}} spawnpoints={{}} build_level({backgrounds[level - 1]},8) build_level({level},0) emit()')
    harness = '''
function add(t,v) table.insert(t,v) end
function ord(s,i,n) return string.byte(s,i or 1,(i or 1)+(n or 1)-1) end
function split(s)
 local t={} for v in string.gmatch(s,"[^,]+") do add(t,tonumber(v) or v) end return t
end
function max(a,b) return math.max(a,b) end
unpack=table.unpack
questb=false
function emit()
 print("BEGIN")
 for row=0,13 do
  local keys={} for column in pairs(array[row]) do add(keys,column) end table.sort(keys)
  for _,column in ipairs(keys) do print(string.format("T %d %d %d",row,column,array[row][column]*16)) end
 end
 for _,v in ipairs(spawnpoints) do
  print(string.format("S %d %d %d %d %d",v.entnum,v.x,v.y,v.xv,v.yv))
 end
 print("END")
end
'''
    harness += 'map_tbl={' + ','.join(map(str, decoder.nibbles)) + '}\n'
    # Reference consumes independently decoded named payloads, not restored bytes.
    harness += 'loc_tbl={' + payload_literals(source, 'loc_tbl')[0] + '}\n'
    harness += 'def_str=' + lua_string(decode_literal(payload_literals(source, 'def_str')[0])) + '\n'
    harness += 'tile_data=' + lua_string(decoder.tiles) + '\n'
    harness += 'flag_data=' + lua_string(decoder.flags) + '\n'
    harness += f'''function mget(x,y)
 if x<0 or x>={decoder.map_width} or y<0 or y>={decoder.map_height} then error("Map lookup outside decoded data") end
 return string.byte(tile_data,y*{decoder.map_width}+x+1)
end
function fget(tile) return string.byte(flag_data,tile+1) end
'''
    harness += convert_function(source, 'build_level', 'map_array')
    harness += convert_function(source, 'create_spawnpoint', 'spawn_entities')
    harness += '\n'.join(requests)
    with tempfile.TemporaryDirectory(prefix='supren-mario-lua-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], check=True, capture_output=True, text=True)
    actual = []
    rows, spawns = None, None
    for line in result.stdout.splitlines():
        if line == 'BEGIN':
            rows, spawns = [{} for _ in range(14)], []
        elif line == 'END':
            actual.append((rows, spawns))
        elif line.startswith('T '):
            row, column, value = map(int, line[2:].split())
            rows[row][column] = value
        elif line.startswith('S '):
            pattern, x, y, xv, yv = map(int, line[2:].split())
            spawns.append(dict(pattern=pattern, x=x, y=y, xv=xv, yv=yv))
        else:
            raise ValueError(f'Unexpected Lua output: {line}')
    if len(actual) != len(expected):
        raise ValueError('Lua reference case count mismatch')
    for index, (left, right) in enumerate(zip(expected, actual)):
        if left != right:
            raise ValueError(f'Lua/Python decoder mismatch in case {index + 1}')
    return len(expected)


if __name__ == '__main__':
    cases = verify(Path(__file__).parent)
    print(f'{cases} cases match original named-source Lua decoder, including tile metadata and ordered spawn points.')
