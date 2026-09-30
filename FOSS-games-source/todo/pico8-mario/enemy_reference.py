# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Remaining original NPC routines and explicit reproducible RNG traces."""

import re
import subprocess
import tempfile
from pathlib import Path


def enemy_runtime(directory, harness):
    from audit_source import payload_literals
    from block_reference import function
    from verify_level_lua import lua_string
    source=(directory/'smbp8.p8').read_text(encoding='utf-8')
    definitions=payload_literals((directory/'mario_readable.lua').read_text(encoding='utf-8'),'dq')
    for name,following in [('_turn','_lvlcol'),('spiny','piranha'),('podoboo','cannon'),('cannon','cannonfrenzy'),('cannonfrenzy','bulletbill'),('bulletbill','cheep'),('cheepfrenzy','blooper'),('lakitu','hammerbro'),('hammerbro','firebreath')]:
        routine=function(source,name,following)
        routine=re.sub(r'\b([a-z_][\w.]*)\*=([^\n]+)',r'\1=\1*(\2)',routine)
        routine=re.sub(r'if\(([^\n]+)\) (_set[^\n]+)',r'if \1 then \2 end',routine)
        routine=routine.replace("e.dx+e.d*.02", "qadd(e.dx,qmul(e.d,.02))")
        harness += routine
    for entity_id,name in [(9,'spiny'),(10,'lakitu'),(11,'hammerbro'),(13,'bulletbill'),(14,'cannon'),(15,'cannonfrenzy'),(32,'podoboo'),(55,'cheepfrenzy')]:
        harness += f'definitions[{entity_id}]='+lua_string(definitions[entity_id-1].encode('ascii'))+f'\nfunctions[{entity_id}]={name}\n'
    return harness


def generate(directory, decoder):
    from world_reference import world_runtime
    harness=world_runtime(directory,decoder)
    harness += '''
for _,id in ipairs({9,10,11,13,14,15,32,55}) do for case=0,5 do
 array={} for row=0,13 do array[row]={} end
 local floor=case==1 and 4 or (case==2 and 8 or 12)
 for x=0,479 do array[floor][x]=1 end
 entities={} p={hp=1,x=24,y=80,ht=7}
 puptimer=0 score=0 lives=3 questb=case==3 frobs=0 dead=nil pit=nil sounds={} tracks={}
 camx=0 lvltype=case==2 and 4 or 1 lvlnum=20 spawnrange=case==2 and 384 or 136 gval=.2 fbc=0 wedx=questb and .4 or .25
 hitaxe=nil trtimer=0 reset_rng() frenzy=0 spc=0 spinies=0 hbt=nil
 local y=id==11 and floor*8-7.5 or (id==10 and 20 or 60)
 spawn(id,72,y)
 for frame=0,1499 do
  if case==4 then p.x=frame%400<200 and 120 or 24 p.y=frame%500<250 and 20 or 92 end
  if case==5 and frame==40 and #entities>0 then o=entities[1] e={id=33} _defeat_enemy() end
  tic=frame sounds={} tracks={} update_entities()
  if frame<12 or frame%16==0 or frame==40 or frame==899 or frame==1499 or #sounds>0 then
   print("F,"..table.concat({id,case,frame,score,lives,#entities,rng_lo,rng_hi,tonum(frenzy~=nil and frenzy~=false),spc,frobs},","))
   for _,a in ipairs(entities) do
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags,tonum(a.xflip or false),tonum(a.yflip or false),a.col,a.chain or 0,a.lyr,a.w,a.ht,a.wspr or 0,a.hp or 0,a.t2 or 0,a.t3 or 0},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  end
 end
end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-enemies-') as temporary:
        script=Path(temporary)/'reference.lua'
        script.write_text(harness,encoding='ascii')
        result=subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua remaining NPCs; scripted player/floors/defeat, explicit RNG lo=0 hi=1; quantized world harness.\n'+result.stdout
