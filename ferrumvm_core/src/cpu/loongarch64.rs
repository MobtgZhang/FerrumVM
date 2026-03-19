use super::{Cpu, CpuError};
use crate::memory::GuestMemory;

/// LoongArch64 CPU 仿真器。
/// 实现 LoongArch64 基础整数指令子集（LA64 Base Integer）。
///
/// LoongArch 是固定 32 位指令宽度、小端序的 RISC 架构。
/// 寄存器: r0(恒零) – r31, PC
#[derive(Debug)]
pub struct LoongArch64Cpu {
    /// 通用寄存器 r0–r31 (r0 恒为 0)
    pub r: [u64; 32],
    /// 程序计数器
    pub pc: u64,
    halted: bool,
}

impl Default for LoongArch64Cpu {
    fn default() -> Self {
        Self {
            r: [0u64; 32],
            pc: 0,
            halted: false,
        }
    }
}

impl LoongArch64Cpu {
    pub fn new() -> Self {
        Self::default()
    }

    fn read_reg(&self, idx: usize) -> u64 {
        if idx == 0 { 0 } else { self.r[idx] }
    }

    fn write_reg(&mut self, idx: usize, val: u64) {
        if idx != 0 {
            self.r[idx] = val;
        }
    }

    fn sign_extend_32(val: u32, bits: u32) -> i64 {
        let shift = 32 - bits;
        ((val as i32) << shift >> shift) as i64
    }
}

impl Cpu for LoongArch64Cpu {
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

        let op_31_26 = (insn >> 26) & 0x3F;
        let op_25_22 = (insn >> 22) & 0xF;

        let rd = (insn & 0x1F) as usize;
        let rj = ((insn >> 5) & 0x1F) as usize;
        let rk = ((insn >> 10) & 0x1F) as usize;

        match op_31_26 {
            // 2RI12 类型指令 (opcode[31:22])
            0b000000 => {
                match op_25_22 {
                    // ADDI.W (0000_1010 = opcode[31:22] = 0x00A)
                    // ADDI.D (0000_1011 = opcode[31:22] = 0x00B)
                    _ => {
                        let op_31_22 = (insn >> 22) & 0x3FF;
                        let si12 = Self::sign_extend_32((insn >> 10) & 0xFFF, 12);

                        match op_31_22 {
                            // ADDI.W: 0000001010
                            0x00A => {
                                let result = (self.read_reg(rj) as i32).wrapping_add(si12 as i32);
                                self.write_reg(rd, result as i32 as i64 as u64);
                                self.pc += 4;
                            }
                            // ADDI.D: 0000001011
                            0x00B => {
                                let result = (self.read_reg(rj) as i64).wrapping_add(si12);
                                self.write_reg(rd, result as u64);
                                self.pc += 4;
                            }
                            // ORI: 0000001110
                            0x00E => {
                                let ui12 = ((insn >> 10) & 0xFFF) as u64;
                                let result = self.read_reg(rj) | ui12;
                                self.write_reg(rd, result);
                                self.pc += 4;
                            }
                            // ANDI: 0000001101
                            0x00D => {
                                let ui12 = ((insn >> 10) & 0xFFF) as u64;
                                let result = self.read_reg(rj) & ui12;
                                self.write_reg(rd, result);
                                self.pc += 4;
                            }
                            // XORI: 0000001111
                            0x00F => {
                                let ui12 = ((insn >> 10) & 0xFFF) as u64;
                                let result = self.read_reg(rj) ^ ui12;
                                self.write_reg(rd, result);
                                self.pc += 4;
                            }
                            // LD.D: 0010100011
                            0x0A3 => {
                                let addr = (self.read_reg(rj) as i64).wrapping_add(si12) as u64;
                                let val = memory
                                    .read_u64(addr)
                                    .map_err(|_| CpuError::InvalidAddress(addr))?;
                                self.write_reg(rd, val);
                                self.pc += 4;
                            }
                            // LD.W: 0010100010
                            0x0A2 => {
                                let addr = (self.read_reg(rj) as i64).wrapping_add(si12) as u64;
                                let val = memory
                                    .read_u32(addr)
                                    .map_err(|_| CpuError::InvalidAddress(addr))?;
                                self.write_reg(rd, val as i32 as i64 as u64);
                                self.pc += 4;
                            }
                            // ST.D: 0010100111
                            0x0A7 => {
                                let addr = (self.read_reg(rj) as i64).wrapping_add(si12) as u64;
                                memory
                                    .write_u64(addr, self.read_reg(rd))
                                    .map_err(|_| CpuError::InvalidAddress(addr))?;
                                self.pc += 4;
                            }
                            // ST.W: 0010100110
                            0x0A6 => {
                                let addr = (self.read_reg(rj) as i64).wrapping_add(si12) as u64;
                                memory
                                    .write_u32(addr, self.read_reg(rd) as u32)
                                    .map_err(|_| CpuError::InvalidAddress(addr))?;
                                self.pc += 4;
                            }
                            _ => return Err(CpuError::InvalidOpcode(insn)),
                        }
                    }
                }
            }

            // 3R 类型指令 (opcode[31:15])
            _ => {
                let op_31_15 = (insn >> 15) & 0x1FFFF;

                match op_31_15 {
                    // ADD.W: 00000000000100000
                    0x00020 => {
                        let result =
                            (self.read_reg(rj) as i32).wrapping_add(self.read_reg(rk) as i32);
                        self.write_reg(rd, result as i32 as i64 as u64);
                        self.pc += 4;
                    }
                    // ADD.D: 00000000000100001
                    0x00021 => {
                        let result = self.read_reg(rj).wrapping_add(self.read_reg(rk));
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // SUB.W: 00000000000100010
                    0x00022 => {
                        let result =
                            (self.read_reg(rj) as i32).wrapping_sub(self.read_reg(rk) as i32);
                        self.write_reg(rd, result as i32 as i64 as u64);
                        self.pc += 4;
                    }
                    // SUB.D: 00000000000100011
                    0x00023 => {
                        let result = self.read_reg(rj).wrapping_sub(self.read_reg(rk));
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // SLT: 00000000000100100
                    0x00024 => {
                        let result =
                            ((self.read_reg(rj) as i64) < (self.read_reg(rk) as i64)) as u64;
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // SLTU: 00000000000100101
                    0x00025 => {
                        let result = (self.read_reg(rj) < self.read_reg(rk)) as u64;
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // AND: 00000000000101001
                    0x00029 => {
                        let result = self.read_reg(rj) & self.read_reg(rk);
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // OR: 00000000000101010
                    0x0002A => {
                        let result = self.read_reg(rj) | self.read_reg(rk);
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // XOR: 00000000000101011
                    0x0002B => {
                        let result = self.read_reg(rj) ^ self.read_reg(rk);
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // NOR: 00000000000101000
                    0x00028 => {
                        let result = !(self.read_reg(rj) | self.read_reg(rk));
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // SLL.D: 00000000000110001
                    0x00031 => {
                        let shamt = self.read_reg(rk) & 0x3F;
                        let result = self.read_reg(rj) << shamt;
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // SRL.D: 00000000000110010
                    0x00032 => {
                        let shamt = self.read_reg(rk) & 0x3F;
                        let result = self.read_reg(rj) >> shamt;
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    // SRA.D: 00000000000110011
                    0x00033 => {
                        let shamt = self.read_reg(rk) & 0x3F;
                        let result = ((self.read_reg(rj) as i64) >> shamt) as u64;
                        self.write_reg(rd, result);
                        self.pc += 4;
                    }
                    _ => {
                        // 检查分支和跳转指令
                        match op_31_26 {
                            // B: 010100 + offs[25:0]
                            0b010100 => {
                                let offs_15_0 = insn & 0xFFFF;
                                let offs_25_16 = (insn >> 16) & 0x3FF;
                                let raw = (offs_25_16 << 16) | offs_15_0;
                                let offset = Self::sign_extend_32(raw, 26) * 4;
                                self.pc = (self.pc as i64).wrapping_add(offset) as u64;
                            }
                            // BL: 010101 + offs[25:0]
                            0b010101 => {
                                let offs_15_0 = insn & 0xFFFF;
                                let offs_25_16 = (insn >> 16) & 0x3FF;
                                let raw = (offs_25_16 << 16) | offs_15_0;
                                let offset = Self::sign_extend_32(raw, 26) * 4;
                                self.write_reg(1, self.pc + 4); // r1 = ra
                                self.pc = (self.pc as i64).wrapping_add(offset) as u64;
                            }
                            // BEQ: 010110
                            0b010110 => {
                                let offs = Self::sign_extend_32(insn & 0xFFFF, 16) * 4;
                                if self.read_reg(rj) == self.read_reg(rd) {
                                    self.pc = (self.pc as i64).wrapping_add(offs) as u64;
                                } else {
                                    self.pc += 4;
                                }
                            }
                            // BNE: 010111
                            0b010111 => {
                                let offs = Self::sign_extend_32(insn & 0xFFFF, 16) * 4;
                                if self.read_reg(rj) != self.read_reg(rd) {
                                    self.pc = (self.pc as i64).wrapping_add(offs) as u64;
                                } else {
                                    self.pc += 4;
                                }
                            }
                            // JIRL: 010011
                            0b010011 => {
                                let offs = Self::sign_extend_32((insn >> 10) & 0xFFFF, 16) * 4;
                                let target =
                                    (self.read_reg(rj) as i64).wrapping_add(offs) as u64;
                                self.write_reg(rd, self.pc + 4);
                                self.pc = target;
                            }
                            // LU12I.W: 0001010
                            _ if (insn >> 25) == 0b0001010 => {
                                let si20 = Self::sign_extend_32((insn >> 5) & 0xFFFFF, 20);
                                self.write_reg(rd, (si20 << 12) as u64);
                                self.pc += 4;
                            }
                            // LU32I.D: 0001011
                            _ if (insn >> 25) == 0b0001011 => {
                                let si20 = Self::sign_extend_32((insn >> 5) & 0xFFFFF, 20);
                                let old = self.read_reg(rd) & 0xFFFF_FFFF;
                                self.write_reg(rd, old | ((si20 as u64) << 32));
                                self.pc += 4;
                            }
                            // SYSCALL: 00000000001010110 (op[31:15])
                            _ if op_31_15 == 0x00056 => {
                                self.halted = true;
                                self.pc += 4;
                            }
                            // BREAK: 00000000001010100 (op[31:15])
                            _ if op_31_15 == 0x00054 => {
                                self.halted = true;
                                self.pc += 4;
                            }
                            _ => return Err(CpuError::InvalidOpcode(insn)),
                        }
                    }
                }
            }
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
