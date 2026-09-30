# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original world 1-1 spawn/update pipeline; deterministic input scripts."""

import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import literals, payload_literals
from block_reference import function
from koopa_reference import add_koopa_functions
from platform_reference import platform_runtime
from firebar_reference import firebar_runtime
from bowser_reference import bowser_runtime
from water_reference import water_npc_runtime
from enemy_reference import enemy_runtime
from reload_reference import reset_runtime
from source_bytes import decode_literal
from restore_payloads import restore
from verify_level_lua import lua_string


def world_runtime(directory, decoder):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    harness = firebar_runtime(directory, platform_runtime(directory, add_koopa_functions(directory, reset_runtime(directory, decoder))))
    harness = water_npc_runtime(directory, bowser_runtime(directory, harness))
    harness = enemy_runtime(directory, harness)
    # At dx=1, ordinary doubles make 3/abs(dx) slightly below three. Preserve
    # source velocity expressions, quantizing literal/multiply/add primitives
    # so walking-animation and terrain branches see PICO-8 16.16 values.
    harness = harness.replace('mid(-max_xvel,e.dx+lr*accel,max_xvel)',
        'mid(-q16(max_xvel),qadd(e.dx,qmul(lr,accel)),q16(max_xvel))')
    harness = harness.replace('e.dy+gval*e.g', 'qadd(e.dy,qmul(gval,e.g))')
    harness = harness.replace('and 1.6 or 2.25', 'and q16(1.6) or 2.25')
    harness = harness.replace('ewd-.01,eht-.01', 'ewd-q16(.01),eht-q16(.01)')
    harness = harness.replace('e.dx=e.dx*(.92)', 'e.dx=qmul(e.dx,.92)')
    harness = harness.replace('e.dx=e.dx*(.98)', 'e.dx=qmul(e.dx,.98)')
    harness += "function q16(n) local v=math.floor(n*65536+.5) if v%65536==0 then return v//65536 end return v/65536 end\n"
    harness += "function qadd(a,b) return q16(a)+q16(b) end\n"
    harness += "function qmul(a,b) return ((math.floor(a*65536+.5)*math.floor(b*65536+.5))//65536)/65536 end\n"

    for name, following in [('_aget', '_set'), ('poleflag', 'castleflag'),
                            ('castleflag', 'flagscore'), ('flagscore', 'vine'),
                            ('tval', 'dec'), ('lvltime', 'draw_hud'), ('_getcoin', '_kill_player'),
                            ('coin', 'cointimer'), ('bubble', 'debris'), ('_rndspawn', '_rndtimer')]:
        harness += function(source, name, following)
    transition_source = source[:source.index('-->8\n--data')]
    harness += function(transition_source + '\nfunction end_transitions()\nend\n', '_transitions', 'end_transitions')
    update = function(source, 'update_game', 'draw_game')
    update = update.replace('if(lvlnum==6 and minus) worldnum=', 'if lvlnum==6 and minus then worldnum=')
    update = update.replace('worldnum="\\032\\045\\049"', 'worldnum="\\032\\045\\049" end')
    harness += update
    maze_start = source.index('mazetable=')
    maze_tables = [value for offset, value in literals(source) if offset > maze_start][:3]
    if any('"' + value + '"' not in primary for value in maze_tables):
        raise ValueError('Castle maze tables differ from development source')
    harness += 'mazetable={' + ','.join(lua_string(value.encode('ascii')) for value in maze_tables) + '}\n'
    definitions = payload_literals(primary, 'dq')
    for entity_id, name in [(17, 'coin'), (42, 'explosion'), (46, 'poleflag'), (47, 'castleflag'), (48, 'flagscore'), (44, 'bubble')]:
        harness += f'definitions[{entity_id}]=' + lua_string(definitions[entity_id-1].encode('ascii')) + f'\nfunctions[{entity_id}]={name}\n'
    # Factory reads definitions before quest/frob gates, including skipped types.
    harness += 'entity_list={}\n'
    for entity_id, definition in enumerate(definitions, 1):
        harness += f'entity_list[{entity_id*2}]=' + lua_string(definition.encode('ascii')) + '\n'
        harness += f'entity_list[{entity_id*2-1}]=functions[{entity_id}] or function() error("Unported actor {entity_id}") end\n'

    spawn = function(source, 'spawn', 'update_entities')
    for expression, replacement in [('evals[1]&.125', 'qband(evals[1],.125)'),
                                    ('evals[1]&.5', 'qband(evals[1],.5)'),
                                    ('l.flags&32', 'qband(l.flags,32)')]:
        spawn = spawn.replace(expression, replacement)
    spawn = re.sub(r'if\(l.fn==shell\)([^\n]+)', r'if l.fn==shell then \1 end', spawn)
    harness += spawn
    harness += function(source, 'spawn_entities', 'spawn')
    harness += function(source, '_usepipes', '_usevines')
    pipe_start = source.index('pipetable=')
    pipe_groups = next(value for offset, value in literals(source) if offset > pipe_start).split('-')
    harness += 'pipetable={}\n'
    for level, group in enumerate(pipe_groups, 1):
        harness += f'pipetable[{level}]=' + lua_string(group.encode('ascii')) + '\n'
    patterns = restore(directory)['id'][0]
    harness += 'entity_obs=' + lua_string(patterns) + '\n'
    start = source.index('bgnum=ord(')
    backgrounds = decode_literal(next(value for offset,value in literals(source) if offset>start))
    harness += 'map_spawns={}\n'
    for map_number in range(1,39):
        rows, bg = decoder.decode(backgrounds[map_number-1], repeat=8)
        _, foreground = decoder.decode(map_number, rows=rows)
        harness += f'map_spawns[{map_number}]={{' + ','.join(
            '{' + f'entnum={p["pattern"]},x={p["x"]},y={p["y"]},xv={p["xv"]},yv={p["yv"]},ents=0' + '}'
            for p in bg['spawns']+foreground['spawns']) + '}\n'
    harness += '''
ceil=math.ceil flr=math.floor
function poke() end
function split(s,sep)
 local t={} sep=sep or ","
 if type(sep)=="number" then for i=1,#s,sep do local v=s:sub(i,i+sep-1) t[#t+1]=tonumber(v) or v end return t end
 if s=="" then return t end
 local start=1
 while true do
  local first,last=s:find(sep,start,true)
  local v=first and s:sub(start,first-1) or s:sub(start)
  local n=tonumber(v) t[#t+1]=n and q16(n) or v
  if not first then break end
  start=last+1
 end
 return t
end
function ord(s,i,n) return string.byte(s,i or 1,(i or 1)+(n or 1)-1) end
function _btn(s) return control and held & (1<<tonumber(s)) ~= 0 end
function _btnp(s) return control and pressed & (1<<tonumber(s)) ~= 0 end
btnp=function(s) return pressed & (1<<tonumber(s)) ~= 0 end
function playtrack(n) if not title then tracks[#tracks+1]=tonumber(n) end end
function playsfx(s) if not title then local id,c=vals(s) sounds[#sounds+1]={id,c or 0} end end
local rawbuild=build_level
function build_level(n,repeat_count)
 rawbuild(n,repeat_count)
 if repeat_count==0 then
  spawnpoints={}
  for _,point in ipairs(map_spawns[n]) do
   local copy={} for key,value in pairs(point) do copy[key]=value end
   spawnpoints[#spawnpoints+1]=copy
  end
 end
end
'''
    return harness


def generate(directory, decoder):
    harness = world_runtime(directory, decoder)
    harness += '''
local original_sound=playsfx local original_track=playtrack local original_music=music
function playsfx(s)
 if not title then local id,slot=vals(s) audio_calls[#audio_calls+1]="E,S,"..id..","..(slot or 0) end
 original_sound(s)
end
function playtrack(n)
 if not title then audio_calls[#audio_calls+1]="E,T,"..n..","..tonum(tonumber(n)<6 and t<=93.75) end
 original_track(n)
end
function music(n) audio_calls[#audio_calls+1]="E,X" original_music(n) end
audio_calls={}
'''
    harness += '''
for case=0,24 do
 p={id="1",fn=player,hp=(case==2 or case==5 or case>=8) and 3 or 1,x=24,y=92,dx=0,dy=0,sprt=96,ht=7,w=6,grnd=0,hit_timer=0,flags=0,t=0,g=1}
 entities={p} title=nil lives=3 score=0 coins=0 lvlnum=case>=15 and 4 or (case>=11 and 3 or (case>=7 and 2 or 1)) mapnum=1 questb=false
 sounds={} tracks={} stopped=false trtimer=0 pipetimer=0 vinetimer=0 sfxtimer=0
 stompchain=0 max_xvel=.8 aframe=1 gval=.2 frobs=0 fbc=0 pcolors="dhije"
 topscore=0 minus=nil held=0 pressed=0 m28=false lvlselect=nil
 hitpole=nil hitaxe=nil boss_dead=nil fscore=nil
 if case>=18 then lvlnum=({6,7,17,21,24,32,32})[case-17] end
 reset_rng()
 init_level(1)
 if case>=8 and case<=10 then mapnum=2 init_level() end
 if case==18 then mapnum=6 init_level() end
 if case==3 then p.x=1508 p.y=24 camx=1448
 elseif case==4 then p.x=788 p.y=60 camx=728
 elseif case==5 then p.x=1396 p.y=60 camx=1336
 elseif case==6 then p.x=462 p.y=60.5 camx=402
 elseif case==8 then p.x=720 p.y=80 camx=660
 elseif case==9 then p.x=1048 p.y=32 camx=988
 elseif case==10 then p.x=1168 p.y=32 camx=1108
 elseif case==12 then p.x=520 p.y=16 camx=460
 elseif case==13 then p.x=368 p.y=32 camx=308
 elseif case==14 then p.x=1120 p.y=40 camx=1060
 elseif case==16 or case==17 or case>=23 then
  spawnpoints={} boss_dead=(case==17 or case==24) and 1 or nil
  for x=0,lvlwidth-1 do if aget(x*8,60)==31 then p.x=x*8-1 p.y=57 camx=x*8-112 end end
 end
 local previous=0 local seen_room=false local starting_map=mapnum
 for frame=0,2799 do
  held=0
  if p.hp>0 then
   held=case==0 and 2 or ((case==16 or case==17 or case>=23) and 2 or 34)
   if case==1 or case==2 or case==4 or case==5 or (case>=7 and case<16) or (case>=18 and case<23) then if frame%90<24 then held=held|16 end end
   if case==3 and frame>=110 and frame<136 then held=held|16 end
  end
  if case==6 then
   if mapnum==29 then seen_room=true held=2
   else held=8 end
  end
  if case==7 and mapnum==28 then held=0 end
  if case>=23 and frame==1000 then held=held|16 end
  pressed=held & (~previous) previous=held
  sounds={} tracks={} stopped=false audio_calls={}
  update_game()
  -- draw_messages and final draw_game action run before run_timers.
  if lvlnum==32 and hitaxe then
   trtimer=math.max(trtimer,200)
   if trt==450 then playtrack("11") end
   if trt>=450 and btnp("4") then questb=1 restart() end
  end
  if frame<12 or frame%16==0 or #sounds>0 or #tracks>0 or stopped or title or mapnum~=1 then
   print("F,"..table.concat({case,frame,held,pressed,mapnum,lvlnum,p.hp,string.format("%.8f",p.x),string.format("%.8f",p.y),string.format("%.8f",p.dx),string.format("%.8f",p.dy),p.sprt,p.ht,tonum(p.grnd or false),tonum(p.xflip or false),camx,t*256,tic,trtimer,trt,infscrt,puptimer,startimer,firetimer,sfxtimer,fwt,fscore or 0,score,coins,lives,#entities-1,tonum(hitpole or false),tonum(dead or false),tonum(pit or false),tonum(title or false),tonum(stopped),stompchain},","))
   if case==16 or case==17 or case>=23 then
    local h=0 for y=7,9 do for x=0,lvlwidth-1 do h=(h*31+math.floor(aget(x*8,y*8))) & 0xffffffff end end
    print("B,"..tonum(hitaxe or false)..","..h)
   end
   for i=2,#entities do local a=entities[i]
    print("A,"..table.concat({a.id,string.format("%.8f",a.x),string.format("%.8f",a.y),string.format("%.8f",a.dx),string.format("%.8f",a.dy),a.sprt,a.cdt or -1,a.t,a.flags},","))
   end
   for _,s in ipairs(sounds) do print("S,"..s[1]..","..s[2]) end
   for _,track in ipairs(tracks) do print("M,"..track) end
   for _,call in ipairs(audio_calls) do print(call) end
  end
  if title or (case<6 and mapnum~=1) or (case==6 and seen_room and mapnum==1) or (case>=7 and case<10 and mapnum==1) or (case==10 and mapnum==3) or (case>=11 and case<15 and mapnum~=3) or (case>=15 and case<=17 and mapnum~=4) or (case>=18 and mapnum~=starting_map) then break end
  run_timers()
 end
end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-world-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    if sum(line.startswith('F,') for line in result.stdout.splitlines()) < 1545:
        raise ValueError('Unexpected world 1-1 checkpoint count')
    return '# Original Lua live worlds, rooms, castle endings, and second quest; map decode separately verified; numeric strings, velocity and gravity quantized to 16.16; other arithmetic doubles.\n' + result.stdout
