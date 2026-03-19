use super::{Cpu, CpuError};
use crate::memory::GuestMemory;

/// RISC-V64 (RV64I base) CPU 仿真器。
/// 目前实现基础 RV64I 整数指令子集。
#[derive(Debug)]
pub struct RiscV64Cpu {
    /// x0–x31 通用寄存器 (x0 恒为 0)
    pub x: [u64; 32],
    /// 程序计数器
    pub pc: u64,
    halted: bool,
}

impl Default for RiscV64Cpu {
    fn default() -> Self {
        Self {
            x: [0u64; 32],
            pc: 0,
            halted: false,
        }
    }
}

impl RiscV64Cpu {
    pub fn new() -> Self {
        Self::default()
    }

    fn read_reg(&self, idx: usize) -> u64 {
        if idx == 0 { 0 } else { self.x[idx] }
    }

    fn write_reg(&mut self, idx: usize, val: u64) {
        if idx != 0 {
            self.x[idx] = val;
        }
    }

    fn sign_extend(val: u32, bits: u32) -> i64 {
        let shift = 32 - bits;
        ((val as i32) << shift >> shift) as i64
    }
}

impl Cpu for RiscV64Cpu {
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

        let opcode = insn & 0x7F;
        let rd = ((insn >> 7) & 0x1F) as usize;
        let rs1 = ((insn >> 15) & 0x1F) as usize;
        let rs2 = ((insn >> 20) & 0x1F) as usize;
        let funct3 = (insn >> 12) & 0x7;
        let funct7 = (insn >> 25) & 0x7F;

        match opcode {
            // LUI
            0x37 => {
                let imm = (insn & 0xFFFFF000) as i32 as i64 as u64;
                self.write_reg(rd, imm);
                self.pc += 4;
            }

            // AUIPC
            0x17 => {
                let imm = (insn & 0xFFFFF000) as i32 as i64 as u64;
                self.write_reg(rd, self.pc.wrapping_add(imm));
                self.pc += 4;
            }

            // JAL
            0x6F => {
                let imm20 = (insn >> 31) & 1;
                let imm10_1 = (insn >> 21) & 0x3FF;
                let imm11 = (insn >> 20) & 1;
                let imm19_12 = (insn >> 12) & 0xFF;
                let raw = (imm20 << 20) | (imm19_12 << 12) | (imm11 << 11) | (imm10_1 << 1);
                let offset = Self::sign_extend(raw, 21);
                self.write_reg(rd, self.pc + 4);
                self.pc = (self.pc as i64).wrapping_add(offset) as u64;
            }

            // JALR
            0x67 => {
                let imm = Self::sign_extend(insn >> 20, 12);
                let target = ((self.read_reg(rs1) as i64).wrapping_add(imm) as u64) & !1;
                self.write_reg(rd, self.pc + 4);
                self.pc = target;
            }

            // BRANCH (BEQ, BNE, BLT, BGE, BLTU, BGEU)
            0x63 => {
                let imm12 = (insn >> 31) & 1;
                let imm10_5 = (insn >> 25) & 0x3F;
                let imm4_1 = (insn >> 8) & 0xF;
                let imm11 = (insn >> 7) & 1;
                let raw = (imm12 << 12) | (imm11 << 11) | (imm10_5 << 5) | (imm4_1 << 1);
                let offset = Self::sign_extend(raw, 13);

                let a = self.read_reg(rs1);
                let b = self.read_reg(rs2);

                let take = match funct3 {
                    0b000 => a == b,                              // BEQ
                    0b001 => a != b,                              // BNE
                    0b100 => (a as i64) < (b as i64),             // BLT
                    0b101 => (a as i64) >= (b as i64),            // BGE
                    0b110 => a < b,                               // BLTU
                    0b111 => a >= b,                               // BGEU
                    _ => return Err(CpuError::InvalidOpcode(insn)),
                };

                if take {
                    self.pc = (self.pc as i64).wrapping_add(offset) as u64;
                } else {
                    self.pc += 4;
                }
            }

            // LOAD (LB, LH, LW, LD, LBU, LHU, LWU)
            0x03 => {
                let imm = Self::sign_extend(insn >> 20, 12);
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;

                let val = match funct3 {
                    0b000 => {
                        // LB
                        memory.read_u8(addr).map_err(|_| CpuError::InvalidAddress(addr))? as i8
                            as i64 as u64
                    }
                    0b001 => {
                        // LH
                        memory.read_u16(addr).map_err(|_| CpuError::InvalidAddress(addr))? as i16
                            as i64 as u64
                    }
                    0b010 => {
                        // LW
                        memory.read_u32(addr).map_err(|_| CpuError::InvalidAddress(addr))? as i32
                            as i64 as u64
                    }
                    0b011 => {
                        // LD
                        memory
                            .read_u64(addr)
                            .map_err(|_| CpuError::InvalidAddress(addr))?
                    }
                    0b100 => {
                        // LBU
                        memory.read_u8(addr).map_err(|_| CpuError::InvalidAddress(addr))? as u64
                    }
                    0b101 => {
                        // LHU
                        memory.read_u16(addr).map_err(|_| CpuError::InvalidAddress(addr))? as u64
                    }
                    0b110 => {
                        // LWU
                        memory.read_u32(addr).map_err(|_| CpuError::InvalidAddress(addr))? as u64
                    }
                    _ => return Err(CpuError::InvalidOpcode(insn)),
                };

                self.write_reg(rd, val);
                self.pc += 4;
            }

            // STORE (SB, SH, SW, SD)
            0x23 => {
                let imm11_5 = (insn >> 25) & 0x7F;
                let imm4_0 = (insn >> 7) & 0x1F;
                let raw = (imm11_5 << 5) | imm4_0;
                let imm = Self::sign_extend(raw, 12);
                let addr = (self.read_reg(rs1) as i64).wrapping_add(imm) as u64;
                let val = self.read_reg(rs2);

                match funct3 {
                    0b000 => {
                        // SB
                        memory
                            .write_u8(addr, val as u8)
                            .map_err(|_| CpuError::InvalidAddress(addr))?;
                    }
                    0b001 => {
                        // SH
                        memory
                            .write_u16(addr, val as u16)
                            .map_err(|_| CpuError::InvalidAddress(addr))?;
                    }
                    0b010 => {
                        // SW
                        memory
                            .write_u32(addr, val as u32)
                            .map_err(|_| CpuError::InvalidAddress(addr))?;
                    }
                    0b011 => {
                        // SD
                        memory
                            .write_u64(addr, val)
                            .map_err(|_| CpuError::InvalidAddress(addr))?;
                    }
                    _ => return Err(CpuError::InvalidOpcode(insn)),
                }

                self.pc += 4;
            }

            // OP-IMM (ADDI, SLTI, SLTIU, XORI, ORI, ANDI, SLLI, SRLI, SRAI)
            0x13 => {
                let imm = Self::sign_extend(insn >> 20, 12) as u64;
                let src = self.read_reg(rs1);

                let result = match funct3 {
                    0b000 => src.wrapping_add(imm),                        // ADDI
                    0b010 => ((src as i64) < (imm as i64)) as u64,         // SLTI
                    0b011 => (src < imm) as u64,                           // SLTIU
                    0b100 => src ^ imm,                                    // XORI
                    0b110 => src | imm,                                    // ORI
                    0b111 => src & imm,                                    // ANDI
                    0b001 => {
                        let shamt = (insn >> 20) & 0x3F;
                        src << shamt                                       // SLLI
                    }
                    0b101 => {
                        let shamt = (insn >> 20) & 0x3F;
                        if funct7 & 0x20 != 0 {
                            ((src as i64) >> shamt) as u64                 // SRAI
                        } else {
                            src >> shamt                                    // SRLI
                        }
                    }
                    _ => return Err(CpuError::InvalidOpcode(insn)),
                };

                self.write_reg(rd, result);
                self.pc += 4;
            }

            // OP (ADD, SUB, SLL, SLT, SLTU, XOR, SRL, SRA, OR, AND)
            0x33 => {
                let a = self.read_reg(rs1);
                let b = self.read_reg(rs2);

                let result = match (funct3, funct7) {
                    (0b000, 0x00) => a.wrapping_add(b),                    // ADD
                    (0b000, 0x20) => a.wrapping_sub(b),                    // SUB
                    (0b001, 0x00) => a << (b & 0x3F),                      // SLL
                    (0b010, 0x00) => ((a as i64) < (b as i64)) as u64,     // SLT
                    (0b011, 0x00) => (a < b) as u64,                       // SLTU
                    (0b100, 0x00) => a ^ b,                                // XOR
                    (0b101, 0x00) => a >> (b & 0x3F),                      // SRL
                    (0b101, 0x20) => ((a as i64) >> (b & 0x3F)) as u64,    // SRA
                    (0b110, 0x00) => a | b,                                // OR
                    (0b111, 0x00) => a & b,                                // AND
                    _ => return Err(CpuError::InvalidOpcode(insn)),
                };

                self.write_reg(rd, result);
                self.pc += 4;
            }

            // ECALL / EBREAK
            0x73 => {
                let imm = (insn >> 20) & 0xFFF;
                match imm {
                    0x000 => {
                        // ECALL
                        self.halted = true;
                        self.pc += 4;
                    }
                    0x001 => {
                        // EBREAK
                        self.halted = true;
                        self.pc += 4;
                    }
                    _ => return Err(CpuError::InvalidOpcode(insn)),
                }
            }

            // FENCE (treated as NOP)
            0x0F => {
                self.pc += 4;
            }

            _ => return Err(CpuError::InvalidOpcode(insn)),
        }

        Ok(())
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
