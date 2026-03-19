use super::{Cpu, CpuError};
use crate::memory::GuestMemory;

#[derive(Debug)]
pub struct AArch64Cpu {
    /// General-purpose registers X0–X30
    pub x: [u64; 31],
    /// Stack pointer
    pub sp: u64,
    /// Program counter
    pub pc: u64,
    /// Condition flags: N, Z, C, V (bits 31..28)
    pub nzcv: u32,
    halted: bool,
}

impl Default for AArch64Cpu {
    fn default() -> Self {
        Self {
            x: [0u64; 31],
            sp: 0,
            pc: 0,
            nzcv: 0,
            halted: false,
        }
    }
}

impl AArch64Cpu {
    pub fn new() -> Self {
        Self::default()
    }

    fn flag_n(&self) -> bool {
        self.nzcv & (1 << 31) != 0
    }
    fn flag_z(&self) -> bool {
        self.nzcv & (1 << 30) != 0
    }

    fn set_nz_flags(&mut self, result: u64) {
        self.nzcv &= !(0b1100 << 28);
        if result == 0 {
            self.nzcv |= 1 << 30; // Z
        }
        if result & (1 << 63) != 0 {
            self.nzcv |= 1 << 31; // N
        }
    }

    fn read_reg(&self, idx: usize) -> u64 {
        if idx == 31 {
            self.sp
        } else {
            self.x[idx]
        }
    }

    fn write_reg(&mut self, idx: usize, val: u64) {
        if idx == 31 {
            self.sp = val;
        } else {
            self.x[idx] = val;
        }
    }
}

impl Cpu for AArch64Cpu {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn step(&mut self, memory: &mut dyn GuestMemory) -> Result<(), CpuError> {
        if self.halted {
            return Err(CpuError::ExecutionHalted);
        }

        let insn = memory
            .read_u32(self.pc)
            .map_err(|_| CpuError::InvalidAddress(self.pc))?;

        // NOP: 0xD503201F
        if insn == 0xD503201F {
            self.pc += 4;
            return Ok(());
        }

        // HLT #imm16: 1101_0100_010x_xxxx_xxxx_xxxx_xxx0_0000
        if (insn & 0xFFE0001F) == 0xD4400000 {
            self.halted = true;
            self.pc += 4;
            return Ok(());
        }

        // SVC #imm16 (supervisor call)
        if (insn & 0xFFE0001F) == 0xD4000001 {
            self.halted = true;
            self.pc += 4;
            return Ok(());
        }

        // RET (Xn): 1101_0110_0101_1111_0000_00nn_nnn0_0000
        if (insn & 0xFFFFFC1F) == 0xD65F0000 {
            let rn = ((insn >> 5) & 0x1F) as usize;
            self.pc = self.read_reg(rn);
            return Ok(());
        }

        // BR Xn: 1101_0110_0001_1111_0000_00nn_nnn0_0000
        if (insn & 0xFFFFFC1F) == 0xD61F0000 {
            let rn = ((insn >> 5) & 0x1F) as usize;
            self.pc = self.read_reg(rn);
            return Ok(());
        }

        // B imm26: 0001_01xx_xxxx_xxxx_xxxx_xxxx_xxxx_xxxx
        if (insn >> 26) == 0b000101 {
            let imm26 = (insn & 0x03FF_FFFF) as i32;
            let offset = ((imm26 << 6) >> 6) as i64 * 4;
            self.pc = (self.pc as i64 + offset) as u64;
            return Ok(());
        }

        // B.cond imm19
        if (insn & 0xFF00001F) & 0xFF000010 == 0x54000000 {
            let cond = (insn & 0xF) as u8;
            let imm19 = ((insn >> 5) & 0x7FFFF) as i32;
            let offset = ((imm19 << 13) >> 13) as i64 * 4;
            let take = match cond {
                0b0000 => self.flag_z(),                  // EQ
                0b0001 => !self.flag_z(),                 // NE
                0b1100 => !self.flag_z() && !self.flag_n(), // GT (simplified)
                0b1101 => self.flag_z() || self.flag_n(),   // LE (simplified)
                _ => false,
            };
            if take {
                self.pc = (self.pc as i64 + offset) as u64;
            } else {
                self.pc += 4;
            }
            return Ok(());
        }

        // MOVZ Xd, #imm16, LSL #shift
        // sf=1, opc=10, 100101_hw_imm16_Rd
        if (insn >> 23) & 0x1FF == 0b110100101 {
            let rd = (insn & 0x1F) as usize;
            let imm16 = ((insn >> 5) & 0xFFFF) as u64;
            let hw = ((insn >> 21) & 0x3) as u64;
            self.write_reg(rd, imm16 << (hw * 16));
            self.pc += 4;
            return Ok(());
        }

        // MOVK Xd, #imm16, LSL #shift
        // sf=1, opc=11, 100101_hw_imm16_Rd
        if (insn >> 23) & 0x1FF == 0b111100101 {
            let rd = (insn & 0x1F) as usize;
            let imm16 = ((insn >> 5) & 0xFFFF) as u64;
            let hw = ((insn >> 21) & 0x3) as u64;
            let shift = hw * 16;
            let mask = !(0xFFFFu64 << shift);
            let old = self.read_reg(rd);
            self.write_reg(rd, (old & mask) | (imm16 << shift));
            self.pc += 4;
            return Ok(());
        }

        // ADD Xd, Xn, Xm (shifted register)
        // sf=1, op=0, S=0: 10001011_shift_0_Rm_imm6_Rn_Rd
        if (insn >> 24) & 0xFF == 0x8B {
            let rd = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rm = ((insn >> 16) & 0x1F) as usize;
            let result = self.read_reg(rn).wrapping_add(self.read_reg(rm));
            self.write_reg(rd, result);
            self.pc += 4;
            return Ok(());
        }

        // SUB Xd, Xn, Xm (shifted register)
        // sf=1, op=1, S=0: 11001011_shift_0_Rm_imm6_Rn_Rd
        if (insn >> 24) & 0xFF == 0xCB {
            let rd = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rm = ((insn >> 16) & 0x1F) as usize;
            let result = self.read_reg(rn).wrapping_sub(self.read_reg(rm));
            self.write_reg(rd, result);
            self.pc += 4;
            return Ok(());
        }

        // SUBS Xd, Xn, Xm (sets flags)
        if (insn >> 24) & 0xFF == 0xEB {
            let rd = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let rm = ((insn >> 16) & 0x1F) as usize;
            let result = self.read_reg(rn).wrapping_sub(self.read_reg(rm));
            self.set_nz_flags(result);
            self.write_reg(rd, result);
            self.pc += 4;
            return Ok(());
        }

        // ADD Xd, Xn, #imm12
        // sf=1, op=0, S=0: 1001_0001_shift_imm12_Rn_Rd
        if (insn >> 24) & 0xFF == 0x91 {
            let rd = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let sh = ((insn >> 22) & 1) as u64;
            let imm = if sh == 1 { imm12 << 12 } else { imm12 };
            let result = self.read_reg(rn).wrapping_add(imm);
            self.write_reg(rd, result);
            self.pc += 4;
            return Ok(());
        }

        // SUB Xd, Xn, #imm12
        if (insn >> 24) & 0xFF == 0xD1 {
            let rd = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let sh = ((insn >> 22) & 1) as u64;
            let imm = if sh == 1 { imm12 << 12 } else { imm12 };
            let result = self.read_reg(rn).wrapping_sub(imm);
            self.write_reg(rd, result);
            self.pc += 4;
            return Ok(());
        }

        // STR Xd, [Xn, #imm12] (unsigned offset)
        if (insn >> 22) & 0x3FF == 0b1111100100 {
            let rt = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let addr = self.read_reg(rn).wrapping_add(imm12 * 8);
            let val = self.read_reg(rt);
            memory
                .write_u64(addr, val)
                .map_err(|_| CpuError::InvalidAddress(addr))?;
            self.pc += 4;
            return Ok(());
        }

        // LDR Xd, [Xn, #imm12] (unsigned offset)
        if (insn >> 22) & 0x3FF == 0b1111100101 {
            let rt = (insn & 0x1F) as usize;
            let rn = ((insn >> 5) & 0x1F) as usize;
            let imm12 = ((insn >> 10) & 0xFFF) as u64;
            let addr = self.read_reg(rn).wrapping_add(imm12 * 8);
            let val = memory
                .read_u64(addr)
                .map_err(|_| CpuError::InvalidAddress(addr))?;
            self.write_reg(rt, val);
            self.pc += 4;
            return Ok(());
        }

        Err(CpuError::InvalidOpcode(insn))
    }

    fn get_pc(&self) -> u64 {
        self.pc
    }

    fn set_pc(&mut self, pc: u64) {
        self.pc = pc;
    }

    fn is_halted(&self) -> bool {
        self.halted
    }
}
