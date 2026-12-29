// SPDX-License-Identifier: GPL-3.0-or-later

//! SPU hardware reverb engine (replaces `plugins/dfsound/reverb.c`).

use crate::spu::adpcm::ssat16;

#[derive(Clone, Copy)]
pub struct ReverbInfo {
    pub start_addr: i32,
    pub curr_addr: i32,
    pub vol_left: i32,
    pub vol_right: i32,
    pub v_iir: i32,
    pub v_comb1: i32,
    pub v_comb2: i32,
    pub v_comb3: i32,
    pub v_comb4: i32,
    pub v_wall: i32,
    pub v_apf1: i32,
    pub v_apf2: i32,
    pub m_lsame: i32,
    pub m_rsame: i32,
    pub m_lcomb1: i32,
    pub m_rcomb1: i32,
    pub m_lcomb2: i32,
    pub m_rcomb2: i32,
    pub d_lsame: i32,
    pub d_rsame: i32,
    pub m_ldiff: i32,
    pub m_rdiff: i32,
    pub m_lcomb3: i32,
    pub m_rcomb3: i32,
    pub m_lcomb4: i32,
    pub m_rcomb4: i32,
    pub d_ldiff: i32,
    pub d_rdiff: i32,
    pub m_lapf1: i32,
    pub m_rapf1: i32,
    pub m_lapf2: i32,
    pub m_rapf2: i32,
    pub v_lin: i32,
    pub v_rin: i32,
    pub m_lapf1_dapf1: i32,
    pub m_rapf1_dapf1: i32,
    pub m_lapf2_dapf2: i32,
    pub m_rapf2_dapf2: i32,
    pub dirty: bool,
}

impl ReverbInfo {
    pub const fn new() -> Self {
        Self {
            start_addr: 0, curr_addr: 0, vol_left: 0, vol_right: 0,
            v_iir: 0, v_comb1: 0, v_comb2: 0, v_comb3: 0, v_comb4: 0,
            v_wall: 0, v_apf1: 0, v_apf2: 0,
            m_lsame: 0, m_rsame: 0, m_lcomb1: 0, m_rcomb1: 0,
            m_lcomb2: 0, m_rcomb2: 0, d_lsame: 0, d_rsame: 0,
            m_ldiff: 0, m_rdiff: 0, m_lcomb3: 0, m_rcomb3: 0,
            m_lcomb4: 0, m_rcomb4: 0, d_ldiff: 0, d_rdiff: 0,
            m_lapf1: 0, m_rapf1: 0, m_lapf2: 0, m_rapf2: 0,
            v_lin: 0, v_rin: 0,
            m_lapf1_dapf1: 0, m_rapf1_dapf1: 0,
            m_lapf2_dapf2: 0, m_rapf2_dapf2: 0,
            dirty: false,
        }
    }

    pub fn prep(&mut self, reg_area: &[u16; 0x400]) {
        let t = i32::from(reg_area[(0x0da2 - 0xc00) >> 1]);
        if t == 0xffff || t <= 0x200 {
            self.start_addr = 0;
            self.curr_addr = 0;
        } else if self.start_addr != (t << 2) {
            self.start_addr = t << 2;
            self.curr_addr = t << 2;
        }
        let space = 0x40000 - self.start_addr;
        let wrap = |mut v: i32| -> i32 {
            while v < 0 { v += space; }
            while v >= space { v -= space; }
            v
        };
        let r = |off: usize| i32::from(reg_area[(0x1c0 + off) >> 1]) * 4;
        self.m_lsame = wrap(r(0x14));
        self.m_rsame = wrap(r(0x16));
        self.m_lcomb1 = wrap(r(0x18));
        self.m_rcomb1 = wrap(r(0x1a));
        self.m_lcomb2 = wrap(r(0x1c));
        self.m_rcomb2 = wrap(r(0x1e));
        self.d_lsame = wrap(r(0x20));
        self.d_rsame = wrap(r(0x22));
        self.m_ldiff = wrap(r(0x24));
        self.m_rdiff = wrap(r(0x26));
        self.m_lcomb3 = wrap(r(0x28));
        self.m_rcomb3 = wrap(r(0x2a));
        self.m_lcomb4 = wrap(r(0x2c));
        self.m_rcomb4 = wrap(r(0x2e));
        self.d_ldiff = wrap(r(0x30));
        self.d_rdiff = wrap(r(0x32));
        self.m_lapf1 = wrap(r(0x34));
        self.m_rapf1 = wrap(r(0x36));
        self.m_lapf2 = wrap(r(0x38));
        self.m_rapf2 = wrap(r(0x3a));
        self.m_lapf1_dapf1 = wrap(r(0x34) - r(0x00));
        self.m_rapf1_dapf1 = wrap(r(0x36) - r(0x02));
        self.m_lapf2_dapf2 = wrap(r(0x38) - r(0x02));
        self.m_rapf2_dapf2 = wrap(r(0x3a) - r(0x02));
        self.dirty = false;
    }

    pub fn run(
        &self,
        spu_mem: &mut [u8],
        spu_ctrl: u16,
        ssum_lr: &mut [i32],
        rvb_in: &[i32],
        ns_to: usize,
        mut curr_addr: i32,
    ) {
        let space = 0x40000 - self.start_addr;
        let read_s = |mem: &[u8], curr: i32, ofs: i32| -> i32 {
            let mut a = curr + ofs;
            if a >= 0x40000 { a -= space; }
            let idx = (a as usize) * 2;
            i32::from(i16::from_le_bytes([mem[idx], mem[idx + 1]]))
        };
        let write_s = |mem: &mut [u8], curr: i32, ofs: i32, val: i32| {
            let mut a = curr + ofs;
            if a >= 0x40000 { a -= space; }
            let idx = (a as usize) * 2;
            let b = (ssat16(val) as i16).to_le_bytes();
            mem[idx] = b[0];
            mem[idx + 1] = b[1];
        };

        if (spu_ctrl & 0x80) != 0 {
            let mlsame_m2 = if self.m_lsame > 0 { self.m_lsame - 1 } else { space - 1 };
            let mrsame_m2 = if self.m_rsame > 0 { self.m_rsame - 1 } else { space - 1 };
            let mldiff_m2 = if self.m_ldiff > 0 { self.m_ldiff - 1 } else { space - 1 };
            let mrdiff_m2 = if self.m_rdiff > 0 { self.m_rdiff - 1 } else { space - 1 };
            let (vc1, vc2, vc3, vc4) = (self.v_comb1 >> 1, self.v_comb2 >> 1, self.v_comb3 >> 1, self.v_comb4 >> 1);
            let (va1, va2) = (self.v_apf1 >> 1, self.v_apf2 >> 1);
            let (vlin, vrin, vwall, viir) = (self.v_lin >> 1, self.v_rin >> 1, self.v_wall >> 1, self.v_iir);

            let mut ns = 0usize;
            while ns < ns_to * 2 {
                let lin = ssat16(rvb_in[ns]) * vlin;
                let rin = ssat16(rvb_in[ns + 1]) * vrin;
                let mut ls = read_s(spu_mem, curr_addr, mlsame_m2) << 14;
                let mut rs = read_s(spu_mem, curr_addr, mrsame_m2) << 14;
                let mut ld = read_s(spu_mem, curr_addr, mldiff_m2) << 14;
                let mut rd = read_s(spu_mem, curr_addr, mrdiff_m2) << 14;
                ls += ((lin + read_s(spu_mem, curr_addr, self.d_lsame) * vwall - ls) >> 15) * viir;
                rs += ((rin + read_s(spu_mem, curr_addr, self.d_rsame) * vwall - rs) >> 15) * viir;
                ld += ((lin + read_s(spu_mem, curr_addr, self.d_ldiff) * vwall - ld) >> 15) * viir;
                rd += ((rin + read_s(spu_mem, curr_addr, self.d_rdiff) * vwall - rd) >> 15) * viir;
                write_s(spu_mem, curr_addr, self.m_lsame, ls >> 14);
                write_s(spu_mem, curr_addr, self.m_rsame, rs >> 14);
                write_s(spu_mem, curr_addr, self.m_ldiff, ld >> 14);
                write_s(spu_mem, curr_addr, self.m_rdiff, rd >> 14);

                let mut lout = vc1 * read_s(spu_mem, curr_addr, self.m_lcomb1)
                    + vc2 * read_s(spu_mem, curr_addr, self.m_lcomb2)
                    + vc3 * read_s(spu_mem, curr_addr, self.m_lcomb3)
                    + vc4 * read_s(spu_mem, curr_addr, self.m_lcomb4);
                let mut rout = vc1 * read_s(spu_mem, curr_addr, self.m_rcomb1)
                    + vc2 * read_s(spu_mem, curr_addr, self.m_rcomb2)
                    + vc3 * read_s(spu_mem, curr_addr, self.m_rcomb3)
                    + vc4 * read_s(spu_mem, curr_addr, self.m_rcomb4);

                let lapf1 = read_s(spu_mem, curr_addr, self.m_lapf1_dapf1);
                let rapf1 = read_s(spu_mem, curr_addr, self.m_rapf1_dapf1);
                lout = (lout - va1 * lapf1) >> 14;
                rout = (rout - va1 * rapf1) >> 14;
                write_s(spu_mem, curr_addr, self.m_lapf1, lout);
                write_s(spu_mem, curr_addr, self.m_rapf1, rout);
                lout = ssat16(lout) * va1 + (read_s(spu_mem, curr_addr, self.m_lapf1_dapf1) << 14);
                rout = ssat16(rout) * va1 + (read_s(spu_mem, curr_addr, self.m_rapf1_dapf1) << 14);

                let lapf2 = read_s(spu_mem, curr_addr, self.m_lapf2_dapf2);
                let rapf2 = read_s(spu_mem, curr_addr, self.m_rapf2_dapf2);
                lout = (lout - va2 * lapf2) >> 14;
                rout = (rout - va2 * rapf2) >> 14;
                write_s(spu_mem, curr_addr, self.m_lapf2, lout);
                write_s(spu_mem, curr_addr, self.m_rapf2, rout);
                lout = ssat16(lout) * va2 + (read_s(spu_mem, curr_addr, self.m_lapf2_dapf2) << 14);
                rout = ssat16(rout) * va2 + (read_s(spu_mem, curr_addr, self.m_rapf2_dapf2) << 14);

                let ol = ((lout >> 14) * self.vol_left) >> 15;
                let or = ((rout >> 14) * self.vol_right) >> 15;
                ssum_lr[ns] += ol;
                ssum_lr[ns + 1] += or;
                ssum_lr[ns + 2] += ol;
                ssum_lr[ns + 3] += or;
                ns += 4;
                curr_addr += 1;
                if curr_addr >= 0x40000 { curr_addr = self.start_addr; }
            }
        } else if self.vol_left != 0 || self.vol_right != 0 {
            let mut ns = 0usize;
            while ns < ns_to * 2 {
                let ol = (read_s(spu_mem, curr_addr, self.m_lapf2_dapf2) * self.vol_left) >> 15;
                let or = (read_s(spu_mem, curr_addr, self.m_rapf2_dapf2) * self.vol_right) >> 15;
                ssum_lr[ns] += ol;
                ssum_lr[ns + 1] += or;
                ssum_lr[ns + 2] += ol;
                ssum_lr[ns + 3] += or;
                ns += 4;
                curr_addr += 1;
                if curr_addr >= 0x40000 { curr_addr = self.start_addr; }
            }
        }
    }
}
