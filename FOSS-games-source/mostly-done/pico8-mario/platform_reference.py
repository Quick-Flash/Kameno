# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original platform motion, wrapping, loading and source width selection."""

import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from koopa_reference import koopa_runtime
from verify_level_lua import lua_string


def platform_runtime(directory, harness):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    definitions = payload_literals((directory / 'mario_readable.lua').read_text(encoding='utf-8'), 'dq')
    harness += re.sub(r'\b([a-z_][\w.]*)\*=([^\n]+)', r'\1=\1*(\2)', function(source, 'platform', 'hammer'))
    for entity_id in (23, 24, 25, 26, 27, 28, 29):
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id-1].encode('ascii')) + f'\nfunctions[{entity_id}]=platform\n'
    harness += re.sub(r'\b([a-z_][\w.]*)\*=([^\n]+)', r'\1=\1*(\2)', function(source, 'spring', 'powerup'))
    harness += 'definitions[30]=' + lua_string(definitions[29].encode('ascii')) + '\nfunctions[30]=spring\n'
    return harness


def generate(directory):
    harness = platform_runtime(directory, koopa_runtime(directory))
    harness += '''
for _,id in ipairs({23,24,25,26,27,29}) do for case=0,5 do
 array={} for row=0,13 do array[row]={} end
 entities={} p={hp=1,x=24,y=92,ht=7} puptimer=0 score=0 lives=3 questb=case==2
 sounds={} tracks={} camx=0 lvltype=case==1 and 4 or 1 lvlnum=case==3 and 19 or 1 spawnrange=lvltype==4 and 384 or 136 gval=.2 fbc=0
 spawn(id,72,case==5 and 190 or 60)
 for frame=0,449 do
  tic=frame sounds={} tracks={}
  if case==4 then for _,a in ipairs(entities) do if a.id==id then a.ld=frame<20 end end end
  update_entities()
  if frame<12 or frame%16==0 or frame==19 or frame==20 or frame==449 then
   print("F,"..table.concat({id,case,frame,score,lives,#entities},","))
   for _,a in ipairs(entities) do
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.w,a.ht},","))
   end
  end
 end
end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-platform-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode: raise ValueError(result.stderr)
    return '# Original Lua platform motion; scripted loads; arithmetic and cosine use doubles.\n' + result.stdout


def generate_carry(directory, decoder):
    from world_reference import world_runtime
    harness = platform_runtime(directory, world_runtime(directory, decoder))
    # World harness replaces spawn with original factory, which uses entity_list.
    harness += 'for id=23,30 do if definitions[id] then entity_list[id*2-1]=functions[id] entity_list[id*2]=definitions[id] end end\n'
    harness += '''
function spawn_entities() spawnrange=136 end
for _,id in ipairs({23,24,25,26,27,29,30,28}) do for hp=1,2 do for case=0,3 do
 array={} for row=0,13 do array[row]={} end
 p={id="1",fn=player,hp=hp,x=72,y=hp==1 and 72.5 or 68.5,dx=0,dy=0,sprt=hp==1 and 96 or "80:64",ht=hp==1 and 7 or 15,w=6,grnd=0,hit_timer=0,flags=0,t=0,g=1,lyr=1}
 entities={p} title=nil lives=3 score=0 coins=0 lvlnum=1 mapnum=1 questb=case==3
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil hitpole=nil hitaxe=nil boss_dead=nil fscore=nil
 puptimer=0 startimer=0 firetimer=0 falltimer=0 walltimer=0 infscrt=0 trt=0 fwt=0 pit=nil dead=nil
 jumptimer=0 wframe=0 wtimer=0 tic=0 camx=12 t=400 lvltype=1 lvlwidth=480
 _cx=72 _cy=80 _xv=1 _yv=1 inum=0 wedx=.25
 spawn(id,72,80)
 if id==28 then
  l.cx=72 l.cy=56 l.n=0 l.xv=6
  spawn(28,120,104) l.cx=72 l.cy=56 l.n=1 l.xv=6
 end
 print("C,"..table.concat({id,hp,case},","))
 local previous=0
 for frame=0,159 do
  held=0
  if p.hp>0 then
   if case==1 and frame>=(id==30 and 0 or 12) and frame<24 then held=16 end
   if case==2 and frame>=20 and frame<44 then held=34 end
  end
  pressed=held & (~previous) previous=held sounds={} tracks={} stopped=false
  update_game()
  if frame<12 or frame%8==0 or #sounds>0 or #tracks>0 then
   print("F,"..table.concat({frame,held,pressed,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd~=nil and p.grnd~=false),camx,t*256,tic,trtimer,trt,lives,tonum(dead or false),tonum(pit or false),#entities-1},","))
   for i=2,#entities do local a=entities[i]
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.t,a.w},","))
    if tonumber(a.id)==28 then print("R,"..table.concat({a.cy,a.ry or 0,a.xv,a.n,a.g,score},",")) end
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
   for _,track in ipairs(tracks) do print("M,"..track) end
  end
  run_timers()
 end
end end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-carry-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua player/platform carry; NPC spawning disabled; velocity/gravity quantized as world oracle.\n' + result.stdout
