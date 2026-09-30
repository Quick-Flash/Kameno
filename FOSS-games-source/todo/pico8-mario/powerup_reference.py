# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original Lua player/overlap/update/timers, with scripted powerup placement.

Host Lua uses doubles. Packed score becomes integer points. Enemy, pipe, vine,
death, and audio playback paths are excluded; sound and track calls observable.
Growth selection follows verified development/named updategame expression.
"""

import argparse
import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import literals, payload_literals
from block_reference import function
from cart_memory import reconstruct
from level_audit import LevelData
from player_reference import player_function
from restore_payloads import restore
from verify_level_lua import lua_string


def runtime(directory):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    growth = '96,119:103,96,119:103,80:64,119:103,80:64'
    if f'"{growth}"' not in source or f'"{growth}"' not in primary:
        raise ValueError('Development/named growth table mismatch')
    assets, report = reconstruct(directory)
    payloads = restore(directory)
    decoder = LevelData(payloads['dg'][0], [int(v) for v in payloads['dx'][0].split(b',')], assets, report)
    rows, _ = decoder.decode(1)
    definitions = payload_literals(primary, 'dq')
    numbers = payload_literals(primary, 'dy')[0]
    harness = '''
unpack=table.unpack min=math.min abs=math.abs
-- PICO-8 omitted second MAX argument defaults to zero.
function max(a,b) return math.max(a,b or 0) end
assert(max(-1)==0 and max(1)==1 and max(-1,-2)==-1)
function mid(a,b,c) return max(min(a,b),min(max(a,b),c)) end
function sgn(x) return x<0 and -1 or 1 end
function tonum(x) if type(x)=="boolean" then return x and 1 or 0 end return tonumber(x) end
function split(s)
 local t={} for v in s:gmatch("[^,]+") do t[#t+1]=tonumber(v) or v end return t
end
function vals(s) return unpack(split(s)) end
function _set(s)
 local v=split(s) local target=_G[v[1]]
 for i=2,#v,2 do target[v[i]]=v[i+1] end
end
function e_id(s) return tonumber(e.id)==tonumber(s) end
function o_id(s) return tonumber(o.id)==tonumber(s) end
function qband(a,b) return ((math.floor(a*65536) & math.floor(b*65536))/65536) end
assert(qband(128.25,.25)==.25 and qband(128.25,128)==128)
function e_flag(s) return qband(e.flags,tonumber(s)) ~= 0 end
function o_flag(s) return qband(o.flags,tonumber(s)) ~= 0 end
function _btn(s) return held & (1<<tonumber(s)) ~= 0 end
function _btnp(s) return pressed & (1<<tonumber(s)) ~= 0 end
btnp=_btnp
function aget(x,y) local row=array[y//8] return row and row[x//8] or 0 end
function aset(x,y,v) array[y//8][x//8]=v end
function fget(tile,f)
 local flags=flag_data:byte(math.floor(tile)+1)
 if f then return flags & (1<<f) ~= 0 end return flags
end
function afget(x,y,f) return fget(aget(x,y),f) end
function _aget() return false end
function playsfx(s) local id,channel=vals(s) sounds[#sounds+1]={id,channel or 0} end
function playtrack(s) tracks[#tracks+1]=tonumber(s) end
function _lvlcol() end
function _getcoin() error("Unexpected coin") end
function _kill_player() error("Unexpected death") end
function _usepipes() end
function _usevines() end
function _transitions() end
function add(t,v) t[#t+1]=v end
-- PICO-8 manual DEL example permits removal during ALL iteration.
function all(t)
 local i,last=0,nil
 return function() if i==0 or t[i]==last then i=i+1 end last=t[i] return last end
end
function del(t,v) for i=1,#t do if t[i]==v then table.remove(t,i) return end end end
do
 local t={1,10,2,11,3,12}
 for v in all(t) do if v<10 then del(t,v) end end
 assert(#t==3 and t[1]==10 and t[2]==11 and t[3]==12)
end
function dec(n) return n>0 and 1 or 0 end
array={}
'''
    for row, tiles in enumerate(rows):
        harness += f'array[{row}]={{' + ','.join(f'[{x}]={tile / 16}' for x, tile in tiles.items()) + '}\n'
    harness += 'flag_data=' + lua_string(decoder.flags) + '\n'
    harness += 'numsprites=split(' + lua_string(numbers.encode('ascii')) + ')\n'
    harness += player_function(source)
    for name, following in [('_gravity', '_mapcol'), ('_mapcol', '_entcol'),
                            ('powerup', 'explosion'), ('floatynum', 'bubble'), ('block', 'spring'),
                            ('fireball', 'podoboo'), ('explosion', 'floatynum'), ('debris', 'coin'),
                            ('cointimer', 'poleflag'), ('cycle', 'aget'),
                            ('update_entities', 'draw_entities'), ('run_timers', 'recol')]:
        harness += function(source, name, following)
    overlap = function(source, '_entcol', '_hitblock')
    overlap = re.sub(r'\b([a-z_][\w.]*)\*=([^\n]+)', r'\1=\1*(\2)', overlap)
    overlap = re.sub(r'\b([a-z_][\w.]*)//=(.*)', r'\1=\1//(\2)', overlap)
    harness += overlap
    harness += function(source, '_hitblock', '_getcoin')
    harness += function(source, 'draw_entities', 'mspr')
    harness += function(source, 'addscore', 'run_timers').replace('score=score+v>>16', 'score=score+v')
    harness += '''
functions={[16]=block,[18]=powerup,[19]=powerup,[20]=powerup,[21]=powerup,[33]=fireball,[41]=explosion,[43]=floatynum,[45]=debris,[49]=cointimer}
definitions={}
'''
    for entity_id in (16, 18, 19, 20, 21, 33, 41, 43, 45, 49):
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id - 1].encode('ascii')) + '\n'
    harness += '''
function spawn(id,x,y,dx,dy)
 local v=split(assert(definitions[id]))
 l={id=id,fn=functions[id],x=x,y=y,grnd=0,t=0,hit_timer=0}
 local fields=split"flags,hp,points,sprt,col,dx,dy,w,ht,g,lyr,cdt,bdy,t2,t3"
 for i=1,15 do l[fields[i]]=v[i] end
 l.dx=dx or l.dx l.dy=dy or l.dy
 entities[#entities+1]=l
end
'''
    return harness


def generate(directory):
    harness = runtime(directory)
    harness += '''
for case=0,13 do
 local hp=({1,1,2,3,2,1,1,1,1,1,1,1,1,1})[case+1]
 p={id="1",fn=player,hp=hp,w=6,ht=7,x=24,y=hp>1 and 88 or 92,dx=0,dy=case==8 and 2 or 0,grnd=0,hit_timer=0,flags=0,t=0}
 entities={p} coins=0 lives=3 score=0 puptimer=0 startimer=0
 pipetimer=0 vinetimer=0 lvltype=1 mapnum=1 lvlnum=1 lvlwidth=240
 gval=.2 trtimer=0 t=400 firetimer=0 falltimer=0 walltimer=0 sfxtimer=0 trt=0
 jumptimer=0 wframe=0 wtimer=0 aframe=1 tic=0 warpzone=0
 spawnrange=136 camx=0 fbc=0
 spawn(49,20,80) spawn(43,36,80)
 local id=({18,19,19,19,18,20,21,18,18,18,19,18,18,18})[case+1]
 spawn(id,case>=12 and 32 or (case==7 and 30 or (case==11 and 30-1/65536 or 24)),case==8 and 101 or p.y)
 if case==8 then l.dy=-1 end
 if case==13 then l.dx=.5 end
 if case==9 then spawn(19,24,92) elseif case==10 then spawn(18,24,92) end
 if case>=12 then
  array[12][4]=6 e=p p.dy=-1 xget=36 yget=100 sounds={}
  _hitblock() p.dy=0
 end
 pcolors="dhije"
 for frame=0,720 do
  held=frame>=10 and frame<70 and 2 or 0
  pressed=0 sounds={} tracks={}
  update_entities()
  if puptimer==0 then tic=tic+1 t=max(0,t-10/256)
  elseif p.hp<3 then p.sprt=cycle("96,119:103,96,119:103,80:64,119:103,80:64",9,p.hp>1 and 60-puptimer or puptimer) end
  if startimer==1 then playtrack"1" end
  if frame==0 or frame==1 or frame==8 or frame==9 or frame==17 or frame==18
   or frame==35 or frame==44 or frame==53 or frame==59 or frame==60 or frame==61
   or frame==70 or frame==99 or frame==620 or frame==621 or frame==718 or frame==719 or frame==720 then
   print(string.format("F,%d,%d,%d,%.8f,%.8f,%.8f,%.8f,%d,%d,%s,%d,%d,%d,%d,%d,%d,%d",case,frame,p.hp,p.x,p.y,p.dx,p.dy,p.ht,p.crouch and 1 or 0,tostring(p.sprt),puptimer,startimer,t*256,tic,score,lives,#entities-1))
   draw_entities(-1) print("P,"..p.col)
   for i=2,#entities do local a=entities[i]
    print(string.format("A,%d,%.8f,%.8f,%.8f,%.8f,%s,%d,%d,%d",a.id,a.x,a.y,a.dx,a.dy,tostring(a.sprt),a.cdt or -1,a.lyr,a.t)) end
   for _,s in ipairs(sounds) do print(string.format("S,%d,%d",s[1],s[2])) end
   for _,track in ipairs(tracks) do print(string.format("M,%d",track)) end
  end
  run_timers()
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-powerups-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 266:
        raise ValueError('Unexpected powerup checkpoint count')
    return '# Host Lua powerup checkpoints; floating-point arithmetic, scripted placement.\n' + result.stdout


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    args.output.write_text(generate(Path(__file__).parent), encoding='ascii')
    print('Generated 266 original-Lua powerup checkpoints.')
