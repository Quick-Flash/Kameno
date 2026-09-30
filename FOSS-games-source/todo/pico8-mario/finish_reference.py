# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua flagpole, time bonus, fireworks and next-world transition."""

import subprocess
import tempfile
from pathlib import Path

from audit_source import literals, payload_literals
from block_reference import function
from reload_reference import reset_runtime
from source_bytes import decode_literal, repair_mojibake
from verify_level_lua import lua_string


def generate(directory, decoder):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    # Both development and named transition scripts must contain same curves.
    start = primary.index('function i7()')
    curves = [decode_literal(repair_mojibake(v)) for _, v in literals(primary[start:])
              if v.startswith(r'\0P')]
    assert curves[:2] == [bytes([0,80,16,1,0,29,1]), bytes([0,80,1,30,0])]
    harness = reset_runtime(directory, decoder)
    for name, following in [('_aget', '_set'), ('poleflag', 'castleflag'),
                            ('castleflag', 'flagscore'), ('flagscore', 'vine'),
                            ('tval', 'dec'), ('lvltime', 'draw_hud')]:
        harness += function(source, name, following)
    transition_source = source[:source.index('-->8\n--data')]
    harness += function(transition_source + '\nfunction end_transitions()\nend\n', '_transitions', 'end_transitions')
    definitions = payload_literals(primary, 'dq')
    for entity_id, name in [(42, 'explosion'), (46, 'poleflag'), (47, 'castleflag'), (48, 'flagscore')]:
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id-1].encode('ascii')) + f'\nfunctions[{entity_id}]={name}\n'
    harness += '''
ceil=math.ceil flr=math.floor
function _btn(s) return false end
function _btnp(s) return false end
btnp=_btnp
function ord(s,i,n) return string.byte(s,i or 1,(i or 1)+(n or 1)-1) end
for case=0,11 do
 mapnum=1 lvlnum=1 build_level(1,0)
 local hp=case==10 and 2 or (case==11 and 3 or 1)
 local y=({16,24,32,48,60,74,82,24.5,24.5-1/65536,24.5+1/65536,60,60})[case+1]
 p={id="1",fn=player,hp=hp,x=1584,y=y,dx=0,dy=0,sprt=96,ht=7,w=6,grnd=0,hit_timer=0,flags=0,t=0,g=1}
 entities={p} title=nil lives=3 score=0 coins=0
 t=({400,401,403,406,400.5,403.5,406.5,100,93.75,1.5,406,406})[case+1]
 camx=1524 puptimer=0 startimer=0 firetimer=0 infscrt=0 sfxtimer=0
 pipetimer=0 vinetimer=0 skyfall=nil minus=nil held=0 pressed=0
 falltimer=0 walltimer=0 stompchain=0 jumptimer=0 wframe=0 wtimer=0 aframe=1 tic=0 trt=0
 trtimer=0 hitpole=nil hitaxe=nil boss_dead=nil warpzone=0 gval=.2 spawnrange=136 fbc=0
 m28=false control=false dead=nil pit=nil fscore=nil fwt=0
 spawn(46,1586,8) spawn(47,1636,56) spawn(43,1600,80)
 for frame=0,1999 do
  sounds={} tracks={} stopped=false
  update_entities()
  if puptimer==0 then tic=tic+1 lvltime() end
  if trtimer==0 then
   if t==100 then playtrack"8" end
   if t==93.75 then playlvlmusic() end
  end
  if p.y<120 then
   camx=max(camx,mid(0,p.x-mid(48,p.x-camx,hitpole and 73 or 60),lvlwidth*8-128))
   p.x=mid(camx+4,p.x,lvlwidth*8-4)
  end
  if frame<3 or frame%50==0 or trt==79 or trt==80 or trt==81 or trt==109 or trt==110
   or trt==111 or trt==200 or trt==201 or trt==202 or trtimer==270+fwt
   or trtimer==270 or trtimer==150 or trtimer==149 or trtimer==2 or trtimer==1
   or (frame>0 and not hitpole) or #sounds>0 or #tracks>0 then
   print("F,"..table.concat({case,frame,mapnum,lvlnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd or false),tonum(p.xflip or false),camx,t*256,tic,trtimer,trt,infscrt,fwt,fscore or 0,score,#entities-1,tonum(hitpole or false),tonum(stopped)},","))
   for i=2,#entities do local a=entities[i]
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
   for _,track in ipairs(tracks) do print("M,"..track) end
  end
  if frame>0 and not hitpole then break end
  run_timers()
 end
 assert(lvlnum==2 and mapnum==28 and not hitpole)
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-finish-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 4151:
        raise ValueError('Unexpected flagpole checkpoint count')
    return '# Original Lua flagpole cycles; map decode separately verified, arithmetic doubles.\n' + result.stdout
