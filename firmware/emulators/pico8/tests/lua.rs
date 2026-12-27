/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Interpreter behavior: each script sets `r` to a string to check.

use kameno_pico8::value::Value;
use kameno_pico8::{Cart, Player, parser};

fn run(code: &str) -> String {
    let cart = || Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap();
    let result = result(Player::new(cart()));
    // On a 32-bit host, translated code too.
    #[cfg(all(feature = "jit", target_arch = "x86"))]
    {
        let code = Box::new(kameno_gba::jit::code::HeapCode::at_host_address(1 << 20));
        assert_eq!(self::result(Player::with_jit(cart(), None, code)), result, "translated");
    }
    result
}

fn result(player: Result<Player, String>) -> String {
    text(&player.unwrap_or_else(|e| panic!("{e}")), "r")
}

fn text(player: &Player, global: &str) -> String {
    match player.vm.global(global.as_bytes()) {
        Value::Str(s) => String::from_utf8_lossy(player.vm.heap.string(s)).into_owned(),
        other => format!("{other:?}"),
    }
}

#[test]
fn closures_capture_per_iteration() {
    assert_eq!(
        run("fs={} for i=1,3 do add(fs, function() return i end) end
             local function counter() local n=0 return function() n+=1 return n end end
             local c=counter() c() c()
             r=fs[1]()..fs[2]()..fs[3]()..c()"),
        "1233"
    );
}

#[test]
fn recursion_and_varargs() {
    assert_eq!(
        run(
            "local function fib(n) if n<2 then return n end return fib(n-1)+fib(n-2) end
             function cat(...) local t={...} return #t..select('#',...)..select(2,...) end
             r=fib(15)..' '..cat(7,8,9)"
        ),
        "610 338"
    );
}

#[test]
fn metatables_and_methods() {
    assert_eq!(
        run("v={} v.__index=v
             function v.new(x,y) return setmetatable({x=x,y=y},v) end
             function v:len2() return self.x*self.x+self.y*self.y end
             v.__add=function(a,b) return v.new(a.x+b.x,a.y+b.y) end
             v.__eq=function(a,b) return a.x==b.x and a.y==b.y end
             local s=v.new(1,2)+v.new(2,2)
             r=s:len2()..tostr(s==v.new(3,4))"),
        "25true"
    );
}

#[test]
fn control_flow() {
    assert_eq!(
        run("local s=''
             for i=1,10 do if i%2==0 then goto continue end s..=i ::continue:: end
             local j=0 repeat j+=1 until j>=3
             while true do j+=1 if j>5 then break end end
             if (j==6) s..='!'
             r=s..j"),
        "13579!6"
    );
}

#[test]
fn tables_and_iteration() {
    assert_eq!(
        run("t={1,2,3,4} del(t,2) add(t,5) deli(t,1)
             local s='' for v in all(t) do s..=v end
             local k={a=1} local n=0 for _,v in pairs(k) do n+=v end
             local q={10,20,30} for v in all(q) do if v==20 then del(q,v) end s..=','..v end
             r=s..' '..n..' '..#q..' '..count({1,2,nil})"),
        "345,10,20,30 1 2 2"
    );
}

#[test]
fn numbers_and_strings() {
    assert_eq!(
        run("r=tostr(1/3)..' '..flr(-1.5)..' '..(7\\2)..' '..(-7%3)..' '..sub('hello',2,4)..' '..
             tostr(0x7fff+1)..' '..(1<<4)..' '..ord('a')..chr(98)..' '..tonum('0x10')..' '..split('1,b')[1]+1"),
        "0.3333 -2 3 2 ell -32768 16 97b 16 2"
    );
}

#[test]
fn garbage_is_collected_during_long_loops() {
    // Each iteration makes a cycle; collection between statements keeps
    // memory bounded while live values survive.
    assert_eq!(
        run("keep={x=1} for i=1,20000 do local a={} local b={a=a} a.b=b local f=function() return a end end
             r=tostr(keep.x)"),
        "1"
    );
}

/// Long strings made piece by piece, with no Lua call or table in the loop.
#[test]
fn garbage_is_collected_while_building_strings() {
    let cart = Cart::from_p8("__lua__\ns='' for i=1,9000 do s..='x' end t='' for i=1,9000 do t=t..chr(48+i%10) end\n").unwrap();
    let player = Player::new(cart).unwrap_or_else(|e| panic!("{e}"));
    // 18000 strings of 4.5 KB on average, 81 MB in all.
    assert!(player.vm.heap.collections >= 40, "{}", player.vm.heap.collections);
}

#[test]
fn deferred_gc_collects_at_boundary_or_on_emergency_pressure() {
    let cart = Cart::from_p8("__lua__\n").unwrap();
    let mut player = Player::new(cart).unwrap_or_else(|e| panic!("{e}"));
    player.vm.collect_garbage();
    player.vm.set_gc_deferred(true);
    let before = player.vm.heap.collections;

    let moderate = parser::parse(b"for i=1,1500 do local t={} end").unwrap();
    player
        .vm
        .run_main(moderate)
        .unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(player.vm.heap.collections, before);
    assert!(player.vm.gc_pending());
    assert!(player.vm.collect_pending_garbage());
    assert_eq!(player.vm.heap.collections, before + 1);
    assert!(!player.vm.gc_pending());

    let runaway = parser::parse(b"for i=1,5000 do local t={} end").unwrap();
    player
        .vm
        .run_main(runaway)
        .unwrap_or_else(|e| panic!("{}", e.message));
    assert!(
        player.vm.heap.collections >= before + 2,
        "large allocation loops must trigger emergency collections"
    );
}

#[test]
fn conditions_compile_to_jumps() {
    assert_eq!(
        run("local s='' local a,b,n=1,nil,false
             if a and not b then s..='1' end
             if b or a==1 then s..='2' end
             if not (a<0 or n) then s..='3' end
             if a>=1 and (b==nil) and 'x'~=nil then s..='4' end
             if a!=1 or not a then s..='x' end
             while a<4 and a~=3 do a+=1 end
             if (nil == false) then s..='y' end
             r=s..a"),
        "12343"
    );
}

#[test]
fn coroutines_yield_and_resume() {
    assert_eq!(
        run(
            "local co=cocreate(function(a) local b=yield(a+1) local c,d=yield(b*2) return c+d end)
             local _,x=coresume(co,1) local _,y=coresume(co,5) local ok,z=coresume(co,3,4)
             local dead=costatus(co)
             local ok2,msg=coresume(co)
             r=x..' '..y..' '..z..' '..dead..' '..tostr(ok2)"
        ),
        "2 10 7 dead false"
    );
}

#[test]
fn coroutines_survive_collection_and_refuse_native_yields() {
    assert_eq!(
        run("local cos={}
             for i=1,10 do add(cos, cocreate(function() local t={i} for k=1,100 do local g={k} yield(t[1]) end end)) end
             local sum=0
             for round=1,100 do for co in all(cos) do local _,v=coresume(co) sum+=v end end
             local bad=cocreate(function() foreach({1}, yield) end)
             local ok,msg=coresume(bad)
             r=sum..' '..tostr(ok)..' '..tostr(sub(msg,-37)==\"attempt to yield across a native call\")"),
        "5500 false true"
    );
}

#[test]
fn glyph_names_and_glued_numbers() {
    // `\x8b` cannot be typed in the text format's ASCII: build the code.
    let mut cart = Cart::empty();
    cart.code = b"a={\x93go=7} b=\x97 c=a.\x93go d=a['\x93go'] e=1else_=2 y=0e0=3 if b==5 then f=1else f=2 end r=b..c..d..f..\x81\n".to_vec();
    let player = Player::new(cart).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(player.vm.global(b"r").type_name(), "string");
    let Value::Str(r) = player.vm.global(b"r") else { panic!() };
    assert_eq!(player.vm.heap.string(r), b"577123130.5");
}

#[test]
fn return_print_shorthand() {
    assert_eq!(run("function f(s) return ?s,1,2 end f('x') r='ok'"), "ok");
}

#[test]
fn run_restarts_the_cart_and_keeps_its_saved_numbers() {
    let code = "n=0 function _init() cartdata('t') end function _update() n+=1 if n==3 then dset(0,dget(0)+1) run() end end";
    let mut player = Player::new(Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap()).unwrap_or_else(|e| panic!("{e}"));
    for _ in 0..7 {
        player.frame(0).unwrap();
    }
    assert_eq!(player.vm.machine.cart_data(0), kameno_pico8::Fix::from_int(2));
    assert!(matches!(player.vm.global(b"n"), Value::Num(n) if n == kameno_pico8::Fix::ONE));
}

/// The compiled program stays when a cart restarts, nothing else does:
/// each run ends with the same text, whatever the ones before left behind.
#[test]
fn each_restart_begins_afresh() {
    let code = "r='' t={} c={__index=function(t,k) return k..'!' end}\n\
        function _init() cartdata('t') left=(left or 0)+1+@0x4300+pget(3,4) end\n\
        function _update() n=(n or 0)+1\n\
        for i=1,300 do t['k'..i..'-'..n..'-'..dget(0)]={i} end\n\
        t[n*1.5]=setmetatable({},c) string=nil\n\
        poke(0x4300,7) pset(3,4,8) pal(1,2)\n\
        if n==5 then local count=0 for k in pairs(t) do count+=1 end\n\
        r=left..' '..count..t[3].zz..tostr(t[2]) if (stat(6)!='') r=r..'p'\n\
        elseif n==6 then dset(0,dget(0)+1) run('again') end end";
    let cart = || Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap();
    let check = |player: Result<Player, String>| {
        let mut player = player.unwrap_or_else(|e| panic!("{e}"));
        for run in 0..40 {
            for _ in 0..5 {
                player.frame(0).unwrap();
            }
            let Value::Str(r) = player.vm.global(b"r") else { panic!("no text") };
            let expected = if run == 0 { "1 1505zz![nil]" } else { "1 1505zz![nil]p" };
            assert_eq!(player.vm.heap.string(r), expected.as_bytes(), "run {run}");
            player.frame(0).unwrap();
        }
        assert!(player.vm.heap.slots()[0] < 20_000, "{:?}", player.vm.heap.slots());
    };
    check(Player::new(cart()));
    #[cfg(all(feature = "jit", target_arch = "x86"))]
    check(Player::with_jit(cart(), None, Box::new(kameno_gba::jit::code::HeapCode::at_host_address(1 << 20))));
}

#[test]
fn one_line_if_return_ends_at_the_line() {
    assert_eq!(run("if 2<1 do r='no' elseif 1<2 do r='do' else r='else' end"), "do");
    assert_eq!(run("function f(a) if(a) return\n r='no' b=1 end r='yes' f(true)"), "yes");
}

#[test]
fn env_reads_writes_and_replaces_the_globals() {
    assert_eq!(
        run("function hi() return 'g' end _ENV['x']=4
             local o=setmetatable({n=1},{__index=_ENV})
             function up(_ENV) n+=1 m=hi() return function() return n end end
             function plain(_ENV) return flr(v) end
             r=up(o)()..o.m..tostr(m)..x..plain({v=5.5})"),
        "2g[nil]45"
    );
}

#[test]
fn flip_ends_the_frame_and_the_program_goes_on() {
    let code = "n=0 function step() n+=1 flip() end foreach({1},step) while n<4 do step() end
                function _update60() u=n end";
    let mut player = Player::new(Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap()).unwrap_or_else(|e| panic!("{e}"));
    let n = |player: &Player, name: &[u8]| match player.vm.global(name) {
        Value::Num(n) => n.floor(),
        _ => -1,
    };
    assert_eq!((n(&player, b"n"), player.fps()), (2, 30));
    player.frame(0).unwrap();
    player.vm.collect_garbage();
    player.frame(0).unwrap();
    assert_eq!((n(&player, b"n"), n(&player, b"u")), (4, -1));
    player.frame(0).unwrap();
    assert_eq!((n(&player, b"u"), player.fps()), (4, 60));
}

#[test]
fn rounded_rectangles_and_textured_lines() {
    assert_eq!(
        run("rrectfill(0,0,8,6,2,7) rrect(20,0,9,9,3,8)
             r=pget(0,0)..pget(1,0)..pget(0,1)..pget(4,3)..pget(7,5)..' '..pget(20,0)..pget(24,0)..pget(20,4)..pget(24,4)..pget(28,4)
             for x=0,7 do sset(8+x,0,x+1) end mset(3,2,1)
             tline(40,20,47,20,3,2) tline(47,30,40,30,3,2)
             r..=' '..pget(40,20)..pget(47,20)..pget(40,30)..pget(47,30)"),
        "07770 08808 1881"
    );
}

/// Lengths past the end of memory do nothing, on 32-bit machines too.
#[test]
fn huge_copies_are_ignored() {
    assert_eq!(run("memcpy(0,0x6000,-1) memset(0x5f00,0,-1) reload(0,0x6000,-1) r=tostr(peek(0x5f01))"), "1");
}

/// Where translated code hands over to the interpreter and back.
#[test]
fn operators_at_their_edges() {
    // An operator that gives a table where numbers came before, also across
    // a call, and strings as numbers.
    assert_eq!(
        run("local mt={} mt.__add=function(a,b) return setmetatable({v=(type(a)=='table' and a.v or a)+b},mt) end
             local function id(x) return x end
             local s=''
             for i=1,3 do local a=i if i==2 then a=setmetatable({v=9},mt) end
             local b=a+1 local c=id(b) if type(b)=='table' then s..='t'..b.v..c.v else s..='n'..(b+c) end end
             local n='3' s..=' '..(n*2)..' '..(n+1)..' '..(-n) r=s"),
        "n4t1010n8 6 4 -3"
    );
    // Division, modulo and shifts by constants round as by variables.
    assert_eq!(
        run("local s='' local two,q,eight=2,0.25,8
             for a in all({-7,-0.5,7.75,0,-32768,32767.5}) do
             s..=tostr(a/2==a/two)..tostr(a/0.25==a/q)..tostr(a\\2==a\\two)..tostr(a%8==a%eight)
             s..=tostr(a%0.25==a%q)..tostr(a>>2==a>>two)..tostr(a<<2==a<<two)..tostr(a>>>2==a>>>two) end
             r=sub(s,1,4)..#s..' '..(-7/2)..' '..(-7\\2)..' '..(-7%8)..' '..(-7>>1)"),
        "true192 -3.5 -4 1 -3.5"
    );
    assert_eq!(
        run("local n=0 for i=32766,32767 do n+=1 end for i=-32767,-32768,-1 do n+=1 end
             for i=1,0 do n+=100 end for i=0,1,0.25 do n+=1 end for i=3,1,-1 do n+=1 end r=tostr(n)"),
        "12"
    );
    // Equality of unlike and like things, both ways round.
    assert_eq!(
        run("local t,u,s={},{},'' local v={1,'1',true,false,t,u,print,nil}
             for i=1,8 do for j=1,8 do local a,b=v[i],v[j]
             if a==b then s..=i end if not (a~=b) then s..=j end if a==1 then s..='o' end if a!=1 then s..='' else s..='' end end end
             r=s"),
        "11oooooooo22334455667788"
    );
    // Missing fields, items past the end, fractions as keys, reassigned upvalues.
    assert_eq!(
        run("local t={1,2,3,x=5} local n=0 local function up() n+=t.x end
             t[1.5]=7 t.y=nil t[4]=4 for i=1,5 do up() t.x+=1 end
             r=tostr(t.y)..tostr(t[9])..t[1.5]..#t..n..tostr(t[0])..t[4]..tostr(not t.y)..tostr(not n)"),
        "[nil][nil]7435[nil]4truefalse"
    );
}

/// Endless recursion is an error, not a crash: also through natives and
/// metamethods, which nest on the host's stack.
#[test]
fn endless_recursion_is_an_error() {
    for code in [
        "function f() return 1+f() end f()",
        "function f() foreach({1},f) end f()",
        "t=setmetatable({},{__index=function(t,k) return t[k+1] end}) r=t[1]",
        "function f() local ok,e=coresume(cocreate(f)) assert(ok,e) end f()",
    ] {
        let cart = Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap();
        let error = Player::new(cart).err().unwrap();
        assert!(error.contains("stack overflow"), "{error}");
    }
}

/// Calls and returns that differ in what they pass and want.
#[test]
fn calls_pass_what_there_is() {
    let output = run(
        "r='' function print(s) r=r..s..'\\n' end\n\
         function f(a,b,c) return a,b,c end\n\
         function none() end\n\
         function three() return 1,2,3 end\n\
         function up(n) if n==0 then return 0 end local m=up(n-1) return m+n end\n\
         function cell(a) return function() a+=1 return a end end\n\
         function va(...) local a,b=... return b,a end\n\
         for i=1,3 do\n\
         local a,b,c=f(1) print(tostr(a)..tostr(b)..tostr(c))\n\
         a,b=f(1,2,3,4) print(a..b)\n\
         a,b=three() print(a..b)\n\
         a,b=none() print(tostr(a)..tostr(b))\n\
         a,b,c=va(5,6) print(a..b..tostr(c))\n\
         print(#{va(5,6)})\n\
         print(up(60))\n\
         local g=cell(i) g() print(g())\n\
         print(f(three()))\n\
         local co=cocreate(function(x) while true do x=up(yield(up(x))) end end)\n\
         local _,p=coresume(co,4) local _,q=coresume(co,5) print(p..' '..q)\n\
         local s=0 foreach({1,2,3},function(v) s+=up(v) end) print(s)\n\
         end",
    );
    let once = |n: &str| format!("1[nil][nil]\n12\n12\n[nil][nil]\n65[nil]\n2\n1830\n{n}\n1\n10 120\n10\n");
    assert_eq!(output, once("3") + &once("4") + &once("5"));
}

/// Metamethods run as frames of their own, with their result among the
/// caller's registers.
#[test]
fn metamethods_leave_other_registers() {
    let output = run(
        "r='' function p(...) for v in all({...}) do r=r..tostr(v)..' ' end r=r..'\\n' end\n\
         local v={} v.__index=function(t,k) return k..'!',7,8 end\n\
         v.__sub=function(a,b) return setmetatable({x=a.x-b.x},v) end\n\
         v.__add=function(...) local a,b=... return a.x+b.x,9 end\n\
         v.__mul=function(a,b) end\n\
         v.__div=function(a,b) local f=function() b+=1 return b end f() return f() end\n\
         v.__pow=function(a,n) if n==0 then return 0 end return n+a^(n-1) end\n\
         for i=1,3 do\n\
         local a,b=setmetatable({x=5},v),setmetatable({x=2},v)\n\
         local one,two,three,four=1,(a-b).x,3,4\n\
         p(one,two,three,four)\n\
         p(1,a+b,3) p(1,tostr(a*b),3) p(1,a/4,3) p(a.zip,a[i..'y'],3)\n\
         p(a^50)\n\
         local n=a+b+1 for j=1,2 do n+=a+b end p(n)\n\
         local co=cocreate(function() return a+b,a.q end)\n\
         local _,x,y=coresume(co) p(x,y)\n\
         end",
    );
    let once = |i| format!("1 3 3 4 \n1 7 3 \n1 [nil] 3 \n1 6 3 \nzip! {i}y! 3 \n1275 \n22 \n7 q! \n");
    assert_eq!(output, once(1) + &once(2) + &once(3));
}

/// Numbers that are not in a table's array.
#[test]
fn sparse_numbers_agree() {
    let output = run(
        "r='' ks={0,-1,3,5,2.5,300,-32768,'5'}\n\
         function g(t,k) return t[k] end function s(t,k,v) t[k]=v end\n\
         function show(t) for i=1,#ks do r=r..tostr(g(t,ks[i]))..' ' end r=r..#t..'\\n' end\n\
         for n=1,3 do local t,u={},{x=1}\n\
         show(t) for i=1,#ks do s(t,ks[i],i) s(u,ks[i],i*10) end show(t) show(u)\n\
         for i=1,#ks do s(t,ks[i],n+i) end show(t)\n\
         s(t,5,nil) show(t) s(t,1,1) s(t,2,2) show(t) s(t,4,4) s(t,5,5) show(t)\n\
         end",
    );
    let once = |n: i32| {
        let row = |f: &dyn Fn(i32) -> i32| (1..=8).map(|i| format!("{} ", f(i))).collect::<String>() + "0\n";
        let after = |five: &str, len| {
            format!("{} {} {} {five} {} {} {} {} {len}\n", n + 1, n + 2, n + 3, n + 5, n + 6, n + 7, n + 8)
        };
        "[nil] ".repeat(8) + "0\n" + &row(&|i| i) + &row(&|i| i * 10) + &row(&|i| n + i)
            + &after("[nil]", 0) + &after("[nil]", 3) + &after("5", 5)
    };
    assert_eq!(output, once(1) + &once(2) + &once(3));
}

/// Items added to the array part of a table that has other keys as well.
#[test]
fn appending_beside_other_keys() {
    let output = run(
        "r='' function s(t,k,v) t[k]=v end function g(t,k) return t[k] end\n\
         for n=1,3 do\n\
         local t={1,2,3,4,5} t[0]=9 t.x=1 s(t,5,nil) s(t,4,nil) r=r..#t\n\
         s(t,4,40) s(t,5,50) r=r..' '..#t..t[4]..t[5]..t[0]..t.x\n\
         s(t,5,nil) s(t,4,nil) s(t,5,7) r=r..' '..#t s(t,4,6) r=r..' '..#t..t[4]..t[5]\n\
         local c=0 for k,v in pairs(t) do c+=1 end r=r..' '..c..'\\n'\n\
         t[-2]=8 for _,k in ipairs({0,-2,-1,1,5,6,99}) do r=r..tostr(g(t,k))..' ' end\n\
         s(t,8,80) r=r..tostr(g(t,8))..tostr(g(t,7))..'\\n'\n\
         end",
    );
    assert_eq!(output, "3 5405091 3 567 7\n9 8 [nil] 1 7 [nil] [nil] 80[nil]\n".repeat(3));
}

/// Tables as maps: numbers of every kind beside other keys, with few and
/// with many, while more are added and some taken away.
#[test]
fn numbers_as_keys() {
    let output = run(
        "r='' function s(t,k,v) t[k]=v end function g(t,k) return t[k] end\n\
         for n=1,60,7 do local t={} t.x=5 t[true]=6 local bad=0\n\
         for i=1,n do local k=i*37.25-300\n\
         if (g(t,k)!=nil) bad+=1\n\
         s(t,k,i) if (g(t,k)!=i) bad+=1\n\
         s(t,k,i+1) if (g(t,k)!=i+1) bad+=1 end\n\
         for i=1,n,3 do s(t,i*37.25-300,nil) end\n\
         local c=0 for i=1,n do local v=g(t,i*37.25-300) if (v) c+=1 if (v!=i+1) bad+=1 end\n\
         for i=1,n,3 do s(t,i*37.25-300,-i) if (g(t,i*37.25-300)!=-i) bad+=1 end\n\
         local e=0 for k,v in pairs(t) do e+=1 end\n\
         r=r..n..' '..bad..' '..c..' '..e..' '..t.x..tostr(t[true])..tostr(g(t,3))..'\\n' end",
    );
    let mut expected = String::new();
    for n in (1..=60).step_by(7) {
        expected += &format!("{n} 0 {} {} 56[nil]\n", n - (n + 2) / 3, n + 2);
    }
    assert_eq!(output, expected);
}

/// Pixels at the edges of the screen and the clip, with every other state
/// that counts.
#[test]
fn pixels_agree() {
    let output = run(
        "r='' ps={-129,-1,0,1,2.5,63,64,126,127,128,129,300}\n\
         function show() local n=0 for i=0x6000,0x7fff,4 do n=rotl(n,1)^^$i end\n\
         r=r..tostr(n,true)..' '..peek(0x5f25)..'\\n' end\n\
         function draw(c) for i=1,#ps do for j=1,#ps do local x,y=ps[i],ps[j]\n\
         pset(x,y,c+i+j*16) r=r..pget(x,y) r=r..pget(y,x+1) end end show() end\n\
         cls(1) draw(0) camera(-3,5) draw(3) clip(10,20,100,60) draw(5) pal(6,9) palt(3,false) draw(-2)\n\
         fillp(0x5a5a) draw(1) fillp(0x5a5a.8) draw(2) fillp() camera(120,-120) clip() draw(7)\n\
         poke(0x5f22,200) draw(8) pset(1,2) pset('3',4,5) r=r..pget(1)..pget('3',4) show()",
    );
    assert!(output.contains(' '), "{output}");
}

/// Any upper bit of a palette entry hides the color in sprites, and `pal`
/// keeps it.
#[test]
fn upper_palette_bits_are_transparent() {
    assert_eq!(
        run("r='' for x=0,7 do sset(x,0,3) sset(x,1,4) end\n\
             for b in all{0,0x10,0x20,0x80} do cls(1) poke(0x5f03,b+3) spr(0,0,0) r=r..pget(2,0)..pget(2,1)\n\
             pal(3,5) spr(0,8,0) r=r..pget(9,0) sspr(0,0,8,2,0,20,16,4) r=r..pget(4,20)..pget(4,23)..' ' end\n\
             palt(3,false) spr(0,0,0) r=r..pget(2,0)"),
        "34554 14114 14114 14114 5"
    );
}

/// The parts of a text are remembered, but each result is the cart's own.
#[test]
fn split_gives_a_new_table_each_time() {
    assert_eq!(
        run("r='' for i=1,4 do\n\
             local a,b,c=split'1,x,3',split('1,x,3',',',false),split('1,x,3',2)\n\
             r=r..a[1]+i..a[2]..#a..type(b[1])..c[2]..#split'' a[1]=9 a[2]=nil add(a,5) b[1]=0 c[2]='z'\n\
             if (i==3) for j=1,3000 do local t={j} end\n\
             end"),
        "2x3stringx,1 3x3stringx,1 4x3stringx,1 5x3stringx,1 ".replace(' ', "")
    );
}

/// Equality as a value, and `unpack` for any number of values.
#[test]
fn equality_and_unpack_agree() {
    let output = run(
        "r='' local m={__eq=function(a,b) return a.v==b.v end}\n\
         function obj(v) return setmetatable({v=v},m) end\n\
         local t,f={},function() end\n\
         local vs={1,1.5,'1','a',true,false,t,{},f,obj(1),obj(1),obj(2),print}\n\
         function eq(a,b) local e,n=a==b,a!=b r=r..(e and '=' or '.')..(n and '!' or ',') end\n\
         for i=1,14 do for j=1,14 do eq(vs[i],vs[j]) end end\n\
         function p(...) r=r..select('#',...) for i=1,select('#',...) do r=r..' '..tostr((select(i,...))) end r=r..'\\n' end\n\
         function both(u) local a,b,c=unpack(u) p(a,b,c) p(unpack(u)) p(0,unpack(u)) return unpack(u) end\n\
         p(both({})) p(both({1,2})) p(both({1,2,3,4,'x'})) p(#{unpack({1,2,3})})\n\
         local long={} for i=1,200 do long[i]=i end p(both(long)) fillp(5) fillp() p(peek2(0x5f31))",
    );
    assert!(output.ends_with("0\n"), "{output}");
}

/// Loops over `all` go without its closure, but not when it is a cart's own.
#[test]
fn all_in_loops() {
    let output = run(
        "r='' function each(t) for v in all(t) do r=r..tostr(v)..' ' if (v==2) del(t,v) add(t,7)\n\
         if (v==7 and #t>6) break\n\
         end r=r..'|' end\n\
         each({1,2,3}) each({}) each(nil) each({nil,4}) each({2,2,2}) each({5,nil,6,x=1}) each({false,1})\n\
         local it=all({8,9}) r=r..it()..it()..tostr(it())\n\
         for i=1,3 do local t={i,{i},x=i,i+1,nil,i+2} r=r..#t..t[1]..t[2][1]..t[3]..t[5] end\n\
         do local all=function(t) return next,t end for k in all({x=1}) do r=r..k end end\n\
         local old=all all=function(t) return old({t,t}) end for v in all('q') do r=r..v end\n\
         do local _ENV={all=old,r=r} for v in all({3}) do r=r..v end _ENV.all=nil g=r end",
    );
    assert!(output.ends_with("xqq"), "{output}");
}

/// Objects that move while the collector marks, a little after each frame,
/// from what it has not seen yet (`old`: it begins with the newest global) to
/// what it has.
#[test]
fn marking_in_parts_keeps_what_moves() {
    let code = "function box(v) return {v={v}} end\n\
         function cell() local c return function(v) if (v) c=v\n return c end end\n\
         old={} for i=1,1600 do old[i]=box(i) end\n\
         names,items,cells,metas,adds,raws,made={},{},{},{},{},{},{}\n\
         threads={}\n\
         for i=1,200 do names[i]={b=0} items[i]={0} cells[i]=cell() metas[i]={} adds[i]={} raws[i]={} threads[i]=cocreate(function() local v=yield() yield() return v end) coresume(threads[i]) end\n\
         k,j,held=0,0 function take() k+=1 local b=old[k] local v=b.v b.v=false return v end\n\
         function _update()\n\
         for i=1,5 do j+=1\n\
         local n,a,m,v=names[j],items[j],metas[j],take() n.b=v v=take() a[1]=v v=take() setmetatable(m,v)\n\
         add(adds[j],take()) cells[j](take()) rawset(raws[j],'raw',take())\n\
         coresume(threads[j],take()) made[#made+1]={take()}\n\
         end\n\
         for i=1,2000 do local t={i} end\n\
         end\n\
         function seen(t,n) if type(t)=='table' then for _,v in pairs(t) do n=seen(v,n) end n=seen(getmetatable(t),n) elseif type(t)=='number' then n+=t end return n end\n\
         function total() local n=0 for t in all{old,names,items,metas,adds,raws,made} do n=seen(t,n) end\n\
         for c in all(cells) do n=seen(c(),n) end for c in all(threads) do local _,v=coresume(c) n=seen(v,n) end return n end";
    let cart = || Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap();
    // How much to mark after each frame; collect when that is done, or
    // every few frames.
    let result = |player: Result<Player, String>, parts: usize| {
        let mut player = player.unwrap_or_else(|e| panic!("{e}"));
        player.vm.collect_garbage();
        player.vm.set_gc_deferred(true);
        for frame in 0..28 {
            player.frame(0).unwrap();
            let done = (0..parts).filter(|_| player.vm.prepare_collection()).count() > 0;
            if done && player.vm.gc_pending() || frame % 7 == 6 {
                player.vm.collect_garbage();
            }
        }
        let chunk = parser::parse(b"r=tostr(total(),2)").unwrap();
        player.vm.run_main(chunk).unwrap_or_else(|e| panic!("{}", e.message));
        match player.vm.global(b"r") {
            Value::Str(s) => String::from_utf8_lossy(player.vm.heap.string(s)).into_owned(),
            other => format!("{other:?}"),
        }
    };
    let whole = result(Player::new(cart()), 0);
    for parts in [1, 2, 4, 9, 20, 40, 70] {
        assert_eq!(result(Player::new(cart()), parts), whole);
        #[cfg(all(feature = "jit", target_arch = "x86"))]
        {
            let code = Box::new(kameno_gba::jit::code::HeapCode::at_host_address(1 << 20));
            assert_eq!(result(Player::with_jit(cart(), None, code), parts), whole, "translated");
        }
    }
}

/// A name that was looked for in vain is found once it is there, also in a
/// table whose list of keys is its own.
#[test]
fn missing_names_can_come_later() {
    let output = run(
        "r='' t={} t[true]=1 t[.5]=2\n\
         function get(n) return t[n] end\n\
         function go(n)\n\
         for i=1,4 do r=r..tostr(get(n))..tostr(t.late)..' ' end\n\
         t[n]=n\n\
         for i=1,2 do r=r..tostr(get(n))..tostr(t.late)..' ' end\n\
         end\n\
         go('a') go('b') t.late=3 go('c') t.late=nil go('d')",
    );
    let part = |n: &str, late: &str| format!("[nil]{late} ").repeat(4) + &format!("{n}{late} ").repeat(2);
    assert_eq!(output, part("a", "[nil]") + &part("b", "[nil]") + &part("c", "3") + &part("d", "[nil]"));
}

/// Natives and operators that generated code has short ways for, at values
/// and places where those could go wrong.
#[test]
fn short_ways_agree() {
    let output = run(
        "r='' function p(...) for v in all({...}) do r=r..tostr(v,true)..' ' end r=r..'\\n' end\n\
         ns={0,1,-1,.5,-.5,2.75,-2.75,3,127,128,32767.99,-32768,0x.0001,-0x.0001,300}\n\
         function mids(a,b,c) return mid(a,b,c) end\n\
         poke(0x2000,7) poke(0x3007,0x81) poke(0x1000,9) poke(0,0x5a)\n\
         for i=1,#ns do for j=1,#ns do\n\
         local a,b=ns[i],ns[j]\n\
         p(min(a,b),max(a,b),mids(a,b,2),mids(3,a,b),band(a,b),bor(a,b),bxor(a,b),mget(a,b),sget(a,b),fget(a,b),ord('hello',b))\n\
         p(a<<b,a>>b,a>>>b,shl(a,b),shr(a,b),lshr(a,b),sub('hello',b,b),sub('hello',a,b),sub('',b,b))\n\
         if b!=0 then p(a/b,a\\b,a%b) end\n\
         end\n\
         local a=ns[i] p(flr(a),ceil(a),abs(a),sgn(a),fget(a),a/7,a\\7,a%7,a/-3,a%-3)\n\
         pal(a,i) fillp(a) p(peek(0x5f00+a%16),peek(0x5f31),peek(0x5f32),peek(0x5f33))\n\
         end\n\
         p(min(1),max(-1),flr(),flr('2.5'),abs(nil),ord('a'),ord(''),mget(0,32),mget(0,0),peek(-1),fget(7,7))\n\
         flr=function(x) return x..'!' end\n\
         p(flr(1.5))\n\
         ks={{x=1},{y=2,x=3},{z=1,y=1,x=5},{x=nil},setmetatable({},{__index={x=6}}),\n\
         setmetatable({y=1},{__index=setmetatable({},{__index={x=7}})}),setmetatable({},{__index=function() return 8 end})}\n\
         for n=1,3 do for i=1,#ks do local k=ks[i] p(k.x) if (n==2 and i<4) k.x=i*10 end end\n\
         local loop={} loop.__index=loop setmetatable(loop,loop)\n",
    );
    assert!(output.contains("1.5!"), "{output}");
}

/// Items by number and by name, at the edges of a table's array.
#[test]
fn items_agree() {
    let output = run(
        "r='' function p(...) for v in all({...}) do r=r..tostr(v)..' ' end r=r..'\\n' end\n\
         function g(t,k) return t[k] end function s(t,k,v) t[k]=v end\n\
         function many(n) if n==0 then return 1,2,3 end return many(n-1) end\n\
         function sum(...) local n=0 for v in all({...}) do n+=v end return n end\n\
         for n=1,4 do\n\
         local t={} for i=1,20 do s(t,i,i*n) end\n\
         s(t,10,nil) p(#t,g(t,9),g(t,10),g(t,11),g(t,21),g(t,0),g(t,-1),g(t,1.5))\n\
         s(t,10,5) s(t,20,nil) s(t,19,nil) p(#t,g(t,10),g(t,19),g(t,18))\n\
         s(t,21,1) s(t,20,2) s(t,19,3) p(#t,g(t,21))\n\
         for _,k in pairs({'a','b','c'}) do s(t,k,k..n) end\n\
         p(g(t,'a'),g(t,'b'),g(t,'zz')) s(t,'b',nil) p(g(t,'b')) s(t,'b',n) p(g(t,'b'))\n\
         local c=0 for k,v in pairs(t) do c+=1 end p(c)\n\
         local u={a=1,b=2} u.a=nil u.a=3 u.b=nil c=0 for k,v in pairs(u) do c+=1 end p(c,u.a,u.b)\n\
         local m=setmetatable({x=1},{__index=function(_,k) return k..'?' end,__newindex=function(t,k,v) rawset(t,k,v*2) end})\n\
         p(g(m,'x'),g(m,'y'),g(m,3)) s(m,1,5) s(m,2,6) s(m,'y',7) s(m,'x',8) p(g(m,1),g(m,2),g(m,'y'),g(m,'x'))\n\
         m.x=nil p(m.x) m.x=4 p(m.x)\n\
         p(many(5)) p(sum(many(3))) local a,b,c,d=many(2) p(a,b,c,d) p(9,many(4)) p((many(1)))\n\
         end\n",
    );
    assert!(output.contains("9 1 2 3"), "{output}");
}

#[test]
fn memory_above_the_middle() {
    assert_eq!(
        run("poke(0x8000,7) poke2(0xc000,0x1234) poke4(0xfffc,0x1.8) poke(36352,9)
             memcpy(0x9000,0x8000,1) memset(0xa000,3,2)
             r=''
             for i=1,2 do r=r..@0x8000 ..' '..%0xc000 ..' '..$0xfffc ..' '..peek(36352)..' '..peek(0x9000)..' '..@0xa001 ..' ' end"),
        "7 4660 1.5 9 7 3 7 4660 1.5 9 7 3 "
    );
}

#[test]
fn moved_sheet_screen_and_map() {
    assert_eq!(
        run("r='' function p(v) r=r..tostr(v)..' ' end
             for i=1,3 do
               poke(0x8000,0x21) sset(0,0,5) mset(1,1,8) pset(3,0,4)
               p(sget(0,0)) p(mget(1,1)) p(pget(3,0))
               poke(0x5f54,0x80) p(sget(0,0)) p(sget(1,0)) spr(0,8,8) p(pget(8,8))
               poke(0x5f56,0xfe,32) mset(1,1,6) p(@0xfe21) p(mget(1,1)) p(mget(32,0)) p(mget(0,15)) p(mget(0,16))
               poke(0x5f55,0x90) pset(3,0,2) p(@0x9001) p(pget(3,0))
               poke(0x5f54,0,0x60,0x20,0x80) p(sget(0,0)) p(mget(1,1)) p(pget(3,0)) r=r..'/' cls()
             end"),
        "5 8 4 1 2 1 6 6 0 0 0 32 2 5 8 4 /".repeat(3)
    );
}

#[test]
fn values_from_outside() {
    assert_eq!(
        run("r='' for i=1,2 do r=r..sget(-1,0)..mget(0,99)..pget(200,0) poke(0x5f59,3,4,5) poke(0x5f36,0x10)
             r=r..sget(-1,0)..mget(0,99)..pget(200,0)..' ' poke(0x5f36,0) end"),
        "000345 000345 "
    );
}

#[test]
fn bit_planes_and_inverted_shapes() {
    assert_eq!(
        run("r='' for i=1,2 do cls(3) poke(0x5f5e,0b10001000) circfill(9,9,4,8) rectfill(20,9,25,9,8) pset(30,0,15) poke(0x5f5e,0xff)
             r=r..pget(9,9)..pget(9,1)..' '..pget(21,9)..pget(26,9)..' '..pget(30,0)..' '
             cls(1) poke(0x5f34,2) circfill(64,64,10,0x1807) poke(0x5f34,0)
             r=r..pget(64,64)..pget(0,0)..pget(127,64)..pget(64,53)..pget(64,54)..' ' end"),
        "113 113 11 17771 113 113 11 17771 "
    );
}

#[test]
fn palettes_reset_one_by_one() {
    assert_eq!(
        run("r='' for i=1,2 do pal(0,7) pal(3,4) pal(5,6,1) palt(2,true) pal(1) r=r..@0x5f03 ..@0x5f15 ..' ' pal(0) r=r..@0x5f03 ..@0x5f02 ..@0x5f00 ..' ' end"),
        "45 3216 45 3216 "
    );
}

#[test]
fn clearing_ends_the_clip() {
    assert_eq!(run("clip(0,0,4,4) cls() pset(100,100,7) r=tostr(pget(100,100))"), "7");
}

#[test]
fn fill_patterns_on_sprites() {
    assert_eq!(
        run("sset(8,0,12) sset(9,0,12) pal(12,0x87,2) fillp(0b0101111111111111.01) spr(1,0,0) r=pget(0,0)..' '..pget(1,0)
             fillp(0b0101111111111111.11) cls() spr(1,0,0) r=r..' '..pget(0,0)..pget(1,0)
             fillp(0b0101111111111111.001) rectfill(0,0,1,0,12) r=r..' '..pget(0,0)..pget(1,0)"),
        "7 8 70 78"
    );
}

#[test]
fn the_smaller_screen() {
    let mut machine = kameno_pico8::Machine::new(&Cart::empty());
    machine.pset(5, 6, 9);
    let pixel = |machine: &kameno_pico8::Machine, x: usize, y: usize| {
        let mut out = [0; 0x2000];
        machine.copy_screen(&mut out);
        out[y * 64 + x / 2] >> (x % 2 * 4) & 15
    };
    assert_eq!(pixel(&machine, 5, 6), 9);
    machine.poke(0x5f2c, 3);
    assert_eq!([pixel(&machine, 10, 12), pixel(&machine, 11, 13), pixel(&machine, 5, 6)], [9, 9, 0]);
}

#[test]
fn a_cart_loads_another_and_goes_back() {
    let cart = |code: &str| {
        let mut cart = Cart::empty();
        cart.code = code.as_bytes().to_vec();
        cart
    };
    let first = "if @0x4300==1 then r='back '..stat(6)..'.'..@0x9000 else poke(0x4300,1) poke(0,5) poke(0x5f54,3) load('#dir/two.p8','menu','hello') r='not here' end";
    let mut player = Player::new(cart(first)).unwrap();
    player.frame(0).unwrap();
    let next = player.take_handover().unwrap();
    assert_eq!(next.files(), ["two.p8.png", "two.p8"]);
    let mut player = Player::after(cart("a=stat(6)..@0x4300 ..@0 ..@0x5f54 poke(0x9000,7) function _update() extcmd('breadcrumb') end"), Some(next)).unwrap();
    assert_eq!(text(&player, "a"), "hello100");
    player.frame(0).unwrap();
    let back = player.take_handover().unwrap();
    assert!(back.name.is_empty());
    let mut player = Player::after(cart(first), Some(back)).unwrap();
    assert_eq!(text(&player, "r"), "back hello.7");
    player.frame(0).unwrap();
    assert!(player.take_handover().is_none());
}

#[test]
fn lines_go_on_from_the_last() {
    assert_eq!(run("line() line(5,5,8) r=pget(5,5) line(8,5) line(8,9,7) r=r..pget(5,5)..pget(8,5)..pget(8,9)..pget(0,0)"), "08770");
}

#[test]
fn lists_with_gaps_are_as_long_as_in_lua() {
    assert_eq!(
        run("local a,b={5,6,nil,0},{} for k,v in next,a do b[k]=v end
             local c={} c[1]=1 c[2]=1 c[8]=1 local d={} d[4]=4 d[2]=2 d[3]=3
             r=#a..#b..select('#',unpack(b))..#c..#d..d[2]..d[3]..d[4] b[4]=nil r=r..#b d[1]=1 r=r..#d"),
        "4442423424"
    );
}

#[test]
fn numbers_are_text_to_split_and_ord() {
    assert_eq!(run("r=split(115)[1]..'|'..#split(115)..'|'..ord(7)..'|'..split(1.5,'.')[2]"), "115|1|55|5");
}

#[test]
fn items_can_be_removed_while_visited() {
    assert_eq!(run("t={1,2,3,4,x=5} n=0 for k in pairs(t) do t[k]=nil n+=1 end r=n..'|'..tostr(next(t))"), "5|[nil]");
}

#[test]
fn saved_numbers_are_there_from_the_start() {
    let mut cart = Cart::empty();
    cart.code = b"r=''..@0x5e02 cartdata('x') r=r..@0x5e02 function _init() poke(0x5e03,9) end".to_vec();
    let mut saved = [0; 256];
    saved[2] = 5;
    let mut player = Player::after(cart, Some(kameno_pico8::Handover::saved(&saved))).unwrap();
    assert_eq!(text(&player, "r"), "55");
    assert_eq!(player.vm.machine.cart_data_bytes()[2..4], [5, 9]);
}

#[test]
fn fields_looked_up_by_a_function() {
    assert_eq!(
        run("lookup={} function lookup.__index(self,i) return self.base[i] end
             root={hp=3} function root.name(self) return 'n'..self.hp..self.own end
             kind=setmetatable({base=root,w=4},lookup) wide=setmetatable({base=kind,w=9,extra=1},lookup)
             r='' for i=1,4 do for k in all{kind,wide} do
               local o=setmetatable({base=k,own=i},lookup) if i>2 then o.hp=7 end
               r=r..o:name()..o.w..tostr(o.none)..tostr(o['w'])..' '
             end end"),
        "n314[nil]4 n319[nil]9 n324[nil]4 n329[nil]9 n734[nil]4 n739[nil]9 n744[nil]4 n749[nil]9 "
    );
    // Not only a look elsewhere, a table that changes, and none at all.
    assert_eq!(
        run("m={__index=function(t,k) n=(n or 0)+1 return t.base[k] end} o=setmetatable({base={a=1}},m) r=o.a..o.a..n
             l={__index=function(t,k) return t.base[k] end} p=setmetatable({base={a=1}},l)
             for i=1,3 do r=r..p.a p.base={a=i+1} end p.base='xy' r=r..tostr(p[2])"),
        "112123y"
    );
}

#[test]
fn comparing_tables_with_metatables() {
    assert_eq!(
        run("m={} m.__index=m m.x=1 a=setmetatable({},m) b=setmetatable({},m) r='' f=function() end g=function() end
             for i=1,4 do
               if i==3 then m.__eq=function(p,q) return p.x==q.x end end
               if a==b then r=r..'=' else r=r..'-' end if a~=b then r=r..'-' else r=r..'=' end
               r=r..tostr(a==b)..tostr({}==a)..tostr(a==m)..tostr(f==g)..tostr(a==a)
               if f==g then r=r..'?' end if a==nil then r=r..'?' end
             end"),
        "--falsefalsefalsefalsetrue--falsefalsefalsefalsetrue==truefalsetruefalsetrue==truefalsetruefalsetrue"
    );
}

/// Rectangles in translated code: corners in any order, camera and clip,
/// colors from the pen, and patterns, which the native draws.
#[test]
fn rectangles_cover_what_they_should() {
    assert_eq!(
        run("cls(1) srand(3) shadow={} for i=0,1023 do shadow[i]=1 end bad=0 seen={}
             for i=1,400 do
               local x,y,w,h=rnd(180)-30,rnd(180)-30,rnd(40),rnd(6)
               if i%7==0 then w=300 end if i%11==0 then w=-w end if i%5==0 then h=-20 end if i%13==0 then w=0 h=0 end
               local cx,cy=flr(rnd(9))-4,flr(rnd(9))-4 camera(cx,cy)
               local l,t,r,b=0,0,128,128
               if i%3==0 then l,t,r,b=9,20,90,101 clip(l,t,r-l,b-t) else clip() end
               pal(3,i%16) local c=i%23 local p=i%17==0 if p then fillp(0xffff) end
               if i%2==0 then rectfill(x,y,x+w,y+h,c) else color(c) rectfill(x,y,x+w,y+h) end
               fillp()
               local x0,x1=flr(min(x,x+w))-cx,flr(max(x,x+w))-cx local y0,y1=flr(min(y,y+h))-cy,flr(max(y,y+h))-cy
               camera() c=p and c\\16 or c%16 if c==3 then c=i%16 end
               for k=0,1023 do local u,v=(k*37)%128,k\\8
                 if u>=x0 and u<=x1 and v>=y0 and v<=y1 and u>=l and u<r and v>=t and v<b then shadow[k]=c seen[c]=true end
                 if pget(u,v)~=shadow[k] then bad+=1 end end
             end r=bad..' '..#seen"),
        "0 15"
    );
}

/// New whole numbers as keys, in the order they come, that stay out of the
/// array part or go into it.
#[test]
fn numbers_become_keys_in_order() {
    let list = "local function show(t) local s='#'..#t for k,v in pairs(t) do s..=' '..k..'='..tostr(v) end return s end r=''";
    assert_eq!(
        run(&format!("{list} for from in all{{40,2,9}} do local t={{}} for y=from,from+11 do t[y]=y*2 end t[from]=nil t[from+3]='x' r..=show(t)..'/' end")),
        run(&format!("{list} for from in all{{40,2,9}} do local t={{}} for y=from,from+11 do rawset(t,y,y*2) end rawset(t,from,nil) rawset(t,from+3,'x') r..=show(t)..'/' end")),
    );
    // Copies of a table's own list, other keys between, a metatable, and
    // values that the collector must keep.
    let steps = "for i=1,300 do local t={} for j=0,20 do local k=(i*7+j*(i%5+1))%90 if t[k] then t[k]={t[k][1]+1} else t[k]={j} end
         if i%4==0 and j==9 then t.name=i t[-k]=j t[k+.5]=j end if i%9==0 and j==12 then setmetatable(t,{__newindex=function(t,k,v) rawset(t,k,{99}) end}) end end
         keep=t for k,v in pairs(t) do if k~='name' then h=(h*31+k+(type(v)=='table' and v[1] or v))%997 end end h=(h+#t)%997 end r=''..h";
    assert_eq!(run(&format!("h=0 {steps}")), run(&format!("h=0 {}", steps.replace("t[k]={j}", "rawset(t,k,getmetatable(t) and {99} or {j})"))));
    // Lists of values, also with nils and more than there was room for.
    assert_eq!(
        run("r='' for i=1,3 do local a,n={i,i+1},nil local b={a,n,i,{n,n}} local c={i,x=2,i*2,unpack(a)} r..=#a..#b..b[3]..#b[4]..#c..c[4]..' ' end"),
        "241042 242043 243044 "
    );
}
