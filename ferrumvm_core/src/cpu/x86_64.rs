use super::{Cpu, CpuError};
use crate::memory::GuestMemory;

pub const RAX: usize = 0;
pub const RCX: usize = 1;
pub const RDX: usize = 2;
pub const RBX: usize = 3;
pub const RSP: usize = 4;
pub const RBP: usize = 5;
pub const RSI: usize = 6;
pub const RDI: usize = 7;
pub const R8: usize = 8;
pub const R9: usize = 9;
pub const R10: usize = 10;
pub const R11: usize = 11;
pub const R12: usize = 12;
pub const R13: usize = 13;
pub const R14: usize = 14;
pub const R15: usize = 15;

const FLAG_ZF: u64 = 1 << 6;
const FLAG_SF: u64 = 1 << 7;

#[derive(Debug)]
pub struct X86_64Cpu {
    pub regs: [u64; 16],
    pub rip: u64,
    pub rflags: u64,
    halted: bool,
}

impl Default for X86_64Cpu {
    fn default() -> Self {
        Self {
            regs: [0u64; 16],
            rip: 0,
            rflags: 0x2,
            halted: false,
        }
    }
}

impl X86_64Cpu {
    pub fn new() -> Self {
        Self::default()
    }

    fn update_flags_sub(&mut self, a: u64, b: u64, result: u64) {
        self.rflags &= !(FLAG_ZF | FLAG_SF);
        if result == 0 {
            self.rflags |= FLAG_ZF;
        }
        if result & (1 << 63) != 0 {
            self.rflags |= FLAG_SF;
        }
        let _ = (a, b);
    }
}

impl Cpu for X86_64Cpu {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn step(&mut self, memory: &mut dyn GuestMemory) -> Result<(), CpuError> {
        if self.halted {
            return Err(CpuError::ExecutionHalted);
        }

        let opcode = memory
            .read_u8(self.rip)
            .map_err(|_| CpuError::InvalidAddress(self.rip))?;

        match opcode {
            // NOP
            0x90 => {
                self.rip += 1;
            }

            // HLT
            0xF4 => {
                self.halted = true;
                self.rip += 1;
            }

            // REX.W prefix (0x48) — 64-bit operand size
            0x48 => {
                let next = memory
                    .read_u8(self.rip + 1)
                    .map_err(|_| CpuError::InvalidAddress(self.rip + 1))?;
                match next {
                    // MOV r64, imm64 (REX.W + B8+rd)
                    0xB8..=0xBF => {
                        let reg = (next - 0xB8) as usize;
                        let imm = memory
                            .read_u64(self.rip + 2)
                            .map_err(|_| CpuError::InvalidAddress(self.rip + 2))?;
                        self.regs[reg] = imm;
                        self.rip += 10;
                    }
                    // ADD rax, imm32 (REX.W + 05)
                    0x05 => {
                        let imm = memory
                            .read_u32(self.rip + 2)
                            .map_err(|_| CpuError::InvalidAddress(self.rip + 2))?
                            as i32 as i64 as u64;
                        self.regs[RAX] = self.regs[RAX].wrapping_add(imm);
                        self.rip += 6;
                    }
                    // SUB rax, imm32 (REX.W + 2D)
                    0x2D => {
                        let imm = memory
                            .read_u32(self.rip + 2)
                            .map_err(|_| CpuError::InvalidAddress(self.rip + 2))?
                            as i32 as i64 as u64;
                        let result = self.regs[RAX].wrapping_sub(imm);
                        self.update_flags_sub(self.regs[RAX], imm, result);
                        self.regs[RAX] = result;
                        self.rip += 6;
                    }
                    // CMP rax, imm32 (REX.W + 3D)
                    0x3D => {
                        let imm = memory
                            .read_u32(self.rip + 2)
                            .map_err(|_| CpuError::InvalidAddress(self.rip + 2))?
                            as i32 as i64 as u64;
                        let result = self.regs[RAX].wrapping_sub(imm);
                        self.update_flags_sub(self.regs[RAX], imm, result);
                        self.rip += 6;
                    }
                    _ => return Err(CpuError::InvalidOpcode(((opcode as u32) << 8) | next as u32)),
                }
            }

            // MOV r32, imm32 (B8+rd)
            0xB8..=0xBF => {
                let reg = (opcode - 0xB8) as usize;
                let imm = memory
                    .read_u32(self.rip + 1)
                    .map_err(|_| CpuError::InvalidAddress(self.rip + 1))?;
                self.regs[reg] = imm as u64;
                self.rip += 5;
            }

            // JMP rel8
            0xEB => {
                let offset = memory
                    .read_u8(self.rip + 1)
                    .map_err(|_| CpuError::InvalidAddress(self.rip + 1))?
                    as i8;
                self.rip = (self.rip as i64 + 2 + offset as i64) as u64;
            }

            // JZ/JE rel8
            0x74 => {
                let offset = memory
                    .read_u8(self.rip + 1)
                    .map_err(|_| CpuError::InvalidAddress(self.rip + 1))?
                    as i8;
                self.rip += 2;
                if self.rflags & FLAG_ZF != 0 {
                    self.rip = (self.rip as i64 + offset as i64) as u64;
                }
            }

            // JNZ/JNE rel8
            0x75 => {
                let offset = memory
                    .read_u8(self.rip + 1)
                    .map_err(|_| CpuError::InvalidAddress(self.rip + 1))?
                    as i8;
                self.rip += 2;
                if self.rflags & FLAG_ZF == 0 {
                    self.rip = (self.rip as i64 + offset as i64) as u64;
                }
            }

            // INT imm8
            0xCD => {
                let int_num = memory
                    .read_u8(self.rip + 1)
                    .map_err(|_| CpuError::InvalidAddress(self.rip + 1))?;
                self.rip += 2;
                if int_num == 0x80 {
                    self.halted = true;
                }
            }

            // RET (near)
            0xC3 => {
                let ret_addr = memory
                    .read_u64(self.regs[RSP])
                    .map_err(|_| CpuError::InvalidAddress(self.regs[RSP]))?;
                self.rip = ret_addr;
                self.regs[RSP] = self.regs[RSP].wrapping_add(8);
            }

            // PUSH r64 (50+rd)
            0x50..=0x57 => {
                let reg = (opcode - 0x50) as usize;
                self.regs[RSP] = self.regs[RSP].wrapping_sub(8);
                memory
                    .write_u64(self.regs[RSP], self.regs[reg])
                    .map_err(|_| CpuError::InvalidAddress(self.regs[RSP]))?;
                self.rip += 1;
            }

            // POP r64 (58+rd)
            0x58..=0x5F => {
                let reg = (opcode - 0x58) as usize;
                let val = memory
                    .read_u64(self.regs[RSP])
                    .map_err(|_| CpuError::InvalidAddress(self.regs[RSP]))?;
                self.regs[reg] = val;
                self.regs[RSP] = self.regs[RSP].wrapping_add(8);
                self.rip += 1;
            }

            _ => return Err(CpuError::InvalidOpcode(opcode as u32)),
        }

        Ok(())
    }

    fn get_pc(&self) -> u64 {
        self.rip
    }

    fn set_pc(&mut self, pc: u64) {
        self.rip = pc;
    }

    fn is_halted(&self) -> bool {
        self.halted
    }
}
