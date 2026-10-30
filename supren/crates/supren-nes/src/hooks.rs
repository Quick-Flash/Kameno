/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Mapper hooks as enums instead of function pointers: each slot of
//! `nes_mapper_t` names the function a mapper's `init` installed, and
//! `call` dispatches to it directly, so the panic prover can follow the
//! call. Variants are gated like their mapper modules.
//!
//! Built from the mapper install sites: a mapper that installs a new
//! function needs a variant here.

// A build without any mapper that installs a hook leaves its enum empty, and
// its `call` then has no unsafe call in it.
#![allow(unused_unsafe)]

use crate::nes::nes;

/// What `nes_mapper_t::mapper_init` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InitHook {
    #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
    M0Init,
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    M1Init,
    #[cfg(feature = "mapper-all")]
    M10Init,
    #[cfg(feature = "mapper-all")]
    M101Init,
    #[cfg(feature = "mapper-all")]
    M104Init,
    #[cfg(feature = "mapper-all")]
    M105Init,
    #[cfg(feature = "mapper-all")]
    M107Init,
    #[cfg(feature = "mapper-all")]
    M11Init,
    #[cfg(feature = "mapper-all")]
    M111Init,
    #[cfg(feature = "mapper-all")]
    M112Init,
    #[cfg(feature = "mapper-all")]
    M113Init,
    #[cfg(feature = "mapper-all")]
    M114Init,
    #[cfg(feature = "mapper-all")]
    M115Init,
    #[cfg(feature = "mapper-all")]
    M116Init,
    #[cfg(feature = "mapper-all")]
    M117Init,
    #[cfg(feature = "mapper-all")]
    M118Init,
    #[cfg(feature = "mapper-all")]
    M119Init,
    #[cfg(feature = "mapper-all")]
    M12Init,
    #[cfg(feature = "mapper-all")]
    M121Init,
    #[cfg(feature = "mapper-all")]
    M13Init,
    #[cfg(feature = "mapper-all")]
    M132Init,
    #[cfg(feature = "mapper-all")]
    M133Init,
    #[cfg(feature = "mapper-all")]
    M136Init,
    #[cfg(feature = "mapper-all")]
    M137Init,
    #[cfg(feature = "mapper-all")]
    M138Init,
    #[cfg(feature = "mapper-all")]
    M139Init,
    #[cfg(feature = "mapper-all")]
    M140Init,
    #[cfg(feature = "mapper-all")]
    M141Init,
    #[cfg(feature = "mapper-all")]
    M142Init,
    #[cfg(feature = "mapper-all")]
    M143Init,
    #[cfg(feature = "mapper-all")]
    M144Init,
    #[cfg(feature = "mapper-all")]
    M145Init,
    #[cfg(feature = "mapper-all")]
    M146Init,
    #[cfg(feature = "mapper-all")]
    M147Init,
    #[cfg(feature = "mapper-all")]
    M148Init,
    #[cfg(feature = "mapper-all")]
    M149Init,
    #[cfg(feature = "mapper-all")]
    M15Init,
    #[cfg(feature = "mapper-all")]
    M150Init,
    #[cfg(feature = "mapper-all")]
    M151Init,
    #[cfg(feature = "mapper-all")]
    M152Init,
    #[cfg(feature = "mapper-all")]
    M153Init,
    #[cfg(feature = "mapper-all")]
    M154Init,
    #[cfg(feature = "mapper-all")]
    M155Init,
    #[cfg(feature = "mapper-all")]
    M158Init,
    #[cfg(feature = "mapper-all")]
    M159Init,
    #[cfg(feature = "mapper-all")]
    M16Init,
    #[cfg(feature = "mapper-all")]
    M162Init,
    #[cfg(feature = "mapper-all")]
    M163Init,
    #[cfg(feature = "mapper-all")]
    M164Init,
    #[cfg(feature = "mapper-all")]
    M165Init,
    #[cfg(feature = "mapper-all")]
    M166Init,
    #[cfg(feature = "mapper-all")]
    M167Init,
    #[cfg(feature = "mapper-all")]
    M168Init,
    #[cfg(feature = "mapper-all")]
    M17Init,
    #[cfg(feature = "mapper-all")]
    M171Init,
    #[cfg(feature = "mapper-all")]
    M172Init,
    #[cfg(feature = "mapper-all")]
    M173Init,
    #[cfg(feature = "mapper-all")]
    M175Init,
    #[cfg(feature = "mapper-all")]
    M176Init,
    #[cfg(feature = "mapper-all")]
    M177Init,
    #[cfg(feature = "mapper-all")]
    M178Init,
    #[cfg(feature = "mapper-all")]
    M179Init,
    #[cfg(feature = "mapper-all")]
    M18Init,
    #[cfg(feature = "mapper-all")]
    M180Init,
    #[cfg(feature = "mapper-all")]
    M184Init,
    #[cfg(feature = "mapper-all")]
    M185Init,
    #[cfg(feature = "mapper-all")]
    M187Init,
    #[cfg(feature = "mapper-all")]
    M188Init,
    #[cfg(feature = "mapper-all")]
    M189Init,
    #[cfg(feature = "mapper-all")]
    M19Init,
    #[cfg(feature = "mapper-all")]
    M190Init,
    #[cfg(feature = "mapper-all")]
    M191Init,
    #[cfg(feature = "mapper-all")]
    M192Init,
    #[cfg(feature = "mapper-all")]
    M193Init,
    #[cfg(feature = "mapper-all")]
    M194Init,
    #[cfg(feature = "mapper-all")]
    M195Init,
    #[cfg(feature = "mapper-all")]
    M196Init,
    #[cfg(feature = "mapper-all")]
    M197Init,
    #[cfg(feature = "mapper-all")]
    M198Init,
    #[cfg(feature = "mapper-all")]
    M199Init,
    #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
    M2Init,
    #[cfg(feature = "mapper-all")]
    M200Init,
    #[cfg(feature = "mapper-all")]
    M201Init,
    #[cfg(feature = "mapper-all")]
    M202Init,
    #[cfg(feature = "mapper-all")]
    M203Init,
    #[cfg(feature = "mapper-all")]
    M204Init,
    #[cfg(feature = "mapper-all")]
    M205Init,
    #[cfg(feature = "mapper-all")]
    M206Init,
    #[cfg(feature = "mapper-all")]
    M207Init,
    #[cfg(feature = "mapper-all")]
    M208Init,
    #[cfg(feature = "mapper-all")]
    M209Init,
    #[cfg(feature = "mapper-all")]
    M21Init,
    #[cfg(feature = "mapper-all")]
    M210Init,
    #[cfg(feature = "mapper-all")]
    M211Init,
    #[cfg(feature = "mapper-all")]
    M212Init,
    #[cfg(feature = "mapper-all")]
    M215Init,
    #[cfg(feature = "mapper-all")]
    M22Init,
    #[cfg(feature = "mapper-all")]
    M221Init,
    #[cfg(feature = "mapper-all")]
    M225Init,
    #[cfg(feature = "mapper-all")]
    M226Init,
    #[cfg(feature = "mapper-all")]
    M227Init,
    #[cfg(feature = "mapper-all")]
    M228Init,
    #[cfg(feature = "mapper-all")]
    M229Init,
    #[cfg(feature = "mapper-all")]
    M23Init,
    #[cfg(feature = "mapper-all")]
    M230Init,
    #[cfg(feature = "mapper-all")]
    M231Init,
    #[cfg(feature = "mapper-all")]
    M232Init,
    #[cfg(feature = "mapper-all")]
    M233Init,
    #[cfg(feature = "mapper-all")]
    M234Init,
    #[cfg(feature = "mapper-all")]
    M235Init,
    #[cfg(feature = "mapper-all")]
    M24Init,
    #[cfg(feature = "mapper-all")]
    M240Init,
    #[cfg(feature = "mapper-all")]
    M241Init,
    #[cfg(feature = "mapper-all")]
    M242Init,
    #[cfg(feature = "mapper-all")]
    M243Init,
    #[cfg(feature = "mapper-all")]
    M244Init,
    #[cfg(feature = "mapper-all")]
    M245Init,
    #[cfg(feature = "mapper-all")]
    M246Init,
    #[cfg(feature = "mapper-all")]
    M247Init,
    #[cfg(feature = "mapper-all")]
    M249Init,
    #[cfg(feature = "mapper-all")]
    M25Init,
    #[cfg(feature = "mapper-all")]
    M250Init,
    #[cfg(feature = "mapper-all")]
    M251Init,
    #[cfg(feature = "mapper-all")]
    M252Init,
    #[cfg(feature = "mapper-all")]
    M253Init,
    #[cfg(feature = "mapper-all")]
    M254Init,
    #[cfg(feature = "mapper-all")]
    M255Init,
    #[cfg(feature = "mapper-all")]
    M26Init,
    #[cfg(feature = "mapper-all")]
    M28Init,
    #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
    M3Init,
    #[cfg(feature = "mapper-all")]
    M30Init,
    #[cfg(feature = "mapper-all")]
    M31Init,
    #[cfg(feature = "mapper-all")]
    M32Init,
    #[cfg(feature = "mapper-all")]
    M33Init,
    #[cfg(feature = "mapper-all")]
    M34Init,
    #[cfg(feature = "mapper-all")]
    M36Init,
    #[cfg(feature = "mapper-all")]
    M37Init,
    #[cfg(feature = "mapper-all")]
    M38Init,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    M4Init,
    #[cfg(feature = "mapper-all")]
    M40Init,
    #[cfg(feature = "mapper-all")]
    M41Init,
    #[cfg(feature = "mapper-all")]
    M42Init,
    #[cfg(feature = "mapper-all")]
    M44Init,
    #[cfg(feature = "mapper-all")]
    M45Init,
    #[cfg(feature = "mapper-all")]
    M46Init,
    #[cfg(feature = "mapper-all")]
    M47Init,
    #[cfg(feature = "mapper-all")]
    M48Init,
    #[cfg(feature = "mapper-all")]
    M49Init,
    #[cfg(feature = "mapper-all")]
    M5Init,
    #[cfg(feature = "mapper-all")]
    M50Init,
    #[cfg(feature = "mapper-all")]
    M51Init,
    #[cfg(feature = "mapper-all")]
    M52Init,
    #[cfg(feature = "mapper-all")]
    M57Init,
    #[cfg(feature = "mapper-all")]
    M58Init,
    #[cfg(feature = "mapper-all")]
    M6Init,
    #[cfg(feature = "mapper-all")]
    M60Init,
    #[cfg(feature = "mapper-all")]
    M61Init,
    #[cfg(feature = "mapper-all")]
    M62Init,
    #[cfg(feature = "mapper-all")]
    M64Init,
    #[cfg(feature = "mapper-all")]
    M65Init,
    #[cfg(feature = "mapper-all")]
    M66Init,
    #[cfg(feature = "mapper-all")]
    M67Init,
    #[cfg(feature = "mapper-all")]
    M68Init,
    #[cfg(feature = "mapper-all")]
    M69Init,
    #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
    M7Init,
    #[cfg(feature = "mapper-all")]
    M70Init,
    #[cfg(feature = "mapper-all")]
    M71Init,
    #[cfg(feature = "mapper-all")]
    M72Init,
    #[cfg(feature = "mapper-all")]
    M73Init,
    #[cfg(feature = "mapper-all")]
    M74Init,
    #[cfg(feature = "mapper-all")]
    M75Init,
    #[cfg(feature = "mapper-all")]
    M76Init,
    #[cfg(feature = "mapper-all")]
    M77Init,
    #[cfg(feature = "mapper-all")]
    M78Init,
    #[cfg(feature = "mapper-all")]
    M79Init,
    #[cfg(feature = "mapper-all")]
    M8Init,
    #[cfg(feature = "mapper-all")]
    M80Init,
    #[cfg(feature = "mapper-all")]
    M81Init,
    #[cfg(feature = "mapper-all")]
    M82Init,
    #[cfg(feature = "mapper-all")]
    M83Init,
    #[cfg(feature = "mapper-all")]
    M85Init,
    #[cfg(feature = "mapper-all")]
    M86Init,
    #[cfg(feature = "mapper-all")]
    M87Init,
    #[cfg(feature = "mapper-all")]
    M88Init,
    #[cfg(feature = "mapper-all")]
    M89Init,
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    M9Init,
    #[cfg(feature = "mapper-all")]
    M90Init,
    #[cfg(feature = "mapper-all")]
    M91Init,
    #[cfg(feature = "mapper-all")]
    M92Init,
    #[cfg(feature = "mapper-all")]
    M93Init,
    #[cfg(feature = "mapper-all")]
    M94Init,
    #[cfg(feature = "mapper-all")]
    M95Init,
    #[cfg(feature = "mapper-all")]
    M96Init,
    #[cfg(feature = "mapper-all")]
    M97Init,
    #[cfg(feature = "mapper-all")]
    M99Init,
}

impl InitHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes) {
        unsafe {
            match self {
                #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
                Self::M0Init => crate::nes_mapper::nes_mapper0::nes_mapper_init(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
                Self::M1Init => crate::nes_mapper::nes_mapper1::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M10Init => crate::nes_mapper::nes_mapper10::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M101Init => crate::nes_mapper::nes_mapper101::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M104Init => crate::nes_mapper::nes_mapper104::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M105Init => crate::nes_mapper::nes_mapper105::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M107Init => crate::nes_mapper::nes_mapper107::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M11Init => crate::nes_mapper::nes_mapper11::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M111Init => crate::nes_mapper::nes_mapper111::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M112Init => crate::nes_mapper::nes_mapper112::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M113Init => crate::nes_mapper::nes_mapper113::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M114Init => crate::nes_mapper::nes_mapper114::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M115Init => crate::nes_mapper::nes_mapper115::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M116Init => crate::nes_mapper::nes_mapper116::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M117Init => crate::nes_mapper::nes_mapper117::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M118Init => crate::nes_mapper::nes_mapper118::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M119Init => crate::nes_mapper::nes_mapper119::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M12Init => crate::nes_mapper::nes_mapper12::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M121Init => crate::nes_mapper::nes_mapper121::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M13Init => crate::nes_mapper::nes_mapper13::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M132Init => crate::nes_mapper::nes_mapper132::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M133Init => crate::nes_mapper::nes_mapper133::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M136Init => crate::nes_mapper::nes_mapper136::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M137Init => crate::nes_mapper::nes_mapper137::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M138Init => crate::nes_mapper::nes_mapper138::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M139Init => crate::nes_mapper::nes_mapper139::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M140Init => crate::nes_mapper::nes_mapper140::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M141Init => crate::nes_mapper::nes_mapper141::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M142Init => crate::nes_mapper::nes_mapper142::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M143Init => crate::nes_mapper::nes_mapper143::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M144Init => crate::nes_mapper::nes_mapper144::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M145Init => crate::nes_mapper::nes_mapper145::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M146Init => crate::nes_mapper::nes_mapper146::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M147Init => crate::nes_mapper::nes_mapper147::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M148Init => crate::nes_mapper::nes_mapper148::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M149Init => crate::nes_mapper::nes_mapper149::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M15Init => crate::nes_mapper::nes_mapper15::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M150Init => crate::nes_mapper::nes_mapper150::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M151Init => crate::nes_mapper::nes_mapper151::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M152Init => crate::nes_mapper::nes_mapper152::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M153Init => crate::nes_mapper::nes_mapper153::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M154Init => crate::nes_mapper::nes_mapper154::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M155Init => crate::nes_mapper::nes_mapper155::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M158Init => crate::nes_mapper::nes_mapper158::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M159Init => crate::nes_mapper::nes_mapper159::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M16Init => crate::nes_mapper::nes_mapper16::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M162Init => crate::nes_mapper::nes_mapper162::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M163Init => crate::nes_mapper::nes_mapper163::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M164Init => crate::nes_mapper::nes_mapper164::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M165Init => crate::nes_mapper::nes_mapper165::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M166Init => crate::nes_mapper::nes_mapper166::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M167Init => crate::nes_mapper::nes_mapper167::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M168Init => crate::nes_mapper::nes_mapper168::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M17Init => crate::nes_mapper::nes_mapper17::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M171Init => crate::nes_mapper::nes_mapper171::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M172Init => crate::nes_mapper::nes_mapper172::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M173Init => crate::nes_mapper::nes_mapper173::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M175Init => crate::nes_mapper::nes_mapper175::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M176Init => crate::nes_mapper::nes_mapper176::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M177Init => crate::nes_mapper::nes_mapper177::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M178Init => crate::nes_mapper::nes_mapper178::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M179Init => crate::nes_mapper::nes_mapper179::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M18Init => crate::nes_mapper::nes_mapper18::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M180Init => crate::nes_mapper::nes_mapper180::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M184Init => crate::nes_mapper::nes_mapper184::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M185Init => crate::nes_mapper::nes_mapper185::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M187Init => crate::nes_mapper::nes_mapper187::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M188Init => crate::nes_mapper::nes_mapper188::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M189Init => crate::nes_mapper::nes_mapper189::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M19Init => crate::nes_mapper::nes_mapper19::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M190Init => crate::nes_mapper::nes_mapper190::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M191Init => crate::nes_mapper::nes_mapper191::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M192Init => crate::nes_mapper::nes_mapper192::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M193Init => crate::nes_mapper::nes_mapper193::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M194Init => crate::nes_mapper::nes_mapper194::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M195Init => crate::nes_mapper::nes_mapper195::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M196Init => crate::nes_mapper::nes_mapper196::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M197Init => crate::nes_mapper::nes_mapper197::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M198Init => crate::nes_mapper::nes_mapper198::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M199Init => crate::nes_mapper::nes_mapper199::nes_mapper_init(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
                Self::M2Init => crate::nes_mapper::nes_mapper2::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M200Init => crate::nes_mapper::nes_mapper200::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M201Init => crate::nes_mapper::nes_mapper201::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M202Init => crate::nes_mapper::nes_mapper202::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M203Init => crate::nes_mapper::nes_mapper203::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M204Init => crate::nes_mapper::nes_mapper204::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M205Init => crate::nes_mapper::nes_mapper205::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M206Init => crate::nes_mapper::nes_mapper206::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M207Init => crate::nes_mapper::nes_mapper207::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M208Init => crate::nes_mapper::nes_mapper208::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M209Init => crate::nes_mapper::nes_mapper209::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M21Init => crate::nes_mapper::nes_mapper21::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M210Init => crate::nes_mapper::nes_mapper210::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M211Init => crate::nes_mapper::nes_mapper211::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M212Init => crate::nes_mapper::nes_mapper212::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M215Init => crate::nes_mapper::nes_mapper215::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M22Init => crate::nes_mapper::nes_mapper22::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M221Init => crate::nes_mapper::nes_mapper221::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M225Init => crate::nes_mapper::nes_mapper225::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M226Init => crate::nes_mapper::nes_mapper226::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M227Init => crate::nes_mapper::nes_mapper227::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M228Init => crate::nes_mapper::nes_mapper228::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M229Init => crate::nes_mapper::nes_mapper229::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M23Init => crate::nes_mapper::nes_mapper23::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M230Init => crate::nes_mapper::nes_mapper230::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M231Init => crate::nes_mapper::nes_mapper231::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M232Init => crate::nes_mapper::nes_mapper232::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M233Init => crate::nes_mapper::nes_mapper233::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M234Init => crate::nes_mapper::nes_mapper234::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M235Init => crate::nes_mapper::nes_mapper235::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M24Init => crate::nes_mapper::nes_mapper24::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M240Init => crate::nes_mapper::nes_mapper240::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M241Init => crate::nes_mapper::nes_mapper241::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M242Init => crate::nes_mapper::nes_mapper242::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M243Init => crate::nes_mapper::nes_mapper243::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M244Init => crate::nes_mapper::nes_mapper244::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M245Init => crate::nes_mapper::nes_mapper245::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M246Init => crate::nes_mapper::nes_mapper246::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M247Init => crate::nes_mapper::nes_mapper247::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M249Init => crate::nes_mapper::nes_mapper249::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M25Init => crate::nes_mapper::nes_mapper25::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M250Init => crate::nes_mapper::nes_mapper250::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M251Init => crate::nes_mapper::nes_mapper251::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M252Init => crate::nes_mapper::nes_mapper252::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M253Init => crate::nes_mapper::nes_mapper253::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M254Init => crate::nes_mapper::nes_mapper254::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M255Init => crate::nes_mapper::nes_mapper255::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M26Init => crate::nes_mapper::nes_mapper26::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M28Init => crate::nes_mapper::nes_mapper28::nes_mapper_init(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
                Self::M3Init => crate::nes_mapper::nes_mapper3::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M30Init => crate::nes_mapper::nes_mapper30::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M31Init => crate::nes_mapper::nes_mapper31::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M32Init => crate::nes_mapper::nes_mapper32::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M33Init => crate::nes_mapper::nes_mapper33::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M34Init => crate::nes_mapper::nes_mapper34::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M36Init => crate::nes_mapper::nes_mapper36::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M37Init => crate::nes_mapper::nes_mapper37::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M38Init => crate::nes_mapper::nes_mapper38::nes_mapper_init(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                Self::M4Init => crate::nes_mapper::nes_mapper4::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M40Init => crate::nes_mapper::nes_mapper40::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M41Init => crate::nes_mapper::nes_mapper41::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M42Init => crate::nes_mapper::nes_mapper42::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M44Init => crate::nes_mapper::nes_mapper44::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M45Init => crate::nes_mapper::nes_mapper45::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M46Init => crate::nes_mapper::nes_mapper46::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M47Init => crate::nes_mapper::nes_mapper47::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M48Init => crate::nes_mapper::nes_mapper48::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M49Init => crate::nes_mapper::nes_mapper49::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M5Init => crate::nes_mapper::nes_mapper5::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M50Init => crate::nes_mapper::nes_mapper50::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M51Init => crate::nes_mapper::nes_mapper51::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M52Init => crate::nes_mapper::nes_mapper52::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M57Init => crate::nes_mapper::nes_mapper57::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M58Init => crate::nes_mapper::nes_mapper58::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M6Init => crate::nes_mapper::nes_mapper6::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M60Init => crate::nes_mapper::nes_mapper60::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M61Init => crate::nes_mapper::nes_mapper61::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M62Init => crate::nes_mapper::nes_mapper62::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M64Init => crate::nes_mapper::nes_mapper64::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M65Init => crate::nes_mapper::nes_mapper65::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M66Init => crate::nes_mapper::nes_mapper66::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M67Init => crate::nes_mapper::nes_mapper67::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M68Init => crate::nes_mapper::nes_mapper68::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M69Init => crate::nes_mapper::nes_mapper69::nes_mapper_init(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
                Self::M7Init => crate::nes_mapper::nes_mapper7::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M70Init => crate::nes_mapper::nes_mapper70::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M71Init => crate::nes_mapper::nes_mapper71::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M72Init => crate::nes_mapper::nes_mapper72::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M73Init => crate::nes_mapper::nes_mapper73::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M74Init => crate::nes_mapper::nes_mapper74::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M75Init => crate::nes_mapper::nes_mapper75::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M76Init => crate::nes_mapper::nes_mapper76::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M77Init => crate::nes_mapper::nes_mapper77::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M78Init => crate::nes_mapper::nes_mapper78::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M79Init => crate::nes_mapper::nes_mapper79::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M8Init => crate::nes_mapper::nes_mapper8::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M80Init => crate::nes_mapper::nes_mapper80::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M81Init => crate::nes_mapper::nes_mapper81::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M82Init => crate::nes_mapper::nes_mapper82::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M83Init => crate::nes_mapper::nes_mapper83::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M85Init => crate::nes_mapper::nes_mapper85::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M86Init => crate::nes_mapper::nes_mapper86::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M87Init => crate::nes_mapper::nes_mapper87::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M88Init => crate::nes_mapper::nes_mapper88::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M89Init => crate::nes_mapper::nes_mapper89::nes_mapper_init(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
                Self::M9Init => crate::nes_mapper::nes_mapper9::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M90Init => crate::nes_mapper::nes_mapper90::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M91Init => crate::nes_mapper::nes_mapper91::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M92Init => crate::nes_mapper::nes_mapper92::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M93Init => crate::nes_mapper::nes_mapper93::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M94Init => crate::nes_mapper::nes_mapper94::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M95Init => crate::nes_mapper::nes_mapper95::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M96Init => crate::nes_mapper::nes_mapper96::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M97Init => crate::nes_mapper::nes_mapper97::nes_mapper_init(nes),
                #[cfg(feature = "mapper-all")]
                Self::M99Init => crate::nes_mapper::nes_mapper99::nes_mapper_init(nes),
            }
        }
    }
}

/// What `nes_mapper_t::mapper_deinit` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeinitHook {
    #[cfg(feature = "mapper-all")]
    M105Deinit,
    /// Counts teardown calls in `instance` tests.
    #[cfg(test)]
    TestCount,
}

impl DeinitHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M105Deinit => crate::nes_mapper::nes_mapper105::nes_mapper_deinit(nes),
                #[cfg(test)]
                Self::TestCount => crate::instance::tests::count_mapper_deinit(nes),
            }
        }
    }
}

/// What `nes_mapper_t::mapper_vsync` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VsyncHook {
    #[cfg(feature = "mapper-all")]
    M5Vsync,
}

impl VsyncHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M5Vsync => crate::nes_mapper::nes_mapper5::nes_mapper_vsync(nes),
            }
        }
    }
}

/// What `nes_mapper_t::mapper_hsync` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HsyncHook {
    #[cfg(feature = "mapper-all")]
    M114Hsync,
    #[cfg(feature = "mapper-all")]
    M115Hsync,
    #[cfg(feature = "mapper-all")]
    M116Hsync,
    #[cfg(feature = "mapper-all")]
    M117Hsync,
    #[cfg(feature = "mapper-all")]
    M118Hsync,
    #[cfg(feature = "mapper-all")]
    M119Hsync,
    #[cfg(feature = "mapper-all")]
    M12Hsync,
    #[cfg(feature = "mapper-all")]
    M121Hsync,
    #[cfg(feature = "mapper-all")]
    M158Hsync,
    #[cfg(feature = "mapper-all")]
    M163Hsync,
    #[cfg(feature = "mapper-all")]
    M165Hsync,
    #[cfg(feature = "mapper-all")]
    M176Hsync,
    #[cfg(feature = "mapper-all")]
    M187Hsync,
    #[cfg(feature = "mapper-all")]
    M189Hsync,
    #[cfg(feature = "mapper-all")]
    M191Hsync,
    #[cfg(feature = "mapper-all")]
    M192Hsync,
    #[cfg(feature = "mapper-all")]
    M194Hsync,
    #[cfg(feature = "mapper-all")]
    M195Hsync,
    #[cfg(feature = "mapper-all")]
    M196Hsync,
    #[cfg(feature = "mapper-all")]
    M197Hsync,
    #[cfg(feature = "mapper-all")]
    M198Hsync,
    #[cfg(feature = "mapper-all")]
    M199Hsync,
    #[cfg(feature = "mapper-all")]
    M205Hsync,
    #[cfg(feature = "mapper-all")]
    M208Hsync,
    #[cfg(feature = "mapper-all")]
    M209Hsync,
    #[cfg(feature = "mapper-all")]
    M211Hsync,
    #[cfg(feature = "mapper-all")]
    M215Hsync,
    #[cfg(feature = "mapper-all")]
    M245Hsync,
    #[cfg(feature = "mapper-all")]
    M249Hsync,
    #[cfg(feature = "mapper-all")]
    M250Hsync,
    #[cfg(feature = "mapper-all")]
    M251Hsync,
    #[cfg(feature = "mapper-all")]
    M254Hsync,
    #[cfg(feature = "mapper-all")]
    M37Hsync,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    M4Hsync,
    #[cfg(feature = "mapper-all")]
    M44Hsync,
    #[cfg(feature = "mapper-all")]
    M45Hsync,
    #[cfg(feature = "mapper-all")]
    M47Hsync,
    #[cfg(feature = "mapper-all")]
    M48Hsync,
    #[cfg(feature = "mapper-all")]
    M49Hsync,
    #[cfg(feature = "mapper-all")]
    M5Hsync,
    #[cfg(feature = "mapper-all")]
    M52Hsync,
    #[cfg(feature = "mapper-all")]
    M64Hsync,
    #[cfg(feature = "mapper-all")]
    M74Hsync,
    #[cfg(feature = "mapper-all")]
    M90Hsync,
    #[cfg(feature = "mapper-all")]
    M91Hsync,
}

impl HsyncHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M114Hsync => crate::nes_mapper::nes_mapper114::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M115Hsync => crate::nes_mapper::nes_mapper115::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M116Hsync => crate::nes_mapper::nes_mapper116::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M117Hsync => crate::nes_mapper::nes_mapper117::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M118Hsync => crate::nes_mapper::nes_mapper118::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M119Hsync => crate::nes_mapper::nes_mapper119::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M12Hsync => crate::nes_mapper::nes_mapper12::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M121Hsync => crate::nes_mapper::nes_mapper121::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M158Hsync => crate::nes_mapper::nes_mapper158::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M163Hsync => crate::nes_mapper::nes_mapper163::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M165Hsync => crate::nes_mapper::nes_mapper165::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M176Hsync => crate::nes_mapper::nes_mapper176::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M187Hsync => crate::nes_mapper::nes_mapper187::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M189Hsync => crate::nes_mapper::nes_mapper189::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M191Hsync => crate::nes_mapper::nes_mapper191::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M192Hsync => crate::nes_mapper::nes_mapper192::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M194Hsync => crate::nes_mapper::nes_mapper194::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M195Hsync => crate::nes_mapper::nes_mapper195::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M196Hsync => crate::nes_mapper::nes_mapper196::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M197Hsync => crate::nes_mapper::nes_mapper197::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M198Hsync => crate::nes_mapper::nes_mapper198::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M199Hsync => crate::nes_mapper::nes_mapper199::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M205Hsync => crate::nes_mapper::nes_mapper205::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M208Hsync => crate::nes_mapper::nes_mapper208::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M209Hsync => crate::nes_mapper::nes_mapper209::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M211Hsync => crate::nes_mapper::nes_mapper211::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M215Hsync => crate::nes_mapper::nes_mapper215::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M245Hsync => crate::nes_mapper::nes_mapper245::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M249Hsync => crate::nes_mapper::nes_mapper249::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M250Hsync => crate::nes_mapper::nes_mapper250::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M251Hsync => crate::nes_mapper::nes_mapper251::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M254Hsync => crate::nes_mapper::nes_mapper254::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M37Hsync => crate::nes_mapper::nes_mapper37::nes_mapper_hsync(nes),
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                Self::M4Hsync => crate::nes_mapper::nes_mapper4::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M44Hsync => crate::nes_mapper::nes_mapper44::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M45Hsync => crate::nes_mapper::nes_mapper45::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M47Hsync => crate::nes_mapper::nes_mapper47::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M48Hsync => crate::nes_mapper::nes_mapper48::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M49Hsync => crate::nes_mapper::nes_mapper49::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M5Hsync => crate::nes_mapper::nes_mapper5::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M52Hsync => crate::nes_mapper::nes_mapper52::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M64Hsync => crate::nes_mapper::nes_mapper64::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M74Hsync => crate::nes_mapper::nes_mapper74::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M90Hsync => crate::nes_mapper::nes_mapper90::nes_mapper_hsync(nes),
                #[cfg(feature = "mapper-all")]
                Self::M91Hsync => crate::nes_mapper::nes_mapper91::nes_mapper_hsync(nes),
            }
        }
    }
}

/// What `nes_mapper_t::mapper_state_reapply` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StateReapplyHook {
    #[cfg(feature = "mapper-all")]
    M114StateReapply,
    #[cfg(feature = "mapper-all")]
    M115StateReapply,
    #[cfg(feature = "mapper-all")]
    M117StateReapply,
    #[cfg(feature = "mapper-all")]
    M119StateReapply,
    #[cfg(feature = "mapper-all")]
    M13StateReapply,
    #[cfg(feature = "mapper-all")]
    M132StateReapply,
    #[cfg(feature = "mapper-all")]
    M142StateReapply,
    #[cfg(feature = "mapper-all")]
    M147StateReapply,
    #[cfg(feature = "mapper-all")]
    M149StateReapply,
    #[cfg(feature = "mapper-all")]
    M150StateReapply,
    #[cfg(feature = "mapper-all")]
    M153StateReapply,
    #[cfg(feature = "mapper-all")]
    M165StateReapply,
    #[cfg(feature = "mapper-all")]
    M168StateReapply,
    #[cfg(feature = "mapper-all")]
    M171StateReapply,
    #[cfg(feature = "mapper-all")]
    M176StateReapply,
    #[cfg(feature = "mapper-all")]
    M178StateReapply,
    #[cfg(feature = "mapper-all")]
    M187StateReapply,
    #[cfg(feature = "mapper-all")]
    M19StateReapply,
    #[cfg(feature = "mapper-all")]
    M191StateReapply,
    #[cfg(feature = "mapper-all")]
    M192StateReapply,
    #[cfg(feature = "mapper-all")]
    M195StateReapply,
    #[cfg(feature = "mapper-all")]
    M198StateReapply,
    #[cfg(feature = "mapper-all")]
    M199StateReapply,
    #[cfg(feature = "mapper-all")]
    M207StateReapply,
    #[cfg(feature = "mapper-all")]
    M208StateReapply,
    #[cfg(feature = "mapper-all")]
    M229StateReapply,
    #[cfg(feature = "mapper-all")]
    M230StateReapply,
    #[cfg(feature = "mapper-all")]
    M231StateReapply,
    #[cfg(feature = "mapper-all")]
    M235StateReapply,
    #[cfg(feature = "mapper-all")]
    M242StateReapply,
    #[cfg(feature = "mapper-all")]
    M244StateReapply,
    #[cfg(feature = "mapper-all")]
    M245StateReapply,
    #[cfg(feature = "mapper-all")]
    M249StateReapply,
    #[cfg(feature = "mapper-all")]
    M254StateReapply,
    #[cfg(feature = "mapper-all")]
    M255StateReapply,
    #[cfg(feature = "mapper-all")]
    M30StateReapply,
    #[cfg(feature = "mapper-all")]
    M31StateReapply,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    M4StateReapply,
    #[cfg(feature = "mapper-all")]
    M5StateReapply,
    #[cfg(feature = "mapper-all")]
    M51StateReapply,
    #[cfg(feature = "mapper-all")]
    M57StateReapply,
    #[cfg(feature = "mapper-all")]
    M6StateReapply,
    #[cfg(feature = "mapper-all")]
    M62StateReapply,
    #[cfg(feature = "mapper-all")]
    M68StateReapply,
    #[cfg(feature = "mapper-all")]
    M74StateReapply,
    #[cfg(feature = "mapper-all")]
    M77StateReapply,
    #[cfg(feature = "mapper-all")]
    M93StateReapply,
    #[cfg(feature = "mapper-all")]
    M95StateReapply,
    #[cfg(feature = "mapper-all")]
    M96StateReapply,
    #[cfg(feature = "mapper-all")]
    M99StateReapply,
}

impl StateReapplyHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M114StateReapply => {
                    crate::nes_mapper::nes_mapper114::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M115StateReapply => {
                    crate::nes_mapper::nes_mapper115::mapper115_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M117StateReapply => {
                    crate::nes_mapper::nes_mapper117::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M119StateReapply => {
                    crate::nes_mapper::nes_mapper119::mapper119_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M13StateReapply => {
                    crate::nes_mapper::nes_mapper13::mapper13_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M132StateReapply => {
                    crate::nes_mapper::nes_mapper132::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M142StateReapply => {
                    crate::nes_mapper::nes_mapper142::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M147StateReapply => {
                    crate::nes_mapper::nes_mapper147::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M149StateReapply => {
                    crate::nes_mapper::nes_mapper149::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M150StateReapply => {
                    crate::nes_mapper::nes_mapper150::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M153StateReapply => {
                    crate::nes_mapper::nes_mapper153::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M165StateReapply => {
                    crate::nes_mapper::nes_mapper165::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M168StateReapply => {
                    crate::nes_mapper::nes_mapper168::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M171StateReapply => {
                    crate::nes_mapper::nes_mapper171::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176StateReapply => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M178StateReapply => {
                    crate::nes_mapper::nes_mapper178::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M187StateReapply => {
                    crate::nes_mapper::nes_mapper187::mapper187_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M19StateReapply => {
                    crate::nes_mapper::nes_mapper19::mapper19_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M191StateReapply => {
                    crate::nes_mapper::nes_mapper191::mapper191_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M192StateReapply => {
                    crate::nes_mapper::nes_mapper192::mapper192_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M195StateReapply => {
                    crate::nes_mapper::nes_mapper195::mapper195_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M198StateReapply => {
                    crate::nes_mapper::nes_mapper198::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M199StateReapply => {
                    crate::nes_mapper::nes_mapper199::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M207StateReapply => {
                    crate::nes_mapper::nes_mapper207::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M208StateReapply => {
                    crate::nes_mapper::nes_mapper208::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M229StateReapply => {
                    crate::nes_mapper::nes_mapper229::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M230StateReapply => {
                    crate::nes_mapper::nes_mapper230::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M231StateReapply => {
                    crate::nes_mapper::nes_mapper231::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M235StateReapply => {
                    crate::nes_mapper::nes_mapper235::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M242StateReapply => {
                    crate::nes_mapper::nes_mapper242::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M244StateReapply => {
                    crate::nes_mapper::nes_mapper244::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M245StateReapply => {
                    crate::nes_mapper::nes_mapper245::mapper245_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M249StateReapply => {
                    crate::nes_mapper::nes_mapper249::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M254StateReapply => {
                    crate::nes_mapper::nes_mapper254::mapper254_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M255StateReapply => {
                    crate::nes_mapper::nes_mapper255::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M30StateReapply => {
                    crate::nes_mapper::nes_mapper30::mapper30_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M31StateReapply => {
                    crate::nes_mapper::nes_mapper31::mapper31_state_reapply(nes)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                Self::M4StateReapply => crate::nes_mapper::nes_mapper4::mapper4_state_reapply(nes),
                #[cfg(feature = "mapper-all")]
                Self::M5StateReapply => crate::nes_mapper::nes_mapper5::mapper5_state_reapply(nes),
                #[cfg(feature = "mapper-all")]
                Self::M51StateReapply => {
                    crate::nes_mapper::nes_mapper51::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M57StateReapply => {
                    crate::nes_mapper::nes_mapper57::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M6StateReapply => crate::nes_mapper::nes_mapper6::mapper6_state_reapply(nes),
                #[cfg(feature = "mapper-all")]
                Self::M62StateReapply => {
                    crate::nes_mapper::nes_mapper62::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M68StateReapply => {
                    crate::nes_mapper::nes_mapper68::mapper68_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M74StateReapply => {
                    crate::nes_mapper::nes_mapper74::mapper74_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M77StateReapply => {
                    crate::nes_mapper::nes_mapper77::mapper77_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M93StateReapply => {
                    crate::nes_mapper::nes_mapper93::mapper93_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M95StateReapply => {
                    crate::nes_mapper::nes_mapper95::mapper95_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M96StateReapply => {
                    crate::nes_mapper::nes_mapper96::nes_mapper_state_reapply(nes)
                }
                #[cfg(feature = "mapper-all")]
                Self::M99StateReapply => {
                    crate::nes_mapper::nes_mapper99::nes_mapper_state_reapply(nes)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_write` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteHook {
    Ignore,
    #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
    M0Write,
    #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
    M1Write,
    #[cfg(feature = "mapper-all")]
    M10Write,
    #[cfg(feature = "mapper-all")]
    M104Write,
    #[cfg(feature = "mapper-all")]
    M105Write,
    #[cfg(feature = "mapper-all")]
    M107Write,
    #[cfg(feature = "mapper-all")]
    M11Write,
    #[cfg(feature = "mapper-all")]
    M112Write,
    #[cfg(feature = "mapper-all")]
    M114Write,
    #[cfg(feature = "mapper-all")]
    M115Write,
    #[cfg(feature = "mapper-all")]
    M116Write,
    #[cfg(feature = "mapper-all")]
    M117Write,
    #[cfg(feature = "mapper-all")]
    M118Write,
    #[cfg(feature = "mapper-all")]
    M119Write,
    #[cfg(feature = "mapper-all")]
    M12Write,
    #[cfg(feature = "mapper-all")]
    M121Write,
    #[cfg(feature = "mapper-all")]
    M13Write,
    #[cfg(feature = "mapper-all")]
    M132Write,
    #[cfg(feature = "mapper-all")]
    M133Write,
    #[cfg(feature = "mapper-all")]
    M142Write,
    #[cfg(feature = "mapper-all")]
    M144Write,
    #[cfg(feature = "mapper-all")]
    M145Write,
    #[cfg(feature = "mapper-all")]
    M147Write,
    #[cfg(feature = "mapper-all")]
    M148Write,
    #[cfg(feature = "mapper-all")]
    M149Write,
    #[cfg(feature = "mapper-all")]
    M15Write,
    #[cfg(feature = "mapper-all")]
    M151Write,
    #[cfg(feature = "mapper-all")]
    M152Write,
    #[cfg(feature = "mapper-all")]
    M153Write,
    #[cfg(feature = "mapper-all")]
    M154Write,
    #[cfg(feature = "mapper-all")]
    M155Write,
    #[cfg(feature = "mapper-all")]
    M158Write,
    #[cfg(feature = "mapper-all")]
    M159Write,
    #[cfg(feature = "mapper-all")]
    M16Write,
    #[cfg(feature = "mapper-all")]
    M165Write,
    #[cfg(feature = "mapper-all")]
    M166Write,
    #[cfg(feature = "mapper-all")]
    M167Write,
    #[cfg(feature = "mapper-all")]
    M168Write,
    #[cfg(feature = "mapper-all")]
    M17Write,
    #[cfg(feature = "mapper-all")]
    M171Write,
    #[cfg(feature = "mapper-all")]
    M175Write,
    #[cfg(feature = "mapper-all")]
    M176Write,
    #[cfg(feature = "mapper-all")]
    M177Write,
    #[cfg(feature = "mapper-all")]
    M18Write,
    #[cfg(feature = "mapper-all")]
    M180Write,
    #[cfg(feature = "mapper-all")]
    M185Write,
    #[cfg(feature = "mapper-all")]
    M187Write,
    #[cfg(feature = "mapper-all")]
    M188Write,
    #[cfg(feature = "mapper-all")]
    M189Write,
    #[cfg(feature = "mapper-all")]
    M19Write,
    #[cfg(feature = "mapper-all")]
    M190Write,
    #[cfg(feature = "mapper-all")]
    M191Write,
    #[cfg(feature = "mapper-all")]
    M192Write,
    #[cfg(feature = "mapper-all")]
    M193Write,
    #[cfg(feature = "mapper-all")]
    M194Write,
    #[cfg(feature = "mapper-all")]
    M195Write,
    #[cfg(feature = "mapper-all")]
    M196Write,
    #[cfg(feature = "mapper-all")]
    M197Write,
    #[cfg(feature = "mapper-all")]
    M198Write,
    #[cfg(feature = "mapper-all")]
    M199Write,
    #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
    M2Write,
    #[cfg(feature = "mapper-all")]
    M200Write,
    #[cfg(feature = "mapper-all")]
    M201Write,
    #[cfg(feature = "mapper-all")]
    M202Write,
    #[cfg(feature = "mapper-all")]
    M203Write,
    #[cfg(feature = "mapper-all")]
    M204Write,
    #[cfg(feature = "mapper-all")]
    M205Write,
    #[cfg(feature = "mapper-all")]
    M206Write,
    #[cfg(feature = "mapper-all")]
    M208Write,
    #[cfg(feature = "mapper-all")]
    M209Write,
    #[cfg(feature = "mapper-all")]
    M21Write,
    #[cfg(feature = "mapper-all")]
    M210Write,
    #[cfg(feature = "mapper-all")]
    M211Write,
    #[cfg(feature = "mapper-all")]
    M212Write,
    #[cfg(feature = "mapper-all")]
    M215Write,
    #[cfg(feature = "mapper-all")]
    M22Write,
    #[cfg(feature = "mapper-all")]
    M221Write,
    #[cfg(feature = "mapper-all")]
    M225Write,
    #[cfg(feature = "mapper-all")]
    M226Write,
    #[cfg(feature = "mapper-all")]
    M227Write,
    #[cfg(feature = "mapper-all")]
    M228Write,
    #[cfg(feature = "mapper-all")]
    M229Write,
    #[cfg(feature = "mapper-all")]
    M23Write,
    #[cfg(feature = "mapper-all")]
    M230Write,
    #[cfg(feature = "mapper-all")]
    M231Write,
    #[cfg(feature = "mapper-all")]
    M232Write,
    #[cfg(feature = "mapper-all")]
    M233Write,
    #[cfg(feature = "mapper-all")]
    M235Write,
    #[cfg(feature = "mapper-all")]
    M24Write,
    #[cfg(feature = "mapper-all")]
    M241Write,
    #[cfg(feature = "mapper-all")]
    M242Write,
    #[cfg(feature = "mapper-all")]
    M244Write,
    #[cfg(feature = "mapper-all")]
    M245Write,
    #[cfg(feature = "mapper-all")]
    M246Write,
    #[cfg(feature = "mapper-all")]
    M247Write,
    #[cfg(feature = "mapper-all")]
    M249Write,
    #[cfg(feature = "mapper-all")]
    M25Write,
    #[cfg(feature = "mapper-all")]
    M250Write,
    #[cfg(feature = "mapper-all")]
    M251Write,
    #[cfg(feature = "mapper-all")]
    M252Write,
    #[cfg(feature = "mapper-all")]
    M253Write,
    #[cfg(feature = "mapper-all")]
    M254Write,
    #[cfg(feature = "mapper-all")]
    M255Write,
    #[cfg(feature = "mapper-all")]
    M26Write,
    #[cfg(feature = "mapper-all")]
    M28Write,
    #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
    M3Write,
    #[cfg(feature = "mapper-all")]
    M30Write,
    #[cfg(feature = "mapper-all")]
    M31Write,
    #[cfg(feature = "mapper-all")]
    M32Write,
    #[cfg(feature = "mapper-all")]
    M33Write,
    #[cfg(feature = "mapper-all")]
    M34Write,
    #[cfg(feature = "mapper-all")]
    M36Write,
    #[cfg(feature = "mapper-all")]
    M37Write,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    M4Write,
    #[cfg(feature = "mapper-all")]
    M40Write,
    #[cfg(feature = "mapper-all")]
    M41Write,
    #[cfg(feature = "mapper-all")]
    M42Write,
    #[cfg(feature = "mapper-all")]
    M44Write,
    #[cfg(feature = "mapper-all")]
    M45Write,
    #[cfg(feature = "mapper-all")]
    M46Write,
    #[cfg(feature = "mapper-all")]
    M47Write,
    #[cfg(feature = "mapper-all")]
    M48Write,
    #[cfg(feature = "mapper-all")]
    M49Write,
    #[cfg(feature = "mapper-all")]
    M5Write,
    #[cfg(feature = "mapper-all")]
    M51Write,
    #[cfg(feature = "mapper-all")]
    M52Write,
    #[cfg(feature = "mapper-all")]
    M57Write,
    #[cfg(feature = "mapper-all")]
    M58Write,
    #[cfg(feature = "mapper-all")]
    M6Write,
    #[cfg(feature = "mapper-all")]
    M60Write,
    #[cfg(feature = "mapper-all")]
    M61Write,
    #[cfg(feature = "mapper-all")]
    M62Write,
    #[cfg(feature = "mapper-all")]
    M64Write,
    #[cfg(feature = "mapper-all")]
    M65Write,
    #[cfg(feature = "mapper-all")]
    M66Write,
    #[cfg(feature = "mapper-all")]
    M67Write,
    #[cfg(feature = "mapper-all")]
    M68Write,
    #[cfg(feature = "mapper-all")]
    M69Write,
    #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
    M7Write,
    #[cfg(feature = "mapper-all")]
    M70Write,
    #[cfg(feature = "mapper-all")]
    M71Write,
    #[cfg(feature = "mapper-all")]
    M72Write,
    #[cfg(feature = "mapper-all")]
    M73Write,
    #[cfg(feature = "mapper-all")]
    M74Write,
    #[cfg(feature = "mapper-all")]
    M75Write,
    #[cfg(feature = "mapper-all")]
    M76Write,
    #[cfg(feature = "mapper-all")]
    M77Write,
    #[cfg(feature = "mapper-all")]
    M78Write,
    #[cfg(feature = "mapper-all")]
    M79Write,
    #[cfg(feature = "mapper-all")]
    M8Write,
    #[cfg(feature = "mapper-all")]
    M81Write,
    #[cfg(feature = "mapper-all")]
    M83Write,
    #[cfg(feature = "mapper-all")]
    M85Write,
    #[cfg(feature = "mapper-all")]
    M88Write,
    #[cfg(feature = "mapper-all")]
    M89Write,
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    M9Write,
    #[cfg(feature = "mapper-all")]
    M90Write,
    #[cfg(feature = "mapper-all")]
    M92Write,
    #[cfg(feature = "mapper-all")]
    M93Write,
    #[cfg(feature = "mapper-all")]
    M94Write,
    #[cfg(feature = "mapper-all")]
    M95Write,
    #[cfg(feature = "mapper-all")]
    M96Write,
    #[cfg(feature = "mapper-all")]
    M97Write,
}

impl WriteHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16, data: u8) {
        unsafe {
            match self {
                Self::Ignore => crate::nes_mapper::nes_mapper_write_ignore(nes, address, data),
                #[cfg(any(feature = "mapper-all", feature = "mapper0"))]
                Self::M0Write => {
                    crate::nes_mapper::nes_mapper0::nes_mapper_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper1"))]
                Self::M1Write => {
                    crate::nes_mapper::nes_mapper1::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M10Write => {
                    crate::nes_mapper::nes_mapper10::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M104Write => {
                    crate::nes_mapper::nes_mapper104::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M105Write => {
                    crate::nes_mapper::nes_mapper105::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M107Write => {
                    crate::nes_mapper::nes_mapper107::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M11Write => {
                    crate::nes_mapper::nes_mapper11::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M112Write => {
                    crate::nes_mapper::nes_mapper112::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M114Write => {
                    crate::nes_mapper::nes_mapper114::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M115Write => {
                    crate::nes_mapper::nes_mapper115::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M116Write => {
                    crate::nes_mapper::nes_mapper116::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M117Write => {
                    crate::nes_mapper::nes_mapper117::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M118Write => {
                    crate::nes_mapper::nes_mapper118::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M119Write => {
                    crate::nes_mapper::nes_mapper119::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M12Write => {
                    crate::nes_mapper::nes_mapper12::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M121Write => {
                    crate::nes_mapper::nes_mapper121::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M13Write => {
                    crate::nes_mapper::nes_mapper13::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M132Write => {
                    crate::nes_mapper::nes_mapper132::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M133Write => {
                    crate::nes_mapper::nes_mapper133::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M142Write => {
                    crate::nes_mapper::nes_mapper142::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M144Write => {
                    crate::nes_mapper::nes_mapper144::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M145Write => {
                    crate::nes_mapper::nes_mapper145::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M147Write => {
                    crate::nes_mapper::nes_mapper147::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M148Write => {
                    crate::nes_mapper::nes_mapper148::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M149Write => {
                    crate::nes_mapper::nes_mapper149::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M15Write => {
                    crate::nes_mapper::nes_mapper15::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M151Write => {
                    crate::nes_mapper::nes_mapper151::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M152Write => {
                    crate::nes_mapper::nes_mapper152::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M153Write => {
                    crate::nes_mapper::nes_mapper153::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M154Write => {
                    crate::nes_mapper::nes_mapper154::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M155Write => {
                    crate::nes_mapper::nes_mapper155::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M158Write => {
                    crate::nes_mapper::nes_mapper158::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M159Write => {
                    crate::nes_mapper::nes_mapper159::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M16Write => {
                    crate::nes_mapper::nes_mapper16::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M165Write => {
                    crate::nes_mapper::nes_mapper165::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M166Write => {
                    crate::nes_mapper::nes_mapper166::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M167Write => {
                    crate::nes_mapper::nes_mapper167::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M168Write => {
                    crate::nes_mapper::nes_mapper168::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M17Write => {
                    crate::nes_mapper::nes_mapper17::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M171Write => {
                    crate::nes_mapper::nes_mapper171::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M175Write => {
                    crate::nes_mapper::nes_mapper175::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176Write => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M177Write => {
                    crate::nes_mapper::nes_mapper177::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M18Write => {
                    crate::nes_mapper::nes_mapper18::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M180Write => {
                    crate::nes_mapper::nes_mapper180::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M185Write => {
                    crate::nes_mapper::nes_mapper185::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M187Write => {
                    crate::nes_mapper::nes_mapper187::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M188Write => {
                    crate::nes_mapper::nes_mapper188::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M189Write => {
                    crate::nes_mapper::nes_mapper189::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M19Write => {
                    crate::nes_mapper::nes_mapper19::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M190Write => {
                    crate::nes_mapper::nes_mapper190::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M191Write => {
                    crate::nes_mapper::nes_mapper191::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M192Write => {
                    crate::nes_mapper::nes_mapper192::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M193Write => {
                    crate::nes_mapper::nes_mapper193::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M194Write => {
                    crate::nes_mapper::nes_mapper194::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M195Write => {
                    crate::nes_mapper::nes_mapper195::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M196Write => {
                    crate::nes_mapper::nes_mapper196::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M197Write => {
                    crate::nes_mapper::nes_mapper197::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M198Write => {
                    crate::nes_mapper::nes_mapper198::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M199Write => {
                    crate::nes_mapper::nes_mapper199::nes_mapper_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper2"))]
                Self::M2Write => {
                    crate::nes_mapper::nes_mapper2::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M200Write => {
                    crate::nes_mapper::nes_mapper200::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M201Write => {
                    crate::nes_mapper::nes_mapper201::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M202Write => {
                    crate::nes_mapper::nes_mapper202::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M203Write => {
                    crate::nes_mapper::nes_mapper203::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M204Write => {
                    crate::nes_mapper::nes_mapper204::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M205Write => {
                    crate::nes_mapper::nes_mapper205::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M206Write => {
                    crate::nes_mapper::nes_mapper206::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M208Write => {
                    crate::nes_mapper::nes_mapper208::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M209Write => {
                    crate::nes_mapper::nes_mapper209::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M21Write => {
                    crate::nes_mapper::nes_mapper21::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M210Write => {
                    crate::nes_mapper::nes_mapper210::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M211Write => {
                    crate::nes_mapper::nes_mapper211::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M212Write => {
                    crate::nes_mapper::nes_mapper212::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M215Write => {
                    crate::nes_mapper::nes_mapper215::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M22Write => {
                    crate::nes_mapper::nes_mapper22::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M221Write => {
                    crate::nes_mapper::nes_mapper221::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M225Write => {
                    crate::nes_mapper::nes_mapper225::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M226Write => {
                    crate::nes_mapper::nes_mapper226::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M227Write => {
                    crate::nes_mapper::nes_mapper227::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M228Write => {
                    crate::nes_mapper::nes_mapper228::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M229Write => {
                    crate::nes_mapper::nes_mapper229::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M23Write => {
                    crate::nes_mapper::nes_mapper23::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M230Write => {
                    crate::nes_mapper::nes_mapper230::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M231Write => {
                    crate::nes_mapper::nes_mapper231::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M232Write => {
                    crate::nes_mapper::nes_mapper232::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M233Write => {
                    crate::nes_mapper::nes_mapper233::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M235Write => {
                    crate::nes_mapper::nes_mapper235::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M24Write => {
                    crate::nes_mapper::nes_mapper24::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M241Write => {
                    crate::nes_mapper::nes_mapper241::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M242Write => {
                    crate::nes_mapper::nes_mapper242::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M244Write => {
                    crate::nes_mapper::nes_mapper244::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M245Write => {
                    crate::nes_mapper::nes_mapper245::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M246Write => {
                    crate::nes_mapper::nes_mapper246::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M247Write => {
                    crate::nes_mapper::nes_mapper247::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M249Write => {
                    crate::nes_mapper::nes_mapper249::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M25Write => {
                    crate::nes_mapper::nes_mapper25::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M250Write => {
                    crate::nes_mapper::nes_mapper250::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M251Write => {
                    crate::nes_mapper::nes_mapper251::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M252Write => {
                    crate::nes_mapper::nes_mapper252::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M253Write => {
                    crate::nes_mapper::nes_mapper253::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M254Write => {
                    crate::nes_mapper::nes_mapper254::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M255Write => {
                    crate::nes_mapper::nes_mapper255::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M26Write => {
                    crate::nes_mapper::nes_mapper26::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M28Write => {
                    crate::nes_mapper::nes_mapper28::nes_mapper_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper3"))]
                Self::M3Write => {
                    crate::nes_mapper::nes_mapper3::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M30Write => {
                    crate::nes_mapper::nes_mapper30::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M31Write => {
                    crate::nes_mapper::nes_mapper31::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M32Write => {
                    crate::nes_mapper::nes_mapper32::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M33Write => {
                    crate::nes_mapper::nes_mapper33::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M34Write => {
                    crate::nes_mapper::nes_mapper34::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M36Write => {
                    crate::nes_mapper::nes_mapper36::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M37Write => {
                    crate::nes_mapper::nes_mapper37::nes_mapper_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                Self::M4Write => {
                    crate::nes_mapper::nes_mapper4::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M40Write => {
                    crate::nes_mapper::nes_mapper40::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M41Write => {
                    crate::nes_mapper::nes_mapper41::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M42Write => {
                    crate::nes_mapper::nes_mapper42::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M44Write => {
                    crate::nes_mapper::nes_mapper44::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M45Write => {
                    crate::nes_mapper::nes_mapper45::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M46Write => {
                    crate::nes_mapper::nes_mapper46::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M47Write => {
                    crate::nes_mapper::nes_mapper47::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M48Write => {
                    crate::nes_mapper::nes_mapper48::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M49Write => {
                    crate::nes_mapper::nes_mapper49::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M5Write => {
                    crate::nes_mapper::nes_mapper5::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M51Write => {
                    crate::nes_mapper::nes_mapper51::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M52Write => {
                    crate::nes_mapper::nes_mapper52::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M57Write => {
                    crate::nes_mapper::nes_mapper57::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M58Write => {
                    crate::nes_mapper::nes_mapper58::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M6Write => {
                    crate::nes_mapper::nes_mapper6::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M60Write => {
                    crate::nes_mapper::nes_mapper60::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M61Write => {
                    crate::nes_mapper::nes_mapper61::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M62Write => {
                    crate::nes_mapper::nes_mapper62::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M64Write => {
                    crate::nes_mapper::nes_mapper64::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M65Write => {
                    crate::nes_mapper::nes_mapper65::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M66Write => {
                    crate::nes_mapper::nes_mapper66::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M67Write => {
                    crate::nes_mapper::nes_mapper67::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M68Write => {
                    crate::nes_mapper::nes_mapper68::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M69Write => {
                    crate::nes_mapper::nes_mapper69::nes_mapper_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper7"))]
                Self::M7Write => {
                    crate::nes_mapper::nes_mapper7::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M70Write => {
                    crate::nes_mapper::nes_mapper70::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M71Write => {
                    crate::nes_mapper::nes_mapper71::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M72Write => {
                    crate::nes_mapper::nes_mapper72::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M73Write => {
                    crate::nes_mapper::nes_mapper73::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M74Write => {
                    crate::nes_mapper::nes_mapper74::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M75Write => {
                    crate::nes_mapper::nes_mapper75::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M76Write => {
                    crate::nes_mapper::nes_mapper76::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M77Write => {
                    crate::nes_mapper::nes_mapper77::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M78Write => {
                    crate::nes_mapper::nes_mapper78::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M79Write => {
                    crate::nes_mapper::nes_mapper79::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M8Write => {
                    crate::nes_mapper::nes_mapper8::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M81Write => {
                    crate::nes_mapper::nes_mapper81::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M83Write => {
                    crate::nes_mapper::nes_mapper83::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M85Write => {
                    crate::nes_mapper::nes_mapper85::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M88Write => {
                    crate::nes_mapper::nes_mapper88::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M89Write => {
                    crate::nes_mapper::nes_mapper89::nes_mapper_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
                Self::M9Write => {
                    crate::nes_mapper::nes_mapper9::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M90Write => {
                    crate::nes_mapper::nes_mapper90::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M92Write => {
                    crate::nes_mapper::nes_mapper92::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M93Write => {
                    crate::nes_mapper::nes_mapper93::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M94Write => {
                    crate::nes_mapper::nes_mapper94::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M95Write => {
                    crate::nes_mapper::nes_mapper95::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M96Write => {
                    crate::nes_mapper::nes_mapper96::nes_mapper_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M97Write => {
                    crate::nes_mapper::nes_mapper97::nes_mapper_write(nes, address, data)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_sram` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SramHook {
    #[cfg(feature = "mapper-all")]
    M101Sram,
    #[cfg(feature = "mapper-all")]
    M114Sram,
    #[cfg(feature = "mapper-all")]
    M115Sram,
    #[cfg(feature = "mapper-all")]
    M136Sram,
    #[cfg(feature = "mapper-all")]
    M140Sram,
    #[cfg(feature = "mapper-all")]
    M150Sram,
    #[cfg(feature = "mapper-all")]
    M159WriteSram,
    #[cfg(feature = "mapper-all")]
    M16Sram,
    #[cfg(feature = "mapper-all")]
    M176Sram,
    #[cfg(feature = "mapper-all")]
    M178Sram,
    #[cfg(feature = "mapper-all")]
    M184Sram,
    #[cfg(feature = "mapper-all")]
    M187Sram,
    #[cfg(feature = "mapper-all")]
    M189Sram,
    #[cfg(feature = "mapper-all")]
    M193Sram,
    #[cfg(feature = "mapper-all")]
    M198Sram,
    #[cfg(feature = "mapper-all")]
    M205Sram,
    #[cfg(feature = "mapper-all")]
    M207Sram,
    #[cfg(feature = "mapper-all")]
    M208Sram,
    #[cfg(feature = "mapper-all")]
    M246Sram,
    #[cfg(feature = "mapper-all")]
    M251Sram,
    #[cfg(feature = "mapper-all")]
    M254Sram,
    #[cfg(feature = "mapper-all")]
    M34Sram,
    #[cfg(feature = "mapper-all")]
    M37Sram,
    #[cfg(feature = "mapper-all")]
    M38Sram,
    #[cfg(feature = "mapper-all")]
    M41Sram,
    #[cfg(feature = "mapper-all")]
    M45Sram,
    #[cfg(feature = "mapper-all")]
    M46Sram,
    #[cfg(feature = "mapper-all")]
    M47Sram,
    #[cfg(feature = "mapper-all")]
    M49Sram,
    #[cfg(feature = "mapper-all")]
    M51Sram,
    #[cfg(feature = "mapper-all")]
    M52Sram,
    #[cfg(feature = "mapper-all")]
    M58Sram,
    #[cfg(feature = "mapper-all")]
    M80Sram,
    #[cfg(feature = "mapper-all")]
    M82Sram,
    #[cfg(feature = "mapper-all")]
    M86Sram,
    #[cfg(feature = "mapper-all")]
    M87Sram,
    #[cfg(feature = "mapper-all")]
    M91Sram,
    #[cfg(feature = "mapper-all")]
    M93Sram,
}

impl SramHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16, data: u8) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M101Sram => {
                    crate::nes_mapper::nes_mapper101::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M114Sram => {
                    crate::nes_mapper::nes_mapper114::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M115Sram => {
                    crate::nes_mapper::nes_mapper115::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M136Sram => {
                    crate::nes_mapper::nes_mapper136::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M140Sram => {
                    crate::nes_mapper::nes_mapper140::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M150Sram => {
                    crate::nes_mapper::nes_mapper150::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M159WriteSram => {
                    crate::nes_mapper::nes_mapper159::nes_mapper_write_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M16Sram => {
                    crate::nes_mapper::nes_mapper16::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176Sram => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M178Sram => {
                    crate::nes_mapper::nes_mapper178::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M184Sram => {
                    crate::nes_mapper::nes_mapper184::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M187Sram => {
                    crate::nes_mapper::nes_mapper187::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M189Sram => {
                    crate::nes_mapper::nes_mapper189::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M193Sram => {
                    crate::nes_mapper::nes_mapper193::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M198Sram => {
                    crate::nes_mapper::nes_mapper198::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M205Sram => {
                    crate::nes_mapper::nes_mapper205::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M207Sram => {
                    crate::nes_mapper::nes_mapper207::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M208Sram => {
                    crate::nes_mapper::nes_mapper208::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M246Sram => {
                    crate::nes_mapper::nes_mapper246::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M251Sram => {
                    crate::nes_mapper::nes_mapper251::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M254Sram => {
                    crate::nes_mapper::nes_mapper254::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M34Sram => {
                    crate::nes_mapper::nes_mapper34::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M37Sram => {
                    crate::nes_mapper::nes_mapper37::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M38Sram => {
                    crate::nes_mapper::nes_mapper38::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M41Sram => {
                    crate::nes_mapper::nes_mapper41::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M45Sram => {
                    crate::nes_mapper::nes_mapper45::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M46Sram => {
                    crate::nes_mapper::nes_mapper46::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M47Sram => {
                    crate::nes_mapper::nes_mapper47::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M49Sram => {
                    crate::nes_mapper::nes_mapper49::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M51Sram => {
                    crate::nes_mapper::nes_mapper51::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M52Sram => {
                    crate::nes_mapper::nes_mapper52::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M58Sram => {
                    crate::nes_mapper::nes_mapper58::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M80Sram => {
                    crate::nes_mapper::nes_mapper80::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M82Sram => {
                    crate::nes_mapper::nes_mapper82::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M86Sram => {
                    crate::nes_mapper::nes_mapper86::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M87Sram => {
                    crate::nes_mapper::nes_mapper87::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M91Sram => {
                    crate::nes_mapper::nes_mapper91::nes_mapper_sram(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M93Sram => {
                    crate::nes_mapper::nes_mapper93::nes_mapper_sram(nes, address, data)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_apu` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApuHook {
    #[cfg(feature = "mapper-all")]
    M104Apu,
    #[cfg(feature = "mapper-all")]
    M111Apu,
    #[cfg(feature = "mapper-all")]
    M113ApuWrite,
    #[cfg(feature = "mapper-all")]
    M114Apu,
    #[cfg(feature = "mapper-all")]
    M115Apu,
    #[cfg(feature = "mapper-all")]
    M12Apu,
    #[cfg(feature = "mapper-all")]
    M121Apu,
    #[cfg(feature = "mapper-all")]
    M132Apu,
    #[cfg(feature = "mapper-all")]
    M133Apu,
    #[cfg(feature = "mapper-all")]
    M136Apu,
    #[cfg(feature = "mapper-all")]
    M137Apu,
    #[cfg(feature = "mapper-all")]
    M138Apu,
    #[cfg(feature = "mapper-all")]
    M139Apu,
    #[cfg(feature = "mapper-all")]
    M141Apu,
    #[cfg(feature = "mapper-all")]
    M143Apu,
    #[cfg(feature = "mapper-all")]
    M146Apu,
    #[cfg(feature = "mapper-all")]
    M147Apu,
    #[cfg(feature = "mapper-all")]
    M150Apu,
    #[cfg(feature = "mapper-all")]
    M162Apu,
    #[cfg(feature = "mapper-all")]
    M163Apu,
    #[cfg(feature = "mapper-all")]
    M164Apu,
    #[cfg(feature = "mapper-all")]
    M17Apu,
    #[cfg(feature = "mapper-all")]
    M172Apu,
    #[cfg(feature = "mapper-all")]
    M173Apu,
    #[cfg(feature = "mapper-all")]
    M176Apu,
    #[cfg(feature = "mapper-all")]
    M178Apu,
    #[cfg(feature = "mapper-all")]
    M179Apu,
    #[cfg(feature = "mapper-all")]
    M187Apu,
    #[cfg(feature = "mapper-all")]
    M189Apu,
    #[cfg(feature = "mapper-all")]
    M19Apu,
    #[cfg(feature = "mapper-all")]
    M198Apu,
    #[cfg(feature = "mapper-all")]
    M208Apu,
    #[cfg(feature = "mapper-all")]
    M210Apu,
    #[cfg(feature = "mapper-all")]
    M215Apu,
    #[cfg(feature = "mapper-all")]
    M240ApuWrite,
    #[cfg(feature = "mapper-all")]
    M243Apu,
    #[cfg(feature = "mapper-all")]
    M255Apu,
    #[cfg(feature = "mapper-all")]
    M28Apu,
    #[cfg(feature = "mapper-all")]
    M31ApuWrite,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    M4ApuWrite,
    #[cfg(feature = "mapper-all")]
    M5Apu,
    #[cfg(feature = "mapper-all")]
    M50Apu,
    #[cfg(feature = "mapper-all")]
    M6Apu,
    #[cfg(feature = "mapper-all")]
    M79ApuWrite,
    #[cfg(feature = "mapper-all")]
    M83Apu,
    #[cfg(feature = "mapper-all")]
    M90Apu,
}

impl ApuHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16, data: u8) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M104Apu => {
                    crate::nes_mapper::nes_mapper104::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M111Apu => {
                    crate::nes_mapper::nes_mapper111::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M113ApuWrite => {
                    crate::nes_mapper::nes_mapper113::nes_mapper_apu_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M114Apu => {
                    crate::nes_mapper::nes_mapper114::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M115Apu => {
                    crate::nes_mapper::nes_mapper115::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M12Apu => crate::nes_mapper::nes_mapper12::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M121Apu => {
                    crate::nes_mapper::nes_mapper121::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M132Apu => {
                    crate::nes_mapper::nes_mapper132::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M133Apu => {
                    crate::nes_mapper::nes_mapper133::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M136Apu => {
                    crate::nes_mapper::nes_mapper136::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M137Apu => {
                    crate::nes_mapper::nes_mapper137::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M138Apu => {
                    crate::nes_mapper::nes_mapper138::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M139Apu => {
                    crate::nes_mapper::nes_mapper139::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M141Apu => {
                    crate::nes_mapper::nes_mapper141::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M143Apu => {
                    crate::nes_mapper::nes_mapper143::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M146Apu => {
                    crate::nes_mapper::nes_mapper146::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M147Apu => {
                    crate::nes_mapper::nes_mapper147::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M150Apu => {
                    crate::nes_mapper::nes_mapper150::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M162Apu => {
                    crate::nes_mapper::nes_mapper162::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M163Apu => {
                    crate::nes_mapper::nes_mapper163::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M164Apu => {
                    crate::nes_mapper::nes_mapper164::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M17Apu => crate::nes_mapper::nes_mapper17::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M172Apu => {
                    crate::nes_mapper::nes_mapper172::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M173Apu => {
                    crate::nes_mapper::nes_mapper173::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176Apu => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M178Apu => {
                    crate::nes_mapper::nes_mapper178::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M179Apu => {
                    crate::nes_mapper::nes_mapper179::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M187Apu => {
                    crate::nes_mapper::nes_mapper187::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M189Apu => {
                    crate::nes_mapper::nes_mapper189::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M19Apu => crate::nes_mapper::nes_mapper19::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M198Apu => {
                    crate::nes_mapper::nes_mapper198::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M208Apu => {
                    crate::nes_mapper::nes_mapper208::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M210Apu => {
                    crate::nes_mapper::nes_mapper210::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M215Apu => {
                    crate::nes_mapper::nes_mapper215::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M240ApuWrite => {
                    crate::nes_mapper::nes_mapper240::nes_mapper_apu_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M243Apu => {
                    crate::nes_mapper::nes_mapper243::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M255Apu => {
                    crate::nes_mapper::nes_mapper255::nes_mapper_apu(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M28Apu => crate::nes_mapper::nes_mapper28::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M31ApuWrite => {
                    crate::nes_mapper::nes_mapper31::nes_mapper_apu_write(nes, address, data)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                Self::M4ApuWrite => {
                    crate::nes_mapper::nes_mapper4::nes_mapper_apu_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M5Apu => crate::nes_mapper::nes_mapper5::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M50Apu => crate::nes_mapper::nes_mapper50::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M6Apu => crate::nes_mapper::nes_mapper6::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M79ApuWrite => {
                    crate::nes_mapper::nes_mapper79::nes_mapper_apu_write(nes, address, data)
                }
                #[cfg(feature = "mapper-all")]
                Self::M83Apu => crate::nes_mapper::nes_mapper83::nes_mapper_apu(nes, address, data),
                #[cfg(feature = "mapper-all")]
                Self::M90Apu => crate::nes_mapper::nes_mapper90::nes_mapper_apu(nes, address, data),
            }
        }
    }
}

/// What `nes_mapper_t::mapper_io_write` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IoWriteHook {
    #[cfg(feature = "mapper-all")]
    M99IoWrite,
}

impl IoWriteHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16, data: u8) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M99IoWrite => {
                    crate::nes_mapper::nes_mapper99::nes_mapper_io_write(nes, address, data)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_read_sram` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadSramHook {
    #[cfg(feature = "mapper-all")]
    M115ReadSram,
    #[cfg(feature = "mapper-all")]
    M142ReadSram,
    #[cfg(feature = "mapper-all")]
    M150ReadSram,
    #[cfg(feature = "mapper-all")]
    M159ReadSram,
    #[cfg(feature = "mapper-all")]
    M16ReadSram,
    #[cfg(feature = "mapper-all")]
    M176ReadSram,
    #[cfg(feature = "mapper-all")]
    M178ReadSram,
    #[cfg(feature = "mapper-all")]
    M187ReadSram,
    #[cfg(feature = "mapper-all")]
    M198ReadSram,
    #[cfg(feature = "mapper-all")]
    M207ReadSram,
    #[cfg(feature = "mapper-all")]
    M47ReadSram,
    #[cfg(feature = "mapper-all")]
    M51ReadSram,
    #[cfg(feature = "mapper-all")]
    M69ReadSram,
}

impl ReadSramHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16) -> u8 {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M115ReadSram => {
                    crate::nes_mapper::nes_mapper115::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M142ReadSram => {
                    crate::nes_mapper::nes_mapper142::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M150ReadSram => {
                    crate::nes_mapper::nes_mapper150::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M159ReadSram => {
                    crate::nes_mapper::nes_mapper159::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M16ReadSram => {
                    crate::nes_mapper::nes_mapper16::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176ReadSram => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M178ReadSram => {
                    crate::nes_mapper::nes_mapper178::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M187ReadSram => {
                    crate::nes_mapper::nes_mapper187::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M198ReadSram => {
                    crate::nes_mapper::nes_mapper198::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M207ReadSram => {
                    crate::nes_mapper::nes_mapper207::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M47ReadSram => {
                    crate::nes_mapper::nes_mapper47::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M51ReadSram => {
                    crate::nes_mapper::nes_mapper51::nes_mapper_read_sram(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M69ReadSram => {
                    crate::nes_mapper::nes_mapper69::nes_mapper_read_sram(nes, address)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_read_apu` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadApuHook {
    #[cfg(feature = "mapper-all")]
    M115ReadApu,
    #[cfg(feature = "mapper-all")]
    M121ReadApu,
    #[cfg(feature = "mapper-all")]
    M132ReadApu,
    #[cfg(feature = "mapper-all")]
    M143ReadApu,
    #[cfg(feature = "mapper-all")]
    M147ReadApu,
    #[cfg(feature = "mapper-all")]
    M150ReadApu,
    #[cfg(feature = "mapper-all")]
    M163ReadApu,
    #[cfg(feature = "mapper-all")]
    M17ReadApu,
    #[cfg(feature = "mapper-all")]
    M172ReadApu,
    #[cfg(feature = "mapper-all")]
    M173ReadApu,
    #[cfg(feature = "mapper-all")]
    M176ReadApu,
    #[cfg(feature = "mapper-all")]
    M187ReadApu,
    #[cfg(feature = "mapper-all")]
    M19ReadApu,
    #[cfg(feature = "mapper-all")]
    M198ReadApu,
    #[cfg(feature = "mapper-all")]
    M208ReadApu,
    #[cfg(feature = "mapper-all")]
    M210ReadApu,
    #[cfg(feature = "mapper-all")]
    M255ReadApu,
    #[cfg(feature = "mapper-all")]
    M45ReadApu,
    #[cfg(feature = "mapper-all")]
    M5ReadApu,
    #[cfg(feature = "mapper-all")]
    M83ReadApu,
    #[cfg(feature = "mapper-all")]
    M90ReadApu,
}

impl ReadApuHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16) -> u8 {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M115ReadApu => {
                    crate::nes_mapper::nes_mapper115::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M121ReadApu => {
                    crate::nes_mapper::nes_mapper121::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M132ReadApu => {
                    crate::nes_mapper::nes_mapper132::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M143ReadApu => {
                    crate::nes_mapper::nes_mapper143::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M147ReadApu => {
                    crate::nes_mapper::nes_mapper147::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M150ReadApu => {
                    crate::nes_mapper::nes_mapper150::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M163ReadApu => {
                    crate::nes_mapper::nes_mapper163::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M17ReadApu => {
                    crate::nes_mapper::nes_mapper17::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M172ReadApu => {
                    crate::nes_mapper::nes_mapper172::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M173ReadApu => {
                    crate::nes_mapper::nes_mapper173::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176ReadApu => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M187ReadApu => {
                    crate::nes_mapper::nes_mapper187::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M19ReadApu => {
                    crate::nes_mapper::nes_mapper19::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M198ReadApu => {
                    crate::nes_mapper::nes_mapper198::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M208ReadApu => {
                    crate::nes_mapper::nes_mapper208::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M210ReadApu => {
                    crate::nes_mapper::nes_mapper210::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M255ReadApu => {
                    crate::nes_mapper::nes_mapper255::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M45ReadApu => {
                    crate::nes_mapper::nes_mapper45::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M5ReadApu => {
                    crate::nes_mapper::nes_mapper5::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M83ReadApu => {
                    crate::nes_mapper::nes_mapper83::nes_mapper_read_apu(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M90ReadApu => {
                    crate::nes_mapper::nes_mapper90::nes_mapper_read_apu(nes, address)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_cpu_clock` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CpuClockHook {
    #[cfg(feature = "mapper-all")]
    M105CpuClock,
    #[cfg(feature = "mapper-all")]
    M142CpuClock,
    #[cfg(feature = "mapper-all")]
    M153CpuClock,
    #[cfg(feature = "mapper-all")]
    M159CpuClock,
    #[cfg(feature = "mapper-all")]
    M16CpuClock,
    #[cfg(feature = "mapper-all")]
    M168CpuClock,
    #[cfg(feature = "mapper-all")]
    M17CpuClock,
    #[cfg(feature = "mapper-all")]
    M176CpuClock,
    #[cfg(feature = "mapper-all")]
    M18CpuClock,
    #[cfg(feature = "mapper-all")]
    M19CpuClock,
    #[cfg(feature = "mapper-all")]
    M21CpuClock,
    #[cfg(feature = "mapper-all")]
    M23CpuClock,
    #[cfg(feature = "mapper-all")]
    M24CpuClock,
    #[cfg(feature = "mapper-all")]
    M25CpuClock,
    #[cfg(feature = "mapper-all")]
    M252CpuClock,
    #[cfg(feature = "mapper-all")]
    M253CpuClock,
    #[cfg(feature = "mapper-all")]
    M26CpuClock,
    #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
    M4CpuClock,
    #[cfg(feature = "mapper-all")]
    M40CpuClock,
    #[cfg(feature = "mapper-all")]
    M42CpuClock,
    #[cfg(feature = "mapper-all")]
    M6CpuClock,
    #[cfg(feature = "mapper-all")]
    M64CpuClock,
    #[cfg(feature = "mapper-all")]
    M65CpuClock,
    #[cfg(feature = "mapper-all")]
    M67CpuClock,
    #[cfg(feature = "mapper-all")]
    M69CpuClock,
    #[cfg(feature = "mapper-all")]
    M73CpuClock,
    #[cfg(feature = "mapper-all")]
    M83CpuClock,
    #[cfg(feature = "mapper-all")]
    M85CpuClock,
    #[cfg(feature = "mapper-all")]
    M90CpuClock,
}

impl CpuClockHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M105CpuClock => {
                    crate::nes_mapper::nes_mapper105::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M142CpuClock => {
                    crate::nes_mapper::nes_mapper142::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M153CpuClock => {
                    crate::nes_mapper::nes_mapper153::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M159CpuClock => {
                    crate::nes_mapper::nes_mapper159::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M16CpuClock => {
                    crate::nes_mapper::nes_mapper16::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M168CpuClock => {
                    crate::nes_mapper::nes_mapper168::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M17CpuClock => {
                    crate::nes_mapper::nes_mapper17::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M176CpuClock => {
                    crate::nes_mapper::nes_mapper176::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M18CpuClock => {
                    crate::nes_mapper::nes_mapper18::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M19CpuClock => {
                    crate::nes_mapper::nes_mapper19::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M21CpuClock => {
                    crate::nes_mapper::nes_mapper21::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M23CpuClock => {
                    crate::nes_mapper::nes_mapper23::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M24CpuClock => {
                    crate::nes_mapper::nes_mapper24::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M25CpuClock => {
                    crate::nes_mapper::nes_mapper25::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M252CpuClock => {
                    crate::nes_mapper::nes_mapper252::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M253CpuClock => {
                    crate::nes_mapper::nes_mapper253::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M26CpuClock => {
                    crate::nes_mapper::nes_mapper26::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(any(feature = "mapper-all", feature = "mapper4"))]
                Self::M4CpuClock => {
                    crate::nes_mapper::nes_mapper4::nes_mapper4_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M40CpuClock => {
                    crate::nes_mapper::nes_mapper40::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M42CpuClock => {
                    crate::nes_mapper::nes_mapper42::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M6CpuClock => {
                    crate::nes_mapper::nes_mapper6::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M64CpuClock => {
                    crate::nes_mapper::nes_mapper64::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M65CpuClock => {
                    crate::nes_mapper::nes_mapper65::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M67CpuClock => {
                    crate::nes_mapper::nes_mapper67::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M69CpuClock => {
                    crate::nes_mapper::nes_mapper69::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M73CpuClock => {
                    crate::nes_mapper::nes_mapper73::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M83CpuClock => {
                    crate::nes_mapper::nes_mapper83::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M85CpuClock => {
                    crate::nes_mapper::nes_mapper85::nes_mapper_cpu_clock(nes, address)
                }
                #[cfg(feature = "mapper-all")]
                Self::M90CpuClock => {
                    crate::nes_mapper::nes_mapper90::nes_mapper_cpu_clock(nes, address)
                }
            }
        }
    }
}

/// What `nes_mapper_t::mapper_ppu` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PpuHook {
    #[cfg(feature = "mapper-all")]
    M10Ppu,
    #[cfg(feature = "mapper-all")]
    M165Ppu,
    #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
    M9Ppu,
    #[cfg(feature = "mapper-all")]
    M95Ppu,
}

impl PpuHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, address: u16) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M10Ppu => crate::nes_mapper::nes_mapper10::nes_mapper_ppu(nes, address),
                #[cfg(feature = "mapper-all")]
                Self::M165Ppu => crate::nes_mapper::nes_mapper165::nes_mapper_ppu(nes, address),
                #[cfg(any(feature = "mapper-all", feature = "mapper9"))]
                Self::M9Ppu => crate::nes_mapper::nes_mapper9::nes_mapper_ppu(nes, address),
                #[cfg(feature = "mapper-all")]
                Self::M95Ppu => crate::nes_mapper::nes_mapper95::nes_mapper_ppu(nes, address),
            }
        }
    }
}

/// What `nes_mapper_t::mapper_render_screen` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenderScreenHook {
    #[cfg(feature = "mapper-all")]
    M5RenderScreen,
    #[cfg(feature = "mapper-all")]
    M95RenderScreen,
    #[cfg(feature = "mapper-all")]
    M96RenderScreen,
}

impl RenderScreenHook {
    /// # Safety
    /// As for the hook itself: `nes` is the initialized context it was
    /// installed for.
    #[inline(always)]
    pub unsafe fn call(self, nes: &mut nes, line: u8) {
        unsafe {
            match self {
                #[cfg(feature = "mapper-all")]
                Self::M5RenderScreen => {
                    crate::nes_mapper::nes_mapper5::nes_mapper_render_screen(nes, line)
                }
                #[cfg(feature = "mapper-all")]
                Self::M95RenderScreen => {
                    crate::nes_mapper::nes_mapper95::nes_mapper_render_screen(nes, line)
                }
                #[cfg(feature = "mapper-all")]
                Self::M96RenderScreen => {
                    crate::nes_mapper::nes_mapper96::nes_mapper_render_screen(nes, line)
                }
            }
        }
    }
}
