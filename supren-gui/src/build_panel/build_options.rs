/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// ── Build options ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BuildProfile {
    Debug,
    Release,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DefmtTransport {
    None,
    Usb,
    Rtt,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BoardTarget {
    FeatherRp2350,
    ControllerWiring,
}

pub struct BuildOptions {
    pub board: BoardTarget,
    pub profile: BuildProfile,
    pub flash: bool,
    pub clean: bool,
    pub defmt: DefmtTransport,
}

impl BuildOptions {
    pub fn xtask_command(&self) -> &'static str {
        if self.board == BoardTarget::ControllerWiring {
            return match (self.clean, self.profile, self.flash) {
                (false, BuildProfile::Debug, false) => "build-controller-wiring",
                (false, BuildProfile::Release, false) => "build-controller-wiring-release",
                (false, BuildProfile::Debug, true) => "build-controller-wiring-deploy",
                (false, BuildProfile::Release, true) => "build-controller-wiring-release-deploy",
                (true, BuildProfile::Debug, false) => "clean-build-controller-wiring",
                (true, BuildProfile::Release, false) => "clean-build-controller-wiring-release",
                (true, BuildProfile::Debug, true) => "clean-build-controller-wiring-deploy",
                (true, BuildProfile::Release, true) => {
                    "clean-build-controller-wiring-release-deploy"
                }
            };
        }

        match (self.clean, self.profile, self.flash) {
            (false, BuildProfile::Debug, false) => "build-debug",
            (false, BuildProfile::Release, false) => "build-release",
            (false, BuildProfile::Debug, true) => "build-debug-deploy",
            (false, BuildProfile::Release, true) => "build-release-deploy",
            (true, BuildProfile::Debug, false) => "clean-build-debug",
            (true, BuildProfile::Release, false) => "clean-build-release",
            (true, BuildProfile::Debug, true) => "clean-build-debug-deploy",
            (true, BuildProfile::Release, true) => "clean-build-release-deploy",
        }
    }

    pub fn label(&self) -> String {
        let profile = match self.profile {
            BuildProfile::Debug => "Debug",
            BuildProfile::Release => "Release",
        };
        let defmt_suffix = match self.defmt {
            DefmtTransport::Usb => " +defmt-usb",
            DefmtTransport::Rtt => " +defmt-rtt",
            DefmtTransport::None => "",
        };
        let mut parts: Vec<&str> = Vec::new();
        if self.clean {
            parts.push("Clean");
        }
        parts.push("Build");
        if self.flash {
            parts.push("Flash");
        }
        format!("{} ({}{})", parts.join(" + "), profile, defmt_suffix)
    }
}
