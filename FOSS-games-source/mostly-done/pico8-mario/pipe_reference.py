# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original player/update/pipes: all destinations and real world 1-1 entries."""

import subprocess
import tempfile
from pathlib import Path

from audit_source import literals
from block_reference import function
from verify_level_lua import lua_string
from world_reference import world_runtime


def generate(directory, decoder):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    start = source.index('pipetable=')
    groups = next(value for offset, value in literals(source) if offset > start).split('-')
    harness = world_runtime(directory, decoder)
    harness += 'pipetable={}\n'
    for level, group in enumerate(groups, 1):
        harness += f'pipetable[{level}]=' + lua_string(group.encode('ascii')) + '\n'
    harness += '''
function spawn_entities() spawnrange=lvltype==4 and 384 or 136 end -- Isolate pipe destinations from unported NPCs.
local case=0
function run_case(level,route,hp,entry)
 p={id="1",fn=player,hp=hp,x=24,y=92,dx=0,dy=0,sprt=hp>1 and "80:64" or 96,ht=hp>1 and 15 or 7,w=6,grnd=0,hit_timer=0,flags=0,t=0,g=1,lyr=1}
 entities={p} title=nil lives=3 score=0 coins=0 lvlnum=level mapnum=route[1] questb=false
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil hitpole=nil hitaxe=nil boss_dead=nil fscore=nil
 init_level() t=321.5
 atbl=split(hp>1 and "80:64,81:65,82:66,83:67,84:68,85:69,87:71" or "96,97,98,99,100,101,96")
 if entry==0 or entry==5 then
  if entry==5 then minus=1 route={6,188,6,1,0} end
  pd=route pipetimer=81 p.lyr=0 p.dx=0 p.dy=0
 elseif entry==1 then
  p.x=route[2]*8+6 p.y=hp>1 and 56.5 or 60.5 camx=p.x-60
 elseif entry==2 then
  p.x=route[2]*8+4 p.y=hp>1 and 88.5 or 92.5 camx=p.x-60
 elseif entry==3 then
  p.x=24 p.y=92 camx=0
 elseif entry==4 then
  p.x=1430 p.y=68.5 camx=p.x-60
 end
 print("C,"..table.concat({case,level,table.concat(route,","),hp,entry},","))
 for frame=0,599 do
  held=(entry==1 or entry==4) and 8 or entry==2 and 2 or 0 pressed=frame==0 and held or 0
  sounds={} tracks={} stopped=false
  update_game()
  print("F,"..table.concat({frame,mapnum,lvlnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,p.lyr,tonum(p.grnd~=nil and p.grnd~=false),camx,t*256,tic,pipetimer,trtimer,trt,infscrt,sfxtimer,tonum(stopped),tonum(minus or false),tonum(dead or false),#entities-1},","))
  for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  for _,track in ipairs(tracks) do print("M,"..track) end
  run_timers()
  if pipetimer==0 and mapnum~=28 then break end
 end
 case=case+1
end
for level=1,32 do
 for _,text in ipairs(split(pipetable[level],":")) do
  local route=split(text)
  for hp=1,2 do run_case(level,route,hp,0) end
 end
end
run_case(1,{1,57,29,1,0},1,1)
run_case(1,{1,57,29,1,0},2,1)
run_case(1,{29,12,1,163,11},1,2)
run_case(2,{28,9,2,2,0},1,3)
run_case(2,{2,178,113,3,11},1,4)
run_case(6,{6,188,1,179,11},1,5)
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-pipe-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua pipe cycles; NPC spawning disabled; velocity/gravity quantized as world oracle.\n' + result.stdout
