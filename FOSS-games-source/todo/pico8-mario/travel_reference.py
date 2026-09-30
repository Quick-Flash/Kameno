# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original maze markers, warp detection and minus-wall movement."""

import subprocess
import tempfile
from pathlib import Path
from world_reference import world_runtime


def generate(directory, decoder):
    harness = world_runtime(directory, decoder)
    harness += '''
function spawn_entities() spawnrange=lvltype==4 and 384 or 136 end
local case=0
function run_case(level,map,hp,column,marker,frames)
 p={id="1",fn=player,hp=hp,x=24,y=92,dx=0,dy=0,sprt=96,ht=7,w=6,grnd=false,hit_timer=0,flags=0,t=0,g=1,lyr=1}
 entities={p} title=nil lives=3 score=0 coins=0 lvlnum=level mapnum=map questb=false
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil hitpole=nil hitaxe=nil boss_dead=nil fscore=nil onvine=nil
 reset_rng() init_level() t=321.5
 for y=0,13 do for x=0,lvlwidth-1 do array[y][x]=0 end end
 p.x=column*128+4 p.y=marker==255 and 20.5 or 60 camx=p.x-60 p.grnd=false
 if marker==0 then p.x=lvlwidth*8-60 camx=p.x-60
 else aset(p.x+(marker==255 and 2.5 or 0),p.y,marker) end
 print("C,"..table.concat({case,level,map,hp,column,marker,frames},","))
 for frame=0,frames-1 do
  sounds={} tracks={} stopped=false
  update_game()
  print("F,"..table.concat({frame,mapnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd or false),tonum(p.xflip or false),camx,t*256,tic,walltimer,warpzone or -1,trtimer,trt,infscrt,tonum(dead or false),tonum(pit or false),lives,tonum(frenzy~=nil and frenzy~=false)},","))
  for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  for _,track in ipairs(tracks) do print("M,"..track) end
  run_timers()
 end
 case=case+1
end
for maze=1,3 do
 local level=({12,28,32})[maze] local map=({12,23,27})[maze]
 for index,value in ipairs(split(mazetable[maze])) do
  if tonumber(value) then for hp=1,3,2 do run_case(level,map,hp,index-1,207,1) end end
 end
end
for map=1,38 do for hp=1,3,2 do run_case(1,map,hp,0,0,1) end end
for hp=1,3 do run_case(2,2,hp,0,255,180) end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-travel-') as temporary:
        script=Path(temporary)/'reference.lua'
        script.write_text(harness,encoding='ascii')
        result=subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua maze, warp and minus-wall scripts; host arithmetic partly 16.16.\n'+result.stdout
