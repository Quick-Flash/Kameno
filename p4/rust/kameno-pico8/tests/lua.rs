/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Interpreter behavior: each script sets `r` to a string to check.

use kameno_pico8::value::Value;
use kameno_pico8::{Cart, Player, parser};

fn run(code: &str) -> String {
    let cart = Cart::from_p8(&format!("__lua__\n{code}\n")).unwrap();
    let player = Player::new(cart).unwrap_or_else(|e| panic!("{e}"));
    match player.vm.global(b"r") {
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
