# FerrumVM 架构概述

## 设计理念

FerrumVM 的核心思路是在一台宿主机上通过软件仿真运行不同 CPU 架构的操作系统。与 QEMU 类似，FerrumVM 实现了完整的系统模式仿真（System-mode Emulation），但以 UEFI 应用的形式直接从固件启动，无需依赖宿主操作系统。

### 三层架构模型

FerrumVM 的运行涉及三个维度的架构概念：

| 维度 | 含义 | 示例 |
|------|------|------|
| **Build** | 执行编译的机器架构 | 开发者的 x86_64 工作站 |
| **Host** | FerrumVM UEFI 应用运行的目标机器架构 | x86_64 或 AArch64 服务器 |
| **Target** | 客户机仿真的目标架构（运行时配置） | 任意支持的架构 |

## 支持的架构

| 架构 | Host 支持 | Target 仿真 | 状态 |
|------|-----------|-------------|------|
| x86_64 | UEFI 启动 | CPU 仿真器已实现 | 可用 |
| AArch64 | UEFI 启动 | CPU 仿真器已实现 | 可用 |
| RISC-V64 | 计划中 | CPU 仿真器开发中 | 开发中 |
| LoongArch64 | 计划中 | CPU 仿真器开发中 | 开发中 |

## 模块组成

### ferrumvm_core — 核心仿真引擎

`ferrumvm_core` 是一个 `no_std` 库，提供所有与架构仿真相关的核心功能：

#### arch 模块

- `Architecture` 枚举：定义支持的四种 CPU 架构
- `host_arch()` ：编译期检测宿主机架构（基于 `target_arch`）
- `cross_targets()`：返回当前架构可仿真的其他目标架构列表

#### cpu 模块

- `Cpu` trait：定义跨架构 CPU 仿真的统一接口
  - `reset()` — 重置 CPU 状态
  - `step()` — 执行单条指令（取指-解码-执行）
  - `get_pc()` / `set_pc()` — 程序计数器读写
  - `is_halted()` — 查询 CPU 是否已停机
- `CpuError` 枚举：`InvalidOpcode`、`InvalidAddress`、`ExecutionHalted`
- `create_cpu()` 工厂函数：根据目标架构动态创建仿真器实例

各架构的仿真器实现：

- **X86_64Cpu**：16 个通用寄存器（RAX-R15）、RIP、RFLAGS；支持 NOP、HLT、MOV、ADD、SUB、CMP、JMP、JZ/JNZ、PUSH、POP、RET、INT 等指令
- **AArch64Cpu**：31 个通用寄存器（X0-X30）、SP、PC、NZCV 标志；支持 NOP、HLT、SVC、RET、BR、B、B.cond、MOVZ、MOVK、ADD、SUB、SUBS、STR、LDR 等指令
- **RiscV64Cpu**：开发中
- **LoongArch64Cpu**：开发中

#### memory 模块

- `GuestMemory` trait：抽象客户机物理内存访问接口
  - 支持 8/16/32/64 位读写和批量字节操作
- `LinearMemory`：基于 `Vec<u8>` 的平坦线性内存实现，支持基地址偏移

#### device 模块

- `Device` trait：定义内存映射 I/O 设备接口（`read`、`write`、`name`）
- `Serial16550`：16550 UART 串口仿真，支持 TX/RX、DLAB 波特率配置

### ferrumvm_boot — UEFI 启动管理器

`ferrumvm_boot` 是编译为 UEFI 应用的可执行程序，负责：

#### 启动流程

```
UEFI 固件 → ferrumvm_boot.efi 入口
  → 初始化 UEFI 服务（日志、分配器、看门狗）
  → 加载配置文件（\EFI\ferrumvm\config.txt）
  → 显示启动菜单（方向键选择、Enter 启动、Q 退出）
  → 用户选择 OS 条目
  → 从 EFI 分区读取镜像文件
  → 分配 64 MiB 虚拟内存
  → 创建目标架构的 CPU 仿真器
  → 执行仿真循环（最大 100 万步）
  → 显示结果，返回菜单
```

#### 各模块职责

- **config.rs**：解析 INI 风格配置文件，定义 `BootConfig` 和 `OsEntry` 结构
- **loader.rs**：从 EFI 文件系统加载 OS 镜像，初始化内存和 CPU 并执行仿真
- **ui.rs**：基于 UEFI 文本控制台的交互式启动菜单，支持键盘导航和彩色显示

## 数据流

```
                    ┌──────────────────────────┐
                    │      UEFI 固件 / QEMU     │
                    └────────────┬─────────────┘
                                 │
                    ┌────────────▼─────────────┐
                    │    ferrumvm_boot.efi      │
                    │  ┌─────────────────────┐  │
                    │  │    启动菜单 (UI)     │  │
                    │  └──────────┬──────────┘  │
                    │             │              │
                    │  ┌──────────▼──────────┐  │
                    │  │  配置解析 (Config)   │  │
                    │  └──────────┬──────────┘  │
                    │             │              │
                    │  ┌──────────▼──────────┐  │
                    │  │  镜像加载 (Loader)   │  │
                    │  └──────────┬──────────┘  │
                    └─────────────┼─────────────┘
                                  │
                    ┌─────────────▼─────────────┐
                    │      ferrumvm_core         │
                    │  ┌───────┐ ┌────────────┐  │
                    │  │  CPU  │ │   Memory   │  │
                    │  │ 仿真器│ │  管理器    │  │
                    │  └───┬───┘ └─────┬──────┘  │
                    │      │           │          │
                    │  ┌───▼───────────▼──────┐  │
                    │  │   Device 设备仿真     │  │
                    │  └──────────────────────┘  │
                    └───────────────────────────┘
```
