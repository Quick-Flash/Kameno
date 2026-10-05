# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Original spawn factory: every actor, quest, level and fractional gate."""

import re
import subprocess
import tempfile
from pathlib import Path

from audit_source import payload_literals
from block_reference import function
from verify_level_lua import lua_string


def generate(directory):
    source = (directory / 'smbp8.p8').read_text(encoding='utf-8')
    primary = (directory / 'mario_readable.lua').read_text(encoding='utf-8')
    definitions = payload_literals(primary, 'dq')
    names = re.findall(r'^([a-z_]+),"', source[source.index('entity_list='):source.index('--interaction flags')], re.M)
    assert len(names) == len(definitions) == 55
    harness = '''
function split(s)
 local t={} for v in s:gmatch("[^,]+") do t[#t+1]=tonumber(v) or v end return t
end
function add(t,v) t[#t+1]=v end
function qband(a,b) return ((math.floor(a*65536) & math.floor(b*65536))/65536) end
function _set(s) l.chain=0 end
entity_list={}
'''
    for name in sorted(set(names)):
        harness += f'function {name}() end\n'
    for index, (name, definition) in enumerate(zip(names, definitions), 1):
        harness += f'entity_list[{index*2-1}]={name} entity_list[{index*2}]=' + lua_string(definition.encode('ascii')) + '\n'
    spawn = function(source, 'spawn', 'update_entities')
    for expression, replacement in [('evals[1]&.125', 'qband(evals[1],.125)'),
                                    ('evals[1]&.5', 'qband(evals[1],.5)'),
                                    ('l.flags&32', 'qband(l.flags,32)')]:
        spawn = spawn.replace(expression, replacement)
    spawn = re.sub(r'if\(l.fn==shell\)([^\n]+)', r'if l.fn==shell then \1 end', spawn)
    harness += spawn
    harness += '''
for id=1,55 do for quest=0,1 do for _,level in ipairs({1,7,19,32}) do for _,frob in ipairs({0,.125}) do
 entities={} questb=quest==1 lvlnum=level frobs=frob wedx=questb and .4 or .25
 _cx=40 _cy=48 inum=2 _xv=3 _yv=4
 spawn(id,36,44)
 local a=entities[1]
 print(table.concat({id,quest,level,frob*65536,#entities,frobs*65536,a and a.flags*65536 or 0},","))
end end end end
'''
    with tempfile.TemporaryDirectory(prefix='supren-mario-factory-') as temporary:
        script = Path(temporary) / 'reference.lua'
        script.write_text(harness, encoding='ascii')
        result = subprocess.run(['lua', str(script)], capture_output=True, text=True, check=True)
    if len(result.stdout.splitlines()) != 880:
        raise ValueError('Unexpected factory checkpoint count')
    return '# Original Lua spawn gates; fractional bit operations use 16.16.\n' + result.stdout
