# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original player swimming, bubbles, surface and whirlpool pipeline."""

import subprocess
import tempfile
from pathlib import Path


def water_npc_runtime(directory, harness):
    from audit_source import payload_literals
    from block_reference import function
    from verify_level_lua import lua_string
    source=(directory/'smbp8.p8').read_text(encoding='utf-8')
    definitions=payload_literals((directory/'mario_readable.lua').read_text(encoding='utf-8'),'dq')
    for name,following in [('cheep','cheepfrenzy'),('blooper','lakitu')]:
        harness += function(source,name,following)
    for entity_id,name in [(50,'blooper'),(51,'blooper'),(52,'cheep'),(53,'cheep'),(54,'cheep')]:
        harness += f'definitions[{entity_id}]='+lua_string(definitions[entity_id-1].encode('ascii'))+f'\nfunctions[{entity_id}]={name}\n'
    return harness


def generate(directory, decoder):
    from world_reference import world_runtime
    harness = world_runtime(directory, decoder)
    harness += '''
function spawn_entities() spawnrange=136 end
for kind=10,12 do for hp=1,3 do for case=0,3 do
 array={} for row=0,13 do array[row]={} end
 for x=0,479 do array[12][x]=2 end
 if case==3 then for x=6,20 do array[9][x]=190+(x%6) end end
 p={id="1",fn=player,hp=hp,x=72,y=case==2 and 8 or (case==3 and 72 or 40),dx=0,dy=0,sprt=hp==1 and 96 or "80:64",ht=hp==1 and 7 or 15,w=6,grnd=0,hit_timer=0,flags=0,t=0,g=1,lyr=1}
 entities={p} title=nil lives=3 score=0 coins=0 lvlnum=1 mapnum=kind+20 questb=false
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil hitpole=nil hitaxe=nil boss_dead=nil fscore=nil
 puptimer=0 startimer=0 firetimer=0 falltimer=0 walltimer=0 infscrt=0 trt=0 fwt=0 pit=nil dead=nil
 jumptimer=0 wframe=0 wtimer=0 tic=0 camx=12 t=400 lvltype=kind lvlwidth=480
 reset_rng()
 print("C,"..table.concat({kind,hp,case},","))
 local previous=0
 for frame=0,239 do
  held=0
  if case==1 or case==2 then
   held=frame<120 and 2 or 1
   if frame%20<10 then held=held|16 end
   if frame%16<8 then held=held|32 end
   if frame>180 and frame<210 then held=held|8 end
  end
  pressed=held & (~previous) previous=held sounds={} tracks={} stopped=false
  update_game()
  print("F,"..table.concat({frame,held,pressed,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd~=nil and p.grnd~=false),camx,t*256,tic,trtimer,trt,lives,tonum(dead or false),tonum(pit or false),#entities-1},","))
  print("R,"..table.concat({p.t,rng_lo,rng_hi},","))
  for i=2,#entities do local a=entities[i]
   print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.t,a.w},","))
  end
  for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  for _,track in ipairs(tracks) do print("M,"..track) end
  run_timers()
 end
end end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-water-') as temporary:
        script=Path(temporary)/'reference.lua'
        script.write_text(harness,encoding='ascii')
        result=subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua swimming/whirlpools; map NPC spawns disabled; explicit RNG lo=0 hi=1; quantized world harness.\n'+result.stdout


def generate_enemies(directory, decoder):
    from world_reference import world_runtime
    harness=world_runtime(directory,decoder)
    harness += '''
for id=50,54 do for case=0,7 do
 array={} for row=0,13 do array[row]={} end
 entities={} p={hp=1,x=case==1 and 120 or 24,y=case==2 and 20 or 80,ht=case==3 and 15 or 7}
 puptimer=0 score=0 lives=3 questb=false frobs=0 dead=nil pit=nil sounds={} tracks={}
 camx=0 lvltype=10+case%3 lvlnum=20 spawnrange=136 gval=.2 fbc=0
 hitaxe=nil trtimer=0 reset_rng()
 spawn(id,72,60) l.yv=case%4
 if case==4 then l.dx=.4 end
 for frame=0,449 do
  if case==5 then p.x=frame<150 and 120 or 24 p.y=frame<200 and 20 or 92 end
  if case==6 and frame==90 and #entities>0 then o=entities[1] e={id=33} _defeat_enemy() end
  if case==7 and frame==90 and #entities>0 then local a=entities[1] spawn(33,a.x,a.y,0,0) l.g=0 end
  tic=frame sounds={} tracks={} update_entities()
  if frame<12 or frame%16==0 or frame==90 or frame==359 or frame==360 or frame==419 or frame==420 or frame==421 or frame==449 then
   print("F,"..table.concat({id,case,frame,score,lives,#entities},","))
   for _,a in ipairs(entities) do
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags,tonum(a.xflip or false),tonum(a.yflip or false),a.col,a.chain or 0,a.lyr,a.w,a.ht,a.wspr or 0},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  end
 end
end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-water-enemies-') as temporary:
        script=Path(temporary)/'reference.lua'
        script.write_text(harness,encoding='ascii')
        result=subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua Bloopers/Cheeps; scripted player positions, water defeat/fireball collision; quantized world harness.\n'+result.stdout
