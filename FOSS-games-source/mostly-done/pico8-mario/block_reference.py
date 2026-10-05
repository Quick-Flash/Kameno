# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Execute original block/coin actors and update order in ordinary host Lua.

Player invokes original _hitblock at scripted frames; enemy interactions and
audio playback are stubbed. Sound commands remain observable. Packed score is
reported in raw integer points. Arithmetic is floating-point, not PICO-8.
"""

import argparse
import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import literals
from cart_memory import reconstruct
from level_audit import LevelData
from restore_payloads import restore
from verify_level_lua import convert_function, lua_string


def function(source, name, following):
    result = convert_function(source, name, following).replace('!=', '~=')
    result = re.sub(r'\b([a-z_][\w.]*)-=([^\n]+)', r'\1=\1-(\2)', result)
    result = re.sub(r'if \((not e_id[^\n]+)\) (e.grnd=_)', r'if \1 then \2 end', result)
    result = re.sub(r'if \((e.t[23])\) ([^\n]+)', r'if \1 then \2 end', result)
    result = re.sub(r'if\(([^\n]+)\) (v=sv)', r'if \1 then \2 end', result)
    return result


def generate(directory):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    assets, report = reconstruct(directory)
    payloads = restore(directory)
    decoder = LevelData(payloads['dg'][0], [int(v) for v in payloads['dx'][0].split(b',')], assets, report)
    rows, _ = decoder.decode(1)
    definitions = [value for _, value in literals(source[source.index('entity_list='):source.index('--interaction flags')])]
    harness = '''
unpack=table.unpack min=math.min max=math.max abs=math.abs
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
function e_id(s) return e.id==tonumber(s) end
function e_flag(s) return e.flags & tonumber(s) ~= 0 end
function aget(x,y) local row=array[y//8] return row and row[x//8] or 0 end
function aset(x,y,v) array[y//8][x//8]=v end
function fget(tile,f)
 local flags=flag_data:byte(math.floor(tile)+1)
 if f then return flags & (1<<f) ~= 0 end return flags
end
function afget(x,y,f) return fget(aget(x,y),f) end
function playsfx(s)
 local id,channel=vals(s) sounds[#sounds+1]={id,channel or 0}
end
function _entcol() end
function _lvlcol() end
function add(t,v) t[#t+1]=v end
function all(t)
 local i,last=0,nil
 return function() if i==0 or t[i]==last then i=i+1 end last=t[i] return last end
end
function del(t,v) for i=1,#t do if t[i]==v then table.remove(t,i) return end end end
puptable=split"17,17,powerup,17,powerup,20,21,22,17,21,17"
function player()
 if case==10 and frame==9 then p.hp=2 end
 if frame==0 or (case==3 and frame==20) then
  e.dy=-1 xget=132 yget=68 _hitblock() e.dy=0
 end
end
'''
    harness += 'flag_data=' + lua_string(decoder.flags) + '\n'
    for name, following in [('block', 'spring'), ('coin', 'cointimer'), ('cointimer', 'poleflag'),
                            ('powerup', 'explosion'), ('floatynum', 'bubble'), ('vine', '_aget'),
                            ('debris', 'coin'),
                            ('_hitblock', '_getcoin'), ('_getcoin', '_kill_player'),
                            ('_gravity', '_mapcol'), ('_mapcol', '_entcol'),
                            ('update_entities', 'draw_entities'), ('cycle', 'aget')]:
        harness += function(source, name, following)
    score = function(source, 'addscore', 'run_timers')
    score = score.replace('score=score+v>>16', 'score=score+v')
    harness += score
    harness += '''
functions={[16]=block,[17]=coin,[18]=powerup,[19]=powerup,[20]=powerup,[21]=powerup,[22]=vine,[43]=floatynum,[45]=debris,[49]=cointimer}
definitions={}
'''
    for entity_id in (16, 17, 18, 19, 20, 21, 22, 43, 45, 49):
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
for case_index=0,13 do
 case=case_index array={}
'''
    for row, tiles in enumerate(rows):
        harness += f'array[{row}]={{' + ','.join(f'[{x}]={tile / 16}' for x, tile in tiles.items()) + '}\n'
    harness += '''
 array[7][16]=(case==7 or case==13) and 142 or nil
 array[8][16]=6+({0,1,3,4,6,7,8,0,3,5,3,0,0,0})[case+1]/16
 p={id=1,fn=player,x=132,y=92,dx=0,dy=0,w=6,ht=7,hp=({1,1,1,1,1,1,1,1,2,3,1,2,3,2})[case+1],g=1,flags=0,t=0,hit_timer=0}
 entities={p} coins=0 lives=3 score=0 puptimer=0
 lvltype=1 lvlnum=1 camx=0 spawnrange=136 tic=0 gval=.2
 for frame_index=0,258 do
  frame=frame_index sounds={}
  update_entities() tic=tic+1
  if frame==0 or frame==1 or frame==4 or frame==8 or frame==9 or frame==10
   or frame==19 or frame==20 or frame==21 or frame==24 or frame==32 or frame==44
   or frame==60 or frame==74 or frame==249 or frame==258 then
   print(string.format("F,%d,%d,%d,%d,%d,%d,%d",case,frame,aget(132,68)*16,coins,lives,score,#entities-1))
   for i=2,#entities do
    local a=entities[i]
    print(string.format("A,%d,%.8f,%.8f,%.8f,%.8f,%s,%d,%d,%d",a.id,a.x,a.y,a.dx,a.dy,tostring(a.sprt),a.cdt or -1,a.lyr,a.t))
   end
   for _,s in ipairs(sounds) do print(string.format("S,%d,%d",s[1],s[2])) end
  end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-blocks-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 224:
        raise ValueError('Unexpected block reference checkpoint count')
    return '# Host Lua block checkpoints; floating-point arithmetic, scripted head hits.\n' + result.stdout


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    args.output.write_text(generate(Path(__file__).parent), encoding='ascii')
    print('Generated 224 original-Lua block checkpoints.')
