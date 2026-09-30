# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua pipe plants: proximity, cycle, clamps, pause and defeat."""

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
    if '"144:128,144:206",12' not in primary or 'o.t==120' not in primary:
        raise ValueError('Development piranha routine changed')
    harness = runtime(directory)
    # Water defeat accumulates .2*.2 until a floor-division branch. Ordinary
    # doubles cross that branch one frame early. Quantize this source multiply
    # to PICO-8 16.16 while retaining original gravity/function/update bodies.
    harness = harness.replace('gval*e.g', 'qmul(gval,e.g)')
    harness += "function qmul(a,b) return ((math.floor(a*65536+.5)*math.floor(b*65536+.5))//65536)/65536 end\n"

    for name, following in [('piranha', 'platform'), ('_lvlcol', '_rndspawn'),
                            ('_defeat_enemy', '_walk_anim')]:
        harness += function(source, name, following)
    harness += 'definitions[12]=' + lua_string(payload_literals(primary, 'dq')[11].encode('ascii')) + '\nfunctions[12]=piranha\n'
    harness += '''
for case=0,20 do
 array={} for row=0,13 do array[row]={} end
 entities={} p={hp=1,x=24} puptimer=0 score=0 lives=3
 sounds={} tracks={} camx=0 lvltype=case>=1 and case<=12 and case or (case==19 and 10 or 1)
 lvlnum=case==0 and 1 or 2 spawnrange=lvltype==4 and 384 or 136 gval=.2 fbc=0
 if case==18 or case==19 then spawn(33,72,80,0,0) end
 if case==20 then spawn(16,72,84) l.v1=0 l.v2=0 end
 spawn(12,72,80) l.cy=80
 if case==13 then p.x=59 elseif case==14 then p.x=59-1/65536
 elseif case==15 then l.y=110 elseif case==16 then l.y=70 end
 for frame=0,499 do
  tic=frame sounds={} tracks={}
  if case==17 and frame==4 then puptimer=60 end
  update_entities()
  if frame<12 or frame==15 or frame==24 or frame==31 or frame==32 or frame==47
   or frame==63 or frame==64 or frame==119 or frame==120 or frame==121
   or frame==151 or frame==152 or frame==153 or frame==248 or frame==249
   or frame==250 or frame==350 or frame==498 or frame==499 then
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
    with tempfile.TemporaryDirectory(prefix='supren-mario-piranhas-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 651:
        raise ValueError('Unexpected piranha checkpoint count')
    return '# Host Lua piranha checkpoints; source gravity multiply quantized to 16.16; other arithmetic doubles, scripted actors.\n' + result.stdout
