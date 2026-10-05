# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original fireball function for all rotating firebar definitions."""

import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from koopa_reference import koopa_runtime
from verify_level_lua import lua_string


def firebar_runtime(directory, harness):
    definitions = payload_literals((directory / 'mario_readable.lua').read_text(encoding='utf-8'), 'dq')
    for entity_id in range(34,39):
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id-1].encode('ascii')) + f'\nfunctions[{entity_id}]=fireball\n'
    harness += 'function sin(turns) return -math.sin(turns*2*math.pi) end\n'
    return harness


def generate(directory):
    harness = firebar_runtime(directory, koopa_runtime(directory))
    harness += '''
for id=34,38 do for _,n in ipairs({0,1,3,6,12}) do for direction=0,1 do
 array={} for row=0,13 do array[row]={} end
 entities={} p={hp=1,x=24} puptimer=0 score=0 lives=3 questb=false
 sounds={} tracks={} camx=0 lvltype=4 lvlnum=4 spawnrange=384 gval=.2 fbc=0
 spawn(id,40,64) l.cx=40 l.cy=64 l.n=n l.yv=direction
 print("C,"..table.concat({id,n,direction},","))
 for frame=0,449 do
  tic=frame sounds={} tracks={} update_entities()
  if frame<12 or frame%8==0 or frame==60 or frame==449 then
   local a=entities[1]
   print("F,"..table.concat({frame,string.format("%.8f",a.x),string.format("%.8f",a.y),a.sprt,a.t,a.flags},","))
  end
 end
end end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-firebar-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness,encoding='ascii')
        result = subprocess.run(['lua',str(script)],capture_output=True,text=True,check=True)
    return '# Original Lua rotating firebars; scripted centers/radii; arithmetic/trigonometry use doubles.\n' + result.stdout
