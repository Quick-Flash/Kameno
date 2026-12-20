/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Measure host stack per Lua call level: `stackdepth`.

use kameno_pico8::vm::{Args, Result, Vm};
use kameno_pico8::{Cart, Fix, Machine, api, parser};

fn sp(vm: &mut Vm, _: Args) -> Result<usize> {
    let marker = 0u8;
    let address = core::ptr::addr_of!(marker) as usize;
    vm.ret_num(Fix(address as i32))
}

fn main() {
    let code = "function f(n) if n>0 then local t={} return f(n-1)+1 end return sp() end
function g(n) for i=1,1 do if n>0 then return g(n-1) end end return sp() end
function h(o) if o.n>0 then o.n-=1 return o:m() end return sp() end
a=sp() b=f(50) c=g(50) o={n=50,m=h} d=o:m()
printh((a-b)/50) printh((a-c)/50) printh((a-d)/50)";
    let cart = Cart::from_p8("").unwrap();
    let mut vm = Vm::new(Machine::new(&cart));
    api::register(&mut vm);
    vm.register("sp", sp);
    vm.register("printh", |vm, args| {
        println!("bytes per level: {}", vm.num(args, 0).to_f64());
        Ok(0)
    });
    vm.run_main(parser::parse(code.as_bytes()).unwrap()).unwrap();
}
