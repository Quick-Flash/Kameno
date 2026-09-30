# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua Koopa/piranha player collision, shell kicks, damage and death.

Actor placements and inputs scripted. Transitions/reloads excluded; checkpoints
stop before death transition expires. Ordinary host Lua uses double arithmetic.
"""

import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from koopa_reference import koopa_runtime
from verify_level_lua import lua_string


def generate(directory, enemy_id=3):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    harness = koopa_runtime(directory)
    if 34 <= enemy_id <= 38:
        from firebar_reference import firebar_runtime
        harness = firebar_runtime(directory,harness)
    harness += '''
function seed_koopa(x,y,age,dx)
 spawn(3,x,y) l.dx=dx or -.25 l.t=age or 3
end
for case=0,29 do
 array={} for row=0,13 do array[row]={} end
 if case~=12 and case~=13 then for column=0,479 do array[12][column]=2 end end
 local hp=(case==3 or case==15 or case==16 or case==19) and 2 or ((case==4 or case==9) and 3 or 1)
 p={id="1",fn=player,hp=hp,w=6,ht=7,x=72,y=hp>1 and 88 or 92.5,dx=0,dy=0,grnd=0,hit_timer=0,flags=0,t=0,g=1}
 entities={p} coins=0 lives=case==11 and 1 or 3 score=0 puptimer=0 startimer=case==6 and 20 or 0
 pipetimer=0 vinetimer=0 lvltype=1 mapnum=1 lvlnum=1 lvlwidth=480
 gval=.2 trtimer=0 infscrt=0 dead=nil pit=nil t=case==13 and 0 or 400 firetimer=0 falltimer=0 walltimer=0 sfxtimer=0 trt=0
 jumptimer=0 wframe=0 wtimer=0 aframe=1 tic=0 warpzone=0 stompchain=case==7 and 10 or 0
 spawnrange=136 camx=12 fbc=0 held=0 pressed=0
 if case==12 then p.y=151
 elseif case==13 then p.y=80
 else
  seed_koopa(72,92.5,case==5 and 0 or 3)
  if case==0 or case==7 then p.y=87 p.dy=1
  elseif case==1 then p.y=87 p.dy=-1
  elseif case==2 then p.y=87.5 p.dy=1
  elseif case==8 then l.x=72.75 p.y=87 p.dy=1
  elseif case==9 then
   spawn(19,72,88) l.flags=128 l.cdt=-1 l.g=0 l.dy=0
  elseif case==10 then
   entities={p} spawn(20,72,92.5) l.flags=128 l.cdt=-1 l.g=0 l.dy=0
   seed_koopa(72,92.5)
  elseif case==14 then p.hit_timer=1
  elseif case==15 then p.crouch=true p.y=92.5
  elseif case==16 then p.hit_timer=1 p.crouch=true p.y=92.5
  elseif case==17 then l.x=78.5
  elseif case==18 then l.x=78.5-1/65536
  elseif case==19 then l.t=2
  elseif case==20 then seed_koopa(72,92.5)
  elseif case==21 then
   entities={p} spawn(19,72,92.5) l.flags=128 l.cdt=-1 l.g=0 l.dy=0
   seed_koopa(72,92.5)
  elseif case==22 then p.y=87 p.dy=1 seed_koopa(72,92.5)
  elseif case==23 then p.dy=-1
  elseif case==24 or case==25 then
   l.dx=0
   if case==25 then p.y=87 p.dy=1 end
  elseif case==26 or case==27 then
   l.dx=2
   if case==27 then p.y=87 p.dy=1 end
  elseif case==28 or case==29 then
   entities={p} spawn(12,72,92.5) l.cy=92.5 l.t=3 lvlnum=2
   if case==29 then startimer=20 end
  end
 end
 for frame=0,349 do
  sounds={} tracks={} held=(case==15 or case==16) and 8 or ((case==9 or case==23) and 32 or 0) pressed=frame==0 and held or 0
  -- Keep enemy near player after shrink to exercise frozen hit timer and
  -- alternating invulnerability frames; teleport only changes X/Y.
  if case==3 or case==4 or case==15 or case==19 then
   if frame>=60 then for i=2,#entities do if entities[i].id==3 then entities[i].x=p.x entities[i].y=92.5 end end end
  end
  update_entities()
  assert(entities[1]==p and p.id=="1", "Player removed by source prune")
  if puptimer==0 then tic=tic+1 if trtimer==0 then t=max(0,t-10/256) end
  elseif p.hp<3 then p.sprt=cycle("96,119:103,96,119:103,80:64,119:103,80:64",9,p.hp>1 and 60-puptimer or puptimer) end
  if trtimer==0 then
   if startimer==1 then playtrack"1" end
   if sfxtimer%16==15 then playsfx"4" end
  end
  if lives==0 and trtimer==350 then playtrack"7" end
  if frame<12 or frame==17 or frame==33 or frame==47 or frame==48 or frame==59 or frame==60 or frame==61 or frame==62 or frame==63 or frame==90 or frame==118 or frame==119 or frame==120 or frame==121 or frame==150 or frame==248 or frame==249 or frame==250 or frame==251 or frame==349 then
   print("F,"..table.concat({case,frame,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.ht,tonum(p.crouch or false),p.sprt,p.hit_timer,stompchain,puptimer,startimer,trtimer,infscrt,sfxtimer,tonum(dead or false),tonum(pit or false),t*256,tic,score,lives,#entities-1},","))
   for i=2,#entities do local a=entities[i]
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
   for _,track in ipairs(tracks) do print("M,"..track) end
  end
  run_timers()
 end
end
'''
    harness = harness.replace('spawn(3,x,y)', f'spawn({enemy_id},x,y)')
    if 34 <= enemy_id <= 38:
        harness = harness.replace('l.dx=dx or -.25', 'l.cx=x l.cy=y l.n=0 l.yv=0 l.dx=dx or -.25')
    harness = harness.replace('entities[i].id==3', f'entities[i].id=={enemy_id}')
    with tempfile.TemporaryDirectory(prefix='supren-mario-shell-combat-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    checkpoints = sum(line.startswith('F,') for line in result.stdout.splitlines())
    if checkpoints != 960:
        raise ValueError(f'Unexpected combat checkpoint count: {checkpoints}')
    return '# Host Lua shell/plant combat checkpoints; floating-point arithmetic, scripted placements.\n' + result.stdout
