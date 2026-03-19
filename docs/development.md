# 开发指南

## 开发环境搭建

### 基本要求

- Rust stable 工具链（通过 `rustup` 管理）
- UEFI 编译目标：`x86_64-unknown-uefi`、`aarch64-unknown-uefi`
- QEMU + UEFI 固件（用于测试）

```bash
# 添加 UEFI 编译目标
rustup target add x86_64-unknown-uefi aarch64-unknown-uefi
```

### 项目结构

```
FerrumVM/
├── Cargo.toml           # Workspace 定义
├── rust-toolchain.toml  # Rust 工具链配置
├── ferrumvm_core/       # 核心库 crate（no_std）
├── ferrumvm_boot/       # UEFI 启动应用 crate（no_std + no_main）
├── tools/               # Shell 工具脚本
└── docs/                # 项目文档
```

### Workspace 结构

项目使用 Cargo Workspace 组织两个 crate：

- **ferrumvm_core**：`no_std` 库，可选 `alloc` feature，被 `ferrumvm_boot` 依赖
- **ferrumvm_boot**：`no_std` + `no_main` 可执行文件，依赖 `ferrumvm_core` 和 `uefi` crate

## 开发工作流

### 日常开发循环

```bash
# 1. 编辑代码
# 2. 构建并检查编译错误
./tools/build.sh

# 3. 在 QEMU 中测试
./tools/run_qemu.sh

# 4. 清理
./tools/clean.sh
```

### 仅构建核心库（快速迭代）

```bash
cargo build -p ferrumvm_core
```

核心库不依赖 UEFI，可在普通 Rust 环境下编译和测试。

## 添加新的 CPU 架构仿真器

以添加 RISC-V64 仿真器为例：

### 1. 创建仿真器文件

在 `ferrumvm_core/src/cpu/` 下创建 `riscv64.rs`：

```rust
use super::{Cpu, CpuError};
use crate::memory::GuestMemory;

#[derive(Debug)]
pub struct RiscV64Cpu {
    /// 32 个通用寄存器 x0-x31（x0 恒为 0）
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

        // 在此实现指令解码和执行
        // ...

        Err(CpuError::InvalidOpcode(insn))
    }

    fn get_pc(&self) -> u64 { self.pc }
    fn set_pc(&mut self, pc: u64) { self.pc = pc; }
    fn is_halted(&self) -> bool { self.halted }
}
```

### 2. 注册模块

在 `ferrumvm_core/src/cpu/mod.rs` 中确保已声明模块：

```rust
pub mod riscv64;
```

### 3. 注册到工厂函数

在 `create_cpu()` 函数中已有对应的 `Architecture::RiscV64` 分支，确保实例化逻辑正确即可。

### 4. 逐步实现指令

建议的实现顺序：

1. NOP（空操作）— 验证取指循环
2. ECALL / EBREAK — 系统调用和断点（可用于停机）
3. LUI / AUIPC — 立即数加载
4. 算术指令：ADD、SUB、AND、OR、XOR 等
5. 分支指令：BEQ、BNE、BLT 等
6. 访存指令：LW、SW、LD、SD 等
7. JAL、JALR — 跳转与链接

## 添加新的虚拟设备

### 1. 创建设备文件

在 `ferrumvm_core/src/device/` 下创建新文件，实现 `Device` trait：

```rust
use super::Device;

pub struct MyDevice {
    // 设备状态
}

impl Device for MyDevice {
    fn read(&mut self, offset: u64, size: u32) -> u64 {
        // 处理寄存器读取
        0
    }

    fn write(&mut self, offset: u64, size: u32, value: u64) {
        // 处理寄存器写入
    }

    fn name(&self) -> &str {
        "My Device"
    }
}
```

### 2. 注册模块

在 `ferrumvm_core/src/device/mod.rs` 中添加模块声明。

## no_std 开发注意事项

### 可用与不可用的功能

| 可用 | 不可用 |
|------|--------|
| `core` 标准类型 | `std::io`、`std::fs` |
| `alloc`（Vec、String、Box 等） | `std::net` |
| `log` crate 宏 | `println!`（使用 `log::info!` 替代）|
| UEFI 服务（文件系统、控制台） | 操作系统 API |

### 内存分配

- `ferrumvm_core` 通过 `alloc` feature 控制是否启用堆分配
- `ferrumvm_boot` 使用 `uefi` crate 的 `global_allocator` feature 提供 UEFI 内存分配器
- 仿真器中使用 `Vec`、`Box` 等类型时需确保 `alloc` feature 已启用

### 日志输出

使用 `log` crate 的宏进行日志输出，`uefi` crate 的 `logger` feature 会将日志输出到 UEFI 控制台：

```rust
use log::info;
info!("FerrumVM: loaded {} bytes", data.len());
```

## 代码风格

- 遵循标准 Rust 格式化（`cargo fmt`）
- 公共 API 使用中文或英文文档注释（`///`）
- 每个 CPU 指令解码分支添加简短注释说明指令格式
- 错误处理优先使用 `Result` 和 `CpuError`/`MemoryError`

## 测试

由于项目为 `no_std` 环境，单元测试策略如下：

- **ferrumvm_core**：可在普通环境下进行单元测试（需条件编译 `#[cfg(test)]`）
- **ferrumvm_boot**：依赖 UEFI 运行时，通过 QEMU 进行集成测试

```bash
# 运行核心库测试（在支持 std 的环境下）
cargo test -p ferrumvm_core

# 在 QEMU 中进行集成测试
./tools/run_qemu.sh
```

## 参考资料

### 指令集手册

- [Intel x86_64 Software Developer's Manual](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html)
- [ARM Architecture Reference Manual (ARMv8-A)](https://developer.arm.com/documentation/ddi0487/latest)
- [RISC-V ISA Specifications](https://riscv.org/technical/specifications/)
- [LoongArch Reference Manual](https://loongson.github.io/LoongArch-Documentation/)

### UEFI 开发

- [UEFI Specification](https://uefi.org/specifications)
- [Rust uefi crate 文档](https://docs.rs/uefi/)

### 虚拟化参考

- [QEMU 源码](https://github.com/qemu/qemu) — TCG（Tiny Code Generator）架构
