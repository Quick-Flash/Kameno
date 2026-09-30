# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original title demo and draw-phase start/select/restart actions."""

import subprocess
import tempfile
from pathlib import Path
from block_reference import function
from verify_level_lua import lua_string
from audit_source import literals
from source_bytes import decode_literal
from world_reference import world_runtime


def generate(directory, decoder):
    source=(directory/'smbp8.p8').read_text(encoding='utf-8')
    harness=world_runtime(directory,decoder)
    for name, following in [('_btn', '_btnp'), ('_btnp', 'e_id')]:
        fn = function(source, name, following)
        for offset, value in reversed(list(literals(fn))):
            # Retain source operators; replace only P8SCII literals with byte strings.
            quote = fn[offset]
            end = offset + 1
            while end < len(fn):
                if fn[end] == "\\": end += 2
                elif fn[end] == quote: break
                else: end += 1
            fn = fn[:offset] + lua_string(decode_literal(value)) + fn[end+1:]
        fn = fn.replace('&2^n>0', '&(1<<tonumber(n))>0')
        harness += fn
    harness+='btn=function(n) if n==nil then return held end return held & (1<<tonumber(n)) ~= 0 end\n'
    harness+='btnp=function(n) return pressed & (1<<tonumber(n)) ~= 0 end\n'
    harness += '''
for case=0,7 do
 p={id="1",fn=player,hp=1,x=24,y=92,dx=0,dy=0,sprt=96,ht=7,w=6,grnd=0,hit_timer=0,flags=0,t=0,g=1,lyr=1}
 entities={p} title=0 lives=3 score=0 coins=0 lvlnum=1 mapnum=1 questb=false
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil hitpole=nil hitaxe=nil boss_dead=nil fscore=nil onvine=nil
 plyr=0 pl=1 name="mario" reset_rng() init_level(1)
 local previous=0
 for frame=0,1699 do
  held=0
  if case==1 and frame==0 then held=16
  elseif case==2 and frame==0 then held=2
  elseif case==2 and frame==2 then held=4
  elseif case==2 and frame==4 then held=16
  elseif case==3 and frame==500 then held=16
  elseif case==4 and frame==500 then held=2
  elseif case==5 and frame>=480 and frame<490 then held=32
  elseif case==6 and frame==600 then held=2
  elseif case==7 and frame==600 then held=16 end
  pressed=held & (~previous) previous=held
  sounds={} tracks={} stopped=false
  update_game()
  -- Exact title-only draw_game actions, including post-start restart check.
  local draw_count=#entities-1
  local visible=tonum(title~=nil and title~=false)
  if not (trtimer>0 and trtimer<=infscrt) and title then
   lvlnum=mid(1,lvlnum+(tonum(btnp("1"))-tonum(btnp("0")))*4,29)
   plyr=(plyr+tonum(btnp("3") or btnp("2")))%2 pl=plyr+1
   if btnp("4") then trtimer=150 infscrt=150 title=nil name=pl==1 and "mario" or "luigi" pcolors=pl==1 and "dhije" or "agije" end
   if tic//480*btn()>0 or tic==1400 then restart() end
  end
  print("F,"..table.concat({case,frame,held,pressed,mapnum,lvlnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd or false),tonum(p.xflip or false),camx,t*256,tic,trtimer,trt,infscrt,puptimer,startimer,firetimer,sfxtimer,score,coins,lives,#entities-1,tonum(title~=nil and title~=false),visible,plyr,tonum(stopped),draw_count},","))
  for i=2,#entities do local a=entities[i] print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags},",")) end
  for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
  for _,track in ipairs(tracks) do print("M,"..track) end
  run_timers()
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-title-') as temporary:
        script=Path(temporary)/'reference.lua'
        script.write_text(harness,encoding='utf-8')
        result=subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Original Lua title demo and start/selection/restart; host arithmetic partly 16.16.\n'+result.stdout
