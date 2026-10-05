# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Execute source playtrack/playsfx writes, including hurry tempo and slots."""

import re
import subprocess
import tempfile
from pathlib import Path
from audit_source import payload_literals
from block_reference import function
from cart_memory import text_memory
from source_bytes import decode_literal
from verify_level_lua import lua_string


def generate(directory):
    source=(directory/'smbp8.p8').read_text(encoding='utf-8')
    memory=text_memory(directory/'smbp8.p8')[0x3100:0x4300]
    harness='''
unpack=table.unpack
function tonum(v) return tonumber(v) end
function split(s) local out={} for v in s:gmatch("[^,]+") do out[#out+1]=tonumber(v) or v end return out end
function vals(s) return unpack(split(s)) end
memory={}
function peek(address) return memory[address] end
function poke(address,value) memory[address]=math.floor(value)%256 end
local commands={}
function music(n) commands[#commands+1]="M,"..n end
function sfx(n) commands[#commands+1]="S,"..n end
local emit=print
function print(s)
 assert(s:sub(1,2)==string.char(6).."!")
 local address=tonumber(s:sub(3,6),16)
 for i=7,#s do memory[address+i-7]=s:byte(i) end
end
'''
    harness+='initial='+lua_string(memory)+'\ntracks={} soundfx={}\n'
    for name in ['tracks','soundfx']:
        for index,value in enumerate(payload_literals(source,name),1):
            harness+=f'{name}[{index}]='+lua_string(decode_literal(value))+'\n'
    for name,following in [('playtrack','playsfx'),('playsfx','vals')]:
        fn=function(source,name,following)
        fn=fn.replace('@i*.667','peek(i)*(43713/65536)')
        fn=re.sub(r'^(\s*)\?([^\n]+)',r'\1print(\2)',fn,flags=re.M)
        harness+=fn
    harness+='''
local case=0
function output(kind,id,slot,time,is_title)
 commands={}
 title=is_title and 0 or nil t=time/256
 if kind==0 then playtrack(tostring(id)) else playsfx(id..","..slot) end
 local hash=2166136261
 for address=0x3100,0x42ff do hash=((hash ~ memory[address])*16777619)&0xffffffff end
 emit("F,"..table.concat({case,kind,id,slot,time,is_title and 1 or 0,hash,#commands},","))
 for _,command in ipairs(commands) do emit(command) end
 case=case+1
end
for title_case=0,1 do
 for _,time in ipairs({102400,25600,24000,0}) do
  for track=1,11 do
   for i=1,#initial do memory[0x3100+i-1]=initial:byte(i) end
   output(0,track,0,time,title_case==1)
   for effect=1,18 do for slot=0,3 do output(1,effect,slot,time,title_case==1) end end
  end
 end
end
-- Successive track swaps preserve bytes outside overwritten prefixes.
for i=1,#initial do memory[0x3100+i-1]=initial:byte(i) end
for track=1,11 do output(0,track,0,24000,false) end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-audio-') as temporary:
        script=Path(temporary)/'reference.lua'
        script.write_text(harness,encoding='ascii')
        result=subprocess.run(['lua',str(script)],capture_output=True,text=True)
        if result.returncode:
            raise ValueError(result.stderr)
    return '# Source audio RAM writes and calls; every track, effect, slot, tempo and title gate.\n'+result.stdout
