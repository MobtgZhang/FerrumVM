# FerrumVM

FerrumVM 是一个用 Rust 编写的跨架构虚拟机仿真器。它以 UEFI 应用的形式直接从固件启动，通过软件仿真在一种 CPU 架构的宿主机上运行另一种架构的操作系统镜像。

## 项目概述

- **跨架构仿真**：支持 x86_64、AArch64、RISC-V64、LoongArch64 四种架构之间的互相仿真
- **裸机启动**：编译为 UEFI 应用（`no_std` + `no_main`），无需依赖操作系统即可运行
- **启动菜单 UI**：提供交互式文本界面，支持方向键选择并启动不同架构的 OS 镜像
- **模块化设计**：核心仿真引擎（`ferrumvm_core`）与启动管理器（`ferrumvm_boot`）分离，便于扩展
- **设备仿真**：内置 16550 UART 串口等虚拟设备，提供标准 I/O 支持

## 项目结构

```
FerrumVM/
├── ferrumvm_core/       # 核心库：CPU 仿真、内存管理、设备仿真
│   └── src/
│       ├── arch.rs      # 架构定义与检测
│       ├── cpu/         # 各架构 CPU 仿真器（x86_64, AArch64, RISC-V64, LoongArch64）
│       ├── memory/      # 客户机物理内存管理
│       └── device/      # 虚拟设备（16550 UART 等）
├── ferrumvm_boot/       # UEFI 启动管理器
│   └── src/
│       ├── main.rs      # UEFI 入口
│       ├── config.rs    # 启动配置解析
│       ├── loader.rs    # 镜像加载与仿真执行
│       └── ui.rs        # 启动菜单 UI
├── tools/               # 构建、运行、安装、清理脚本
└── docs/                # 项目文档
```

## 快速开始

```bash
# 安装依赖并构建
./tools/install.sh

# 或手动构建
./tools/build.sh

# 在 QEMU 中运行
./tools/run_qemu.sh
```

详细文档请参阅 [docs/](docs/) 目录。

## 许可证

MIT OR Apache-2.0
