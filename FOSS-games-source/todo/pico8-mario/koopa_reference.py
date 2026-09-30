# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua ground Koopa movement, shell collisions and revival."""

import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from powerup_reference import runtime
from verify_level_lua import lua_string


def koopa_runtime(directory):
    return add_koopa_functions(directory, runtime(directory))


def add_koopa_functions(directory, harness):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    if 'o.t==420' not in primary or '"91:75,92:76","93","77,93"' not in primary:
        raise ValueError('Development shell routine changed')
    for name, following in [('goomba', 'shell'), ('shell', 'spiny'), ('piranha', 'platform'),
                            ('_lvlcol', '_rndspawn'), ('_defeat_enemy', '_walk_anim'),
                            ('_walk_anim', '_usepipes'), ('_pseek', '_turn'),
                            ('_kill_player', '_defeat_enemy')]:
        harness += re.sub(r"\b([a-z_][\w.]*)\*=([^\n]+)", r"\1=\1*(\2)", function(source, name, following))
    definitions = payload_literals(primary, 'dq')
    for entity_id, name in [(2, 'goomba'), *[(n, 'shell') for n in range(3, 9)], (12, 'piranha')]:
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id - 1].encode('ascii')) + f'\nfunctions[{entity_id}]={name}\n'
    # Scripted spawns reproduce original flag-32 velocity scaling.
    harness += "local rawspawn=spawn\nfunction spawn(id,x,y,dx,dy) rawspawn(id,x,y,dx,dy) if id>=2 and id<=8 then l.dx=l.dx*.25 end if id>=3 and id<=8 then l.chain=0 end end\n"
    harness += "function cos(turns) return math.cos(turns*2*math.pi) end\n"
    return harness


def generate(directory):
    harness = koopa_runtime(directory)
    harness += '''
for case=0,27 do
 array={} for row=0,13 do array[row]={} end
 if case~=14 then for column=0,479 do array[12][column]=2 end end
 entities={} p={hp=1,x=case==16 and 120 or 24} puptimer=0 score=0 lives=3 questb=case==17
 sounds={} tracks={} camx=0 lvltype=case<12 and case+1 or (case==24 and 10 or 1)
 lvlnum=1 spawnrange=lvltype==4 and 384 or 136 gval=.2 fbc=0
 if case==22 then spawn(33,72,88,0,0) end
 if case==23 or case==24 then spawn(16,72,100) l.v1=6 l.v2=6 end
 spawn(3,72,case<12 and 60 or 92.5)
 if case==12 or case==13 or case==26 or case==27 then
  for row=0,11 do array[row][(case==12 or case==26) and 10 or 8]=2 end
  l.x=76 l.y=80 l.dx=case==12 and .25 or (case==13 and -.25 or (case==26 and 2 or -2))
 elseif case>=15 and case<=17 then l.dx=0
 elseif case==18 then l.dx=2 spawn(2,80,92.5)
 elseif case==19 then l.dx=2 spawn(3,80,92.5)
 elseif case==20 then l.dx=.25 spawn(2,78,92.5)
 elseif case==21 then l.x=224 l.y=40
 elseif case==25 then spawn(33,72,88,0,0)
 end
 for frame=0,449 do
  tic=frame sounds={} tracks={}
  if case==23 or case==24 then array[12][9]=0 end
  update_entities()
  if frame<12 or frame==15 or frame==24 or frame==47 or frame==48 or frame==63
   or frame==64 or frame==98 or frame==99 or frame==119 or frame==159
   or frame==359 or frame==360 or frame==419 or frame==420 or frame==421 or frame==449 then
   print("F,"..case..","..frame..","..score..","..lives..","..#entities)
   for _,a in ipairs(entities) do
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags,tonum(a.xflip or false),tonum(a.yflip or false),a.col,a.chain or 0},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-koopas-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 784:
        raise ValueError('Unexpected Koopa checkpoint count')
    return '# Host Lua Koopa checkpoints; floating-point arithmetic, scripted actors.\n' + result.stdout
