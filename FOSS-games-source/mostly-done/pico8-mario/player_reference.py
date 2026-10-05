# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Generate small/big-player land checkpoints by executing named source in Lua.

Uses ordinary host Lua numbers, not PICO-8 fixed-point arithmetic. Checkpoints
validate control/collision order within a small numeric tolerance; they do not
establish PICO-8 runtime parity. Enemy collisions, block effects, pipes/vines,
audio, and transitions are explicitly stubbed for this movement milestone.
"""

import argparse
import re
import subprocess
import tempfile
from pathlib import Path

from cart_memory import reconstruct
from level_audit import LevelData
from restore_payloads import restore
from verify_level_lua import convert_function, lua_string


def player_function(source):
    player = convert_function(source, 'player', 'goomba')
    player = player.replace('⬇️', '3').replace('!=', '~=')
    for operator, replacement in (('+=', '+'), ('-=', '-'), ('*=', '*'), ('%=', '%')):
        player = re.sub(r'\b([a-z_][\w.]*)' + re.escape(operator) + r'([^\n]+)',
                        rf'\1=\1{replacement}(\2)', player)
    return re.sub(r'if \(e.grnd\) (max_xvel=[^\n]+)', r'if e.grnd then \1 end', player)


def generate(directory):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    # Named source supplies executable oracle; development source owns tables.
    for table in (
        '80:64,81:65,82:66,83:67,84:68,85:69,87:71,73:70,74:66,89:70,90:70,105:66,106:66,121:66,122:66',
        '96,97,98,99,100,101,96,102,118,112,113,114,115,116,116',
    ):
        if f'"{table}"' not in primary or f'"{table}"' not in source:
            raise ValueError('Player animation table differs from development source')
    assets, report = reconstruct(directory)
    payloads = restore(directory)
    decoder = LevelData(payloads['dg'][0], [int(v) for v in payloads['dx'][0].split(b',')], assets, report)
    rows, _ = decoder.decode(1)
    harness = '''
unpack=table.unpack
min=math.min max=math.max abs=math.abs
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
function _btn(s) return held & (1<<tonumber(s)) ~= 0 end
function _btnp(s) return pressed & (1<<tonumber(s)) ~= 0 end
btnp=_btnp
function aget(x,y) local row=array[y//8] return row and row[x//8] or 0 end
function afget(x,y,f)
 local flags=flag_data:byte(math.floor(aget(x,y))+1)
 if f then return flags & (1<<f) ~= 0 end return flags
end
function _aget() return false end
function playsfx() end
function _hitblock() end
function _entcol() end
function _usepipes() end
function _usevines() end
function _transitions() end
function _getcoin() error("Unexpected coin in land reference") end
function _kill_player() error("Unexpected death in land reference") end
array={}
'''
    for row, tiles in enumerate(rows):
        harness += f'array[{row}]={{' + ','.join(f'[{x}]={tile / 16}' for x, tile in tiles.items()) + '}\n'
    harness += 'flag_data=' + lua_string(decoder.flags) + '\n'
    harness += player_function(source)
    harness += convert_function(source, '_gravity', '_mapcol')
    collision = convert_function(source, '_mapcol', '_entcol').replace('!=', '~=')
    collision = re.sub(r'if \((not e_id[^\n]+)\) (e.grnd=_)', r'if \1 then \2 end', collision)
    harness += collision
    harness += '''
for case=0,8 do
 e={id=1,hp=case>=5 and 2 or 1,w=6,ht=7,x=24,y=case>=5 and 88 or 92,dx=0,dy=0,grnd=0,hit_timer=0}
 pipetimer=0 vinetimer=0 lvltype=1 mapnum=1 lvlnum=1 lvlwidth=240
 gval=.2 trtimer=0 t=400 firetimer=0 falltimer=0 walltimer=0
 jumptimer=0 wframe=0 wtimer=0 aframe=1 tic=0 warpzone=0
 for frame=0,119 do
  held=0 pressed=0 edx=0 edy=0
  if case==0 then held=2
  elseif case==1 then held=34
  elseif case==2 then held=frame==0 and 16 or 0 pressed=frame==0 and 16 or 0
  elseif case==3 then held=frame<25 and 16 or 0 pressed=frame==0 and 16 or 0
  elseif case==4 then held=frame<40 and 34 or (frame<80 and 33 or 0)
  elseif case==5 then held=2
  elseif case==6 then held=frame<25 and 16 or 0 pressed=frame==0 and 16 or 0
  elseif case==7 then held=frame<40 and 10 or (frame<80 and 9 or 2)
  elseif case==8 then held=frame<25 and 24 or 8 pressed=frame==0 and 16 or 0 end
  player()
  if e.y<128 then e.x=e.x+e.dx+edx end
  e.y=e.y+e.dy+edy
  falltimer=max(0,falltimer-1) tic=tic+1
  if frame==0 or frame==1 or frame==7 or frame==15 or frame==24
   or frame==39 or frame==59 or frame==89 or frame==119 then
   local bottom,top=tostring(e.sprt):match("^(%d+):(%d+)$")
   print(string.format("%d,%d,%.8f,%.8f,%.8f,%.8f,%d,%d,%d,%d,%d,%d",case,frame,e.x,e.y,e.dx,e.dy,e.grnd and 1 or 0,e.xflip and 1 or 0,tonumber(bottom) or e.sprt,tonumber(top) or -1,e.ht,e.crouch and 1 or 0))
  end
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-player-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    lines = result.stdout.splitlines()
    if len(lines) != 81 or any(len(line.split(',')) != 12 for line in lines):
        raise ValueError('Unexpected land reference output')
    return '# Host Lua land checkpoints; not PICO-8 fixed-point runtime.\n' + result.stdout


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    args.output.write_text(generate(Path(__file__).parent), encoding='ascii')
    print('Generated 81 original-Lua land checkpoints (floating-point reference).')
