pub mod aarch64;
pub mod loongarch64;
pub mod riscv64;
pub mod x86_64;

use crate::arch::Architecture;

#[derive(Debug)]
pub enum CpuError {
    InvalidOpcode(u32),
    InvalidAddress(u64),
    ExecutionHalted,
}

/// 跨架构 CPU 仿真 trait。
/// 每种 target 架构实现此 trait 以提供取指-解码-执行循环。
pub trait Cpu {
    fn reset(&mut self);
    fn step(&mut self, memory: &mut dyn crate::memory::GuestMemory) -> Result<(), CpuError>;
    fn get_pc(&self) -> u64;
    fn set_pc(&mut self, pc: u64);
    fn is_halted(&self) -> bool;
}

/// 根据目标架构创建对应的 CPU 仿真器实例。
/// 返回 (cpu, 栈指针寄存器初始值设置闭包)。
///
/// `mem_size` 用于设定合理的栈指针初始位置。
#[cfg(feature = "alloc")]
pub fn create_cpu(
    target: Architecture,
    mem_size: usize,
) -> (alloc::boxed::Box<dyn Cpu>, fn(&mut dyn core::any::Any, usize)) {
    match target {
        Architecture::X86_64 => {
            let mut cpu = x86_64::X86_64Cpu::new();
            cpu.set_pc(0);
            cpu.regs[x86_64::RSP] = (mem_size - 4096) as u64;
            (alloc::boxed::Box::new(cpu), |_, _| {})
        }
        Architecture::AArch64 => {
            let mut cpu = aarch64::AArch64Cpu::new();
            cpu.set_pc(0);
            cpu.sp = (mem_size - 4096) as u64;
            (alloc::boxed::Box::new(cpu), |_, _| {})
        }
        Architecture::RiscV64 => {
            let mut cpu = riscv64::RiscV64Cpu::new();
            cpu.set_pc(0);
            cpu.x[2] = (mem_size - 4096) as u64; // sp = x2
            (alloc::boxed::Box::new(cpu), |_, _| {})
        }
        Architecture::LoongArch64 => {
            let mut cpu = loongarch64::LoongArch64Cpu::new();
            cpu.set_pc(0);
            cpu.r[3] = (mem_size - 4096) as u64; // sp = r3
            (alloc::boxed::Box::new(cpu), |_, _| {})
        }
    }
}
