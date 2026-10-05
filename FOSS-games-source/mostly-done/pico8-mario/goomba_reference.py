# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua Goomba movement, avoidance, block/fireball defeat and rendering.

Scripted actors isolate this phase from player damage and live spawning.
Host arithmetic uses doubles; audio calls recorded without playback.
"""

import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from powerup_reference import runtime
from verify_level_lua import lua_string


def generate(directory):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    if 'ny"04?9,>26=,@doi,efgg,@doi"o.xflip=_("0,1",8)*o.dx~=0' not in primary:
        raise ValueError('Development Goomba routine changed')
    harness = runtime(directory)
    for name, following in [('goomba', 'shell'), ('_lvlcol', '_rndspawn'),
                            ('_defeat_enemy', '_walk_anim')]:
        harness += function(source, name, following)
    definition = payload_literals(primary, 'dq')[1]
    harness += 'definitions[2]=' + lua_string(definition.encode('ascii')) + '\nfunctions[2]=goomba\n'
    harness += '''
function seed_goomba(x,y,dx)
 spawn(2,x,y) l.dx=dx or -.25
end
for case=0,25 do
 array={} for row=0,13 do array[row]={} end
 if case~=14 then for column=0,479 do array[12][column]=2 end end
 entities={} p={hp=1} puptimer=0 score=0 lives=3
 sounds={} tracks={} camx=0 lvltype=case<12 and case+1 or (case==22 and 10 or 1)
 lvlnum=1 spawnrange=lvltype==4 and 384 or 136 gval=.2 fbc=0
 if case==20 then spawn(33,72,88,0,0) end
 if case==21 or case==22 then spawn(16,72,100) l.v1=6 l.v2=6 end
 seed_goomba(72,case<12 and 60 or 92.5)
 if case==12 or case==13 then
  for row=0,11 do array[row][case==12 and 10 or 8]=2 end
  l.x=76 l.y=80 l.dx=case==12 and .25 or -.25
 elseif case>=15 and case<=18 then
  l.dx=(case==16 and -.25 or .25)
  seed_goomba(case>=17 and 79-(case==18 and 1/65536 or 0) or 78,92.5,case==16 and .25 or -.25)
 elseif case==23 then l.dx=-.4
 elseif case==24 then l.x=224 l.y=40
 elseif case==25 then
  -- Goomba updates before projectile, then defeat mutates its moved state.
  spawn(33,72,88,0,0)
 end
 for frame=0,159 do
  tic=frame sounds={} tracks={}
  if case==19 and frame==4 then puptimer=60 end
  if case==21 or case==22 then
   -- Bump originally hides terrain; avoid restoring floor during test.
   array[12][9]=0
  end
  update_entities()
  if frame<12 or frame==15 or frame==24 or frame==47 or frame==48 or frame==63 or frame==64 or frame==98 or frame==99 or frame==119 or frame==159 then
   print("F,"..case..","..frame..","..score..","..#entities)
   for _,a in ipairs(entities) do
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags,tonum(a.xflip or false),tonum(a.yflip or false),a.col},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  end
  if puptimer>0 then puptimer=puptimer-1 end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-goombas-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 572:
        raise ValueError('Unexpected Goomba checkpoint count')
    return '# Host Lua Goomba checkpoints; floating-point arithmetic, scripted actors.\n' + result.stdout
