# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original shell function for red, flying, hopping and Buzzy definitions."""

import subprocess
import tempfile
from pathlib import Path

from koopa_reference import koopa_runtime


def generate(directory):
    harness = koopa_runtime(directory)
    harness += '''
for id=4,8 do for case=0,7 do
 array={} for row=0,13 do array[row]={} end
 for column=0,479 do if case~=2 or column<9 then array[12][column]=2 end end
 if case==3 or case==4 then for row=0,11 do array[row][case==3 and 10 or 8]=2 end end
 entities={} p={hp=1,x=24} puptimer=0 score=0 lives=3 questb=case==7
 sounds={} tracks={} camx=0 lvltype=case==1 and 2 or 1 lvlnum=1 spawnrange=136 gval=.2 fbc=0
 spawn(id,72,case==0 and 60 or 92.5)
 if case==3 or case==4 then l.x=76 l.y=80 l.dx=case==3 and 2 or -2
 elseif case==5 or case==7 then l.dx=0 l.bdy=nil
 elseif case==6 then l.dx=.25 spawn(2,78,92.5)
 end
 for frame=0,449 do
  tic=frame sounds={} tracks={}
  update_entities()
  if frame<12 or frame%16==0 or frame==359 or frame==360 or frame==419 or frame==420 or frame==421 or frame==449 then
   print("F,"..table.concat({id,case,frame,score,lives,#entities},","))
   for _,a in ipairs(entities) do
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags,tonum(a.xflip or false),tonum(a.yflip or false),a.col,a.chain or 0,a.lyr,a.w,a.ht,a.wspr or 0},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  end
 end
end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-koopa-variants-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True, check=True)
    return '# Original Lua Koopa variants; scripted terrain; arithmetic and cosine use doubles.\n' + result.stdout
