# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original vine attachment, side changes, sky travel and return scripts."""

import subprocess
import tempfile
from pathlib import Path

from block_reference import function
from world_reference import world_runtime


def generate(directory, decoder):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    harness = world_runtime(directory, decoder)
    harness += function(source, '_usevines', '_transitions').replace('⬆️', '2')
    harness += function(source, 'vine', '_aget')
    harness += 'entity_list[43]=vine\n'
    harness += '''
function spawn_entities() spawnrange=lvltype==4 and 384 or 136 end
for case=0,11 do
 local hp=case%2==0 and 1 or 3
 lvlnum=({9,9,9,9,13,21})[case//2+1] mapnum=({9,9,9,9,13,17})[case//2+1]
 p={id="1",fn=player,hp=hp,x=72,y=52,dx=0,dy=0,sprt=96,ht=hp>1 and 15 or 7,w=6,grnd=false,hit_timer=0,flags=0,t=0,g=1,lyr=1}
 entities={p} title=nil lives=3 score=0 coins=0 questb=false
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil hitpole=nil hitaxe=nil boss_dead=nil fscore=nil
 onvine=nil vinex=nil returnmap=nil
 reset_rng() init_level() t=321.5 spawnpoints={}
 p.x=72 p.y=52 camx=12 p.grnd=false
 aset(72,52,175)
 local previous=0
 for frame=0,599 do
  held=0
  if case<2 and frame==1 then held=2
  elseif case>=2 and case<4 and frame==1 then held=1
  elseif case>=6 and frame==1 then held=4 end
  if case>=6 and frame==442 then held=1 end
  if case>=6 and frame==470 then p.y=501 p.dy=0 onvine=nil end
  pressed=held & (~previous) previous=held
  sounds={} tracks={} stopped=false
  update_game()
  print("F,"..table.concat({case,frame,mapnum,lvlnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,p.lyr,tonum(p.grnd or false),tonum(p.xflip or false),camx,t*256,tic,vinetimer,trtimer,trt,infscrt,tonum(onvine~=nil and onvine~=false),vinex or 0,returnmap or 0,#entities-1},","))
  for i=2,#entities do local a=entities[i] print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),a.sprt,a.t},",")) end
  for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  for _,track in ipairs(tracks) do print("M,"..track) end
  run_timers()
  if case<6 and frame==30 then break end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-vine-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua vine and sky scripts; host arithmetic partly 16.16.\n' + result.stdout
