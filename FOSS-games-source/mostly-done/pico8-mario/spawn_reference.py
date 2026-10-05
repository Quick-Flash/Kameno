# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua spawn scheduling; actor creation recorded before spawn gates.

Camera sweeps probe both sides of integer boundaries and repeat positions.
Spawn rejection gates belong to actor creation, not this scheduler.
"""

import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from verify_level_lua import lua_string
from source_bytes import decode_literal


def generate(directory, decoder, backgrounds):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    patterns = decode_literal(payload_literals(source, 'entity_obs')[0])
    harness = '''
unpack=table.unpack
function split(s)
 local result={}
 for part in (s..","):gmatch("(.-),") do result[#result+1]=tonumber(part) or part end
 return result
end
local comma_split=split
function split(s,sep)
 if not sep then return comma_split(s) end
 local result={}
 for part in (s..sep):gmatch("(.-)"..sep) do result[#result+1]=part end
 return result
end
function ord(s,i,n) return string.byte(s,i,i+(n or 1)-1) end
function spawn(id,x,y)
 events[#events+1]={id,x,y,_cx,_cy,_xv,_yv,inum}
end
'''
    harness += 'entity_obs=' + lua_string(patterns) + '\n'
    harness += function(source, 'spawn_entities', 'spawn')
    for level in range(1, 39):
        rows, bg = decoder.decode(backgrounds[level - 1], repeat=8)
        _, fg = decoder.decode(level, rows=rows)
        points = bg['spawns'] + fg['spawns']
        harness += f'lvltype={fg["type"]} spawnpoints={{}}\n'
        for point in points:
            harness += 'spawnpoints[#spawnpoints+1]={' + ','.join(
                f'{key}={value}' for key, value in {
                    'entnum': point['pattern'], 'x': point['x'], 'y': point['y'],
                    'xv': point['xv'], 'yv': point['yv'], 'ents': 0}.items()) + '}\n'
        harness += f'''
for step=0,1448 do
 if step<2 or step>1444 then camx=0 else
  local k=step-2 camx=(k//3)*8+(k%3-1)/65536
 end
 events={{}} spawn_entities()
 if #events>0 then
  print("F,{level},"..step..","..#events)
  for _,event in ipairs(events) do print("A,"..table.concat(event,",")) end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-spawns-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua ordered spawn attempts; 38 maps, fixed-bit camera boundaries.\n' + result.stdout
