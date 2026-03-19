use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use log::info;

use ferrumvm_core::arch::host_arch_name;
use ferrumvm_core::cpu::{create_cpu, Cpu, CpuError};
use ferrumvm_core::memory::LinearMemory;

use crate::config::OsEntry;

const VM_MEMORY_SIZE: usize = 64 * 1024 * 1024; // 64 MiB
const MAX_STEPS: u64 = 1_000_000;

/// 从 EFI 系统分区加载 OS 镜像，使用对应架构的仿真器执行。
/// 返回执行的指令数。
pub fn load_and_run(entry: &OsEntry) -> Result<u64, String> {
    info!(
        "[{}->{}] Loading image: {} ({})",
        host_arch_name(),
        entry.arch,
        entry.name,
        entry.arch
    );

    let image_data = read_image_file(&entry.path)?;
    info!("Read {} bytes from {}", image_data.len(), entry.path);

    if image_data.is_empty() {
        return Err(String::from("Image file is empty"));
    }

    let mut memory = LinearMemory::new(VM_MEMORY_SIZE, 0);
    memory
        .load(0, &image_data)
        .map_err(|_| String::from("Image too large for VM memory"))?;

    let (cpu, _) = create_cpu(entry.arch, VM_MEMORY_SIZE);
    execute(cpu, &mut memory)
}

fn execute(mut cpu: alloc::boxed::Box<dyn Cpu>, memory: &mut LinearMemory) -> Result<u64, String> {
    let mut steps: u64 = 0;

    while !cpu.is_halted() && steps < MAX_STEPS {
        match cpu.step(memory) {
            Ok(()) => steps += 1,
            Err(CpuError::ExecutionHalted) => break,
            Err(CpuError::InvalidOpcode(op)) => {
                info!("Invalid opcode {:#X} at PC={:#X}", op, cpu.get_pc());
                return Ok(steps);
            }
            Err(CpuError::InvalidAddress(addr)) => {
                info!("Invalid memory access at {:#X}", addr);
                return Ok(steps);
            }
        }
    }

    if steps >= MAX_STEPS {
        info!("VM reached maximum step limit ({})", MAX_STEPS);
    }

    Ok(steps)
}

fn read_image_file(path: &str) -> Result<Vec<u8>, String> {
    let sfs = uefi::boot::get_image_file_system(uefi::boot::image_handle())
        .map_err(|_| String::from("Cannot access EFI file system"))?;
    let mut fs = uefi::fs::FileSystem::new(sfs);

    let mut buf = [0u16; 256];
    let mut len = 0;
    for ch in path.encode_utf16() {
        if len >= 255 {
            break;
        }
        buf[len] = ch;
        len += 1;
    }
    buf[len] = 0;

    let cstr = unsafe { uefi::CStr16::from_u16_with_nul_unchecked(&buf[..=len]) };

    fs.read(cstr)
        .map_err(|_| format!("Cannot read file: {}", path))
}
