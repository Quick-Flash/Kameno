# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Execute original init_level/restart against verified map metadata.

Map decoding verified separately; this oracle observes source reset semantics,
checkpoint boundaries, death exits, and audio commands, not movement modes.
"""

import subprocess
import tempfile
from pathlib import Path

from block_reference import function
from powerup_reference import runtime
from audit_source import literals
from source_bytes import decode_literal


def reset_runtime(directory, decoder):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    harness = runtime(directory)
    harness += 'map_types={} map_widths={} map_rows={}\n'
    start = source.index('bgnum=ord(')
    backgrounds = decode_literal(next(value for offset,value in literals(source) if offset>start))
    for map_number in range(1, 39):
        rows, _ = decoder.decode(backgrounds[map_number-1], repeat=8)
        rows, metadata = decoder.decode(map_number, rows=rows)
        harness += f'map_types[{map_number}]={metadata["type"]} map_widths[{map_number}]={metadata["width_tiles"]}\n'
        harness += f'map_rows[{map_number}]={{}}\n'
        for row, tiles in enumerate(rows):
            harness += f'map_rows[{map_number}][{row}]={{' + ','.join(f'[{x}]={tile/16}' for x,tile in tiles.items()) + '}\n'
    harness += '''
function ord(s,i,n) return string.byte(s,i,i+(n or 1)-1) end
function build_level(n,repeat_count)
 if repeat_count==0 then
  lvltype=assert(map_types[n]) lvlwidth=map_widths[n]
  array={} for row,tiles in pairs(map_rows[n]) do
   array[row]={} for x,tile in pairs(tiles) do array[row][x]=tile end
  end
 end
end
function resetpal() end
function music(n) assert(n==-1) stopped=true end
function playtrack(n) if not title then tracks[#tracks+1]=tonumber(n) end end
function playsfx(s) if not title then local id,c=vals(s) sounds[#sounds+1]={id,c or 0} end end
'''
    # PICO-8 accepts numeric strings for bitwise operators; host Lua does not.
    harness += function(source, 'clear_entities', 'init_level').replace(
        'function clear_entities(except)', 'function clear_entities(except)\n except=tonumber(except)').replace('q.flags&except', 'qband(q.flags,except)')
    initialization = function(source, 'init_level', 'restart')
    initialization = initialization.replace('if(lvlnum==6 and minus) mapnum=6', 'if lvlnum==6 and minus then mapnum=6 end')
    harness += initialization
    harness += function(source, 'restart', 'playtrack')
    harness += function(source, 'playlvlmusic', 'tval')
    return harness


def generate(directory, decoder, checkpoints):
    harness = reset_runtime(directory, decoder)
    cases = [(map_number, 1, byte*128*65536+offset, False)
             for map_number, byte in enumerate(checkpoints, 1) for offset in (-1,0,1)]
    cases += [(1, level, 24*65536, False) for level in range(2,27)]
    cases += [(5, 5, 900*65536, True)]
    for case, (map_number, level, raw_x, restart) in enumerate(cases):
        harness += f'mapnum={map_number} lvlnum={level} original_x={raw_x}/65536 do_restart={str(restart).lower()} case={case}\n'
        harness += '''
p={id="1",hp=0,x=original_x,y=500,dx=1,dy=2,sprt=117,ht=7,grnd=false,hit_timer=7,xflip=true,crouch=true,g=.6}
entities={p,{id=2,flags=254},{id=43,flags=0}}
title=nil dead=true lives=do_restart and 0 or 2 score=12345 coins=99 trtimer=1
camx=0 pipetimer=0 vinetimer=0 skyfall=nil minus=nil
puptimer=20 startimer=30 firetimer=8 falltimer=4 infscrt=150 sfxtimer=19 stompchain=7 tic=99
sounds={} tracks={} stopped=false
if do_restart then restart() else init_level() end
print("F,"..table.concat({case,original_x,mapnum,lvlnum,p.x,p.y,p.hp,p.dx,p.dy,p.sprt,p.ht,tonum(p.grnd),p.hit_timer,tonum(p.crouch or false),tonum(p.xflip or false),camx,t*256,tic,puptimer,startimer,firetimer,falltimer,infscrt,sfxtimer,tonum(dead or false),tonum(pit or false),lives,coins,score,stompchain,#entities-1,tonum(stopped)},","))
for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
for _,track in ipairs(tracks) do print("M,"..track) end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-reloads-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 140:
        raise ValueError('Unexpected reload checkpoint count')
    return '# Original Lua level reset checkpoints; map decode verified separately.\n' + result.stdout


def generate_cycles(directory, decoder):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    harness = reset_runtime(directory, decoder)
    harness += function(source, '_kill_player', '_defeat_enemy')
    # Final function before data section; preserve original transition body.
    transition_source = source[:source.index('-->8\n--data')]
    harness += function(transition_source + '\nfunction end_transitions()\nend\n', '_transitions', 'end_transitions')
    harness += '''
function _btn(s) return not title and trtimer==0 and not m28 and held & (1<<tonumber(s)) ~= 0 end
function _btnp(s) return not title and trtimer==0 and not m28 and pressed & (1<<tonumber(s)) ~= 0 end
btnp=function(s) return pressed & (1<<tonumber(s)) ~= 0 end
for case=0,4 do
 mapnum=case==2 and 5 or (case==4 and 27 or 1) lvlnum=case==2 and 5 or 1
 build_level(mapnum,0)
 array[8][16]=0
 p={id="1",fn=player,hp=1,x=case==1 and 664 or 24,y=92,dx=0,dy=0,sprt=96,ht=7,w=6,grnd=false,hit_timer=0,flags=0,t=0,g=1}
 entities={p} title=nil lives=case==2 and 1 or (case==3 and 0 or 3) score=12345 coins=99 t=400
 e=p tracks={} sounds={} _kill_player()
 spawn(43,p.x+3,85)
 camx=case==1 and 604 or 0 puptimer=0 startimer=0 firetimer=0 infscrt=infscrt sfxtimer=0
 pipetimer=0 vinetimer=0 skyfall=nil minus=nil held=0 pressed=0
 falltimer=0 walltimer=0 stompchain=0 jumptimer=0 wframe=0 wtimer=0 aframe=1 tic=0 trt=0 fwt=0 max_xvel=.8
 m28=false hitpole=nil hitaxe=nil boss_dead=nil warpzone=0 gval=.2 spawnrange=136 fbc=0
 local last=(case==2 or case==3) and 599 or (case==4 and 399 or 419)
 for frame=0,last do
  sounds={} tracks={} stopped=false
  held=(case<2 and frame>=400) and 18 or 0 pressed=(case<2 and frame==400) and 16 or 0
  update_entities()
  if puptimer==0 then tic=tic+1 if not title and trtimer==0 then t=max(0,t-10/256) end end
  if lives==0 and trtimer==350 then playtrack"7" end
  local visible=(trtimer>0 and trtimer<=infscrt) and 1 or (title and 2 or 0)
  if frame<2 or frame==248 or frame==249 or frame==250 or frame==251 or frame==348 or frame==349
   or frame==398 or frame==399 or frame==400 or frame==401 or frame==405 or frame==419
   or frame==598 or frame==599 then
   print("F,"..table.concat({case,frame,mapnum,lvlnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd or false),p.hit_timer,camx,t*256,tic,trtimer,infscrt,lives,coins,score,tonum(dead or false),tonum(pit or false),#entities-1,visible,tonum(stopped),aget(132,68)},","))
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
   for _,track in ipairs(tracks) do print("M,"..track) end
  end
  run_timers()
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-death-cycles-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) != 70:
        raise ValueError('Unexpected death cycle checkpoint count')
    return '# Original Lua death/respawn cycles; map decode verified separately.\n' + result.stdout
