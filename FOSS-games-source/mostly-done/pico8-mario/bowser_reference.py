# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Bowser/projectile functions with reproducible PICO-8 RNG state."""

import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from verify_level_lua import lua_string


def bowser_runtime(directory, harness):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    definitions = payload_literals((directory / 'mario_readable.lua').read_text(encoding='utf-8'), 'dq')
    for name, following in [('hammer', 'fireball'), ('firebreath', 'bowser'), ('bowser', 'block'), ('_rndtimer', '_rndspawn')]:
        # _rndtimer precedes _rndspawn only in development source; use next original function.
        if name == '_rndtimer':
            following = re.search(r'\nfunction (\w+)\(', source[source.index('function _rndtimer(')+1:]).group(1)
        harness += re.sub(r"\b([a-z_][\w.]*)\*=([^\n]+)", r"\1=\1*(\2)", function(source, name, following))
    harness = harness.replace("rnd()<1/avgframes", "rnd()<math.floor(65536/avgframes)/65536")
    for entity_id, name in [(31, 'hammer'), (39, 'firebreath'), (40, 'bowser')]:
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id-1].encode('ascii')) + f'\nfunctions[{entity_id}]={name}\n'
    harness += '''
function reset_rng() rng_lo=0 rng_hi=1 end
function rnd(maximum)
 local rotated=((rng_hi<<16)|(rng_hi>>16)) & 0xffffffff
 rng_hi=(rotated+rng_lo) & 0xffffffff
 rng_lo=(rng_lo+rng_hi) & 0xffffffff
 return (rng_hi % math.floor((maximum or 1)*65536))/65536
end
reset_rng()
'''
    return harness


def generate(directory, decoder):
    from world_reference import world_runtime
    harness = world_runtime(directory, decoder)
    harness += '''
for case=0,8 do
 array={} for row=0,13 do array[row]={} end
 for x=0,100 do array[8][x]=1 end
 entities={} p={hp=1,x=case==1 and 90 or 24,y=case==2 and 44 or 55}
 puptimer=0 score=0 lives=3 questb=false frobs=0 dead=nil pit=nil sounds={} tracks={} stopped=false
 camx=0 lvltype=4 lvlnum=case>=3 and 24 or 4 spawnrange=384 gval=.2 fbc=0
 hitaxe=nil trtimer=0 reset_rng()
 if case==6 then spawn(39,70,55, -.75,.5)
 elseif case==7 then spawn(31,70,55,-.75)
 else spawn(40,70,56.5) l.cx=70 end
 print("C,"..case)
 for frame=0,899 do
  if case==4 and frame==20 then hitaxe=1 trtimer=900 end
  if case==5 and frame==20 then entities[1].hp=0 end
  if case==8 and frame>=10 and frame<=50 and frame%10==0 then
   local boss=entities[1] spawn(33,boss.x,boss.y,0,0) l.g=0
  end
  tic=frame sounds={} tracks={} update_entities()
  print("F,"..frame..","..#entities..","..score..","..rng_lo..","..rng_hi)
  for _,a in ipairs(entities) do
   print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags,a.hp or 0,a.t2 or 0,a.t3 or 0,tonum(a.xflip or false),tonum(a.yflip or false)},","))
  end
  for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  if trtimer>0 then trtimer=trtimer-1 end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-bowser-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness,encoding='ascii')
        result = subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua Bowser/projectiles; explicit RNG lo=0 hi=1, not a claim about PICO-8 default seeding; quantized world harness.\n'+result.stdout
