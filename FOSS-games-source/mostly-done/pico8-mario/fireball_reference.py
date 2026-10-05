# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua fire controls, gravity, collision, explosions, captured counts.

Reuses powerup oracle runtime. Inputs/placements scripted; arithmetic uses
host doubles rather than PICO-8 fixed-point. Enemies, pipes, death, playback
remain excluded. Sound calls and original actor ordering stay observable.
"""

import argparse
import subprocess
import tempfile
from pathlib import Path

from powerup_reference import runtime


def generate(directory):
    harness = runtime(directory)
    harness += '''
local initial_array=array
for case=0,12 do
 array={} for row,tiles in pairs(initial_array) do
  array[row]={} for column,tile in pairs(tiles) do array[row][column]=tile end
 end
 local hp=(case==2 or case==7) and 2 or 3
 p={id="1",fn=player,hp=hp,w=6,ht=7,x=24,y=88,dx=0,dy=0,grnd=0,hit_timer=0,flags=0,t=0}
 entities={p} coins=0 lives=3 score=0 puptimer=0 startimer=0
 pipetimer=0 vinetimer=0 lvltype=1 mapnum=1 lvlnum=1 lvlwidth=240
 gval=.2 trtimer=0 t=400 firetimer=0 falltimer=0 walltimer=0 sfxtimer=0 trt=0
 jumptimer=0 wframe=0 wtimer=0 aframe=1 tic=0 warpzone=0
 spawnrange=136 camx=0 fbc=0 pcolors="dhije"
 if case==5 then
  spawn(33,72,30,0,0) l.cdt=1
  spawn(33,112,30,0,0) spawn(33,152,30,0,0) fbc=3
 elseif case==7 then spawn(19,24,88)
 elseif case==8 or case==9 then
  for row=8,12 do array[row][10]=2 end
  spawn(33,case==8 and 77 or 85,90,case==8 and 2 or -2,0)
 elseif case==10 then spawn(33,72,30,0,0) l.cdt=1
 elseif case==11 then spawn(33,250,40,2,0) end
 for frame=0,257 do
  held=0 pressed=0 sounds={} tracks={}
  if case<=2 and frame==0 then held=case==1 and 33 or 32 pressed=32
  elseif case==3 and frame<10 then held=40 pressed=frame==0 and 32 or 0
  elseif case==4 and frame<10 and frame%2==0 then held=32 pressed=32
  elseif case==5 and frame<6 then held=32 pressed=32
  elseif case==6 and frame==0 then held=48 pressed=48
  elseif case==7 and (frame==1 or frame==60) then held=32 pressed=32
  elseif case==12 and frame<100 then
   held=frame<60 and 34 or 33 pressed=frame%10==0 and 32 or 0
  end
  update_entities()
  if puptimer==0 then tic=tic+1 t=max(0,t-10/256)
  elseif p.hp<3 then p.sprt=cycle("96,119:103,96,119:103,80:64,119:103,80:64",9,p.hp>1 and 60-puptimer or puptimer) end
  if frame<=10 or frame==15 or frame==24 or frame==35 or frame==59 or frame==60
   or frame==61 or frame==70 or frame==89 or frame==119 or frame==138
   or frame==255 or frame==256 or frame==257 then
   print(string.format("F,%d,%d,%.8f,%.8f,%.8f,%.8f,%s,%d,%d,%d,%d,%d,%d,%d,%d",case,frame,p.x,p.y,p.dx,p.dy,tostring(p.sprt),p.ht,p.crouch and 1 or 0,firetimer,fbc,puptimer,tic,t*256,#entities-1))
   for i=2,#entities do local a=entities[i]
    print(string.format("A,%d,%.8f,%.8f,%.8f,%.8f,%s,%d,%d,%d",a.id,a.x,a.y,a.dx,a.dy,tostring(a.sprt),a.cdt or -1,a.lyr,a.t)) end
   for _,s in ipairs(sounds) do print(string.format("S,%d,%d",s[1],s[2])) end
  end
  run_timers()
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-fireballs-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 312:
        raise ValueError('Unexpected fireball checkpoint count')
    return '# Host Lua fireball checkpoints; floating-point arithmetic, scripted controls/placement.\n' + result.stdout


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    args.output.write_text(generate(Path(__file__).parent), encoding='ascii')
    print('Generated 312 original-Lua fireball checkpoints.')
