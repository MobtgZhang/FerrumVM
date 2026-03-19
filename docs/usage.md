# 使用指南

## 在 QEMU 中运行

FerrumVM 通过 QEMU 模拟 UEFI 环境来运行。`run_qemu.sh` 脚本自动完成构建、创建虚拟磁盘、安装 EFI 文件和启动 QEMU 的全过程。

### 基本用法

```bash
# 自动检测 Host 架构并启动
./tools/run_qemu.sh

# 以 AArch64 Host 架构启动
./tools/run_qemu.sh --host aarch64

# 以 x86_64 Host 架构启动
./tools/run_qemu.sh --host x86_64
```

### 加载 ISO 镜像

```bash
# 加载 ISO 并指定目标仿真架构
./tools/run_qemu.sh --iso /path/to/os.iso --target-arch x86_64

# 自定义虚拟机资源
./tools/run_qemu.sh --iso /path/to/os.iso --ram 4G --cpus 4
```

### 全部选项

| 选项 | 说明 | 默认值 |
|------|------|--------|
| `--host ARCH` | QEMU Host 架构（x86_64, aarch64） | 自动检测 |
| `--iso PATH` | 加载的 ISO 镜像路径 | 无 |
| `--target-arch ARCH` | ISO 的目标仿真架构 | x86_64 |
| `--install` | 强制重新安装（重建磁盘和 ESP） | — |
| `--boot` | 仅从磁盘启动（跳过构建） | — |
| `--ram SIZE` | 虚拟机内存 | 2G |
| `--cpus N` | CPU 核心数 | 2 |
| `--disk-size SIZE` | 数据磁盘大小 | 40G |
| `--vm-dir DIR` | VM 数据存储目录 | ~/ferrumvm-data |
| `--vnc PORT` | 使用 VNC 显示 | 无 |

### 启动流程

`run_qemu.sh` 按以下步骤执行：

1. **构建**：调用 `cargo build` 编译 `ferrumvm_boot`（可通过 `--boot` 跳过）
2. **初始化 VM 环境**：创建 UEFI 变量存储和虚拟磁盘
3. **安装到 ESP**：将 EFI 文件和配置部署到模拟的 EFI 系统分区
4. **启动 QEMU**：以 UEFI 模式启动虚拟机

### VM 数据目录结构

```
~/ferrumvm-data/
└── <arch>/                 # 按 Host 架构分目录
    ├── ferrumvm_disk.qcow2 # 数据磁盘
    ├── efivars.fd          # UEFI 变量存储
    └── esp/                # EFI 系统分区
        └── EFI/
            ├── BOOT/
            │   └── BOOTX64.EFI (或 BOOTAA64.EFI)
            └── ferrumvm/
                ├── config.txt
                └── images/
                    ├── demo_x86.bin
                    ├── demo_arm.bin
                    ├── demo_riscv.bin
                    └── demo_la64.bin
```

## 启动菜单操作

FerrumVM 启动后会显示交互式文本菜单：

```
  +====================================================+
  |    FerrumVM Boot Manager v0.1.0 [x86_64 Host]      |
  +====================================================+
  |   Select an operating system to boot:              |
  |                                                    |
  | > [1] Demo x86_64 (x86_64)                        |
  |   [2] Demo AArch64 (aarch64)                       |
  |   [3] Demo RISC-V64 (riscv64)                      |
  |   [4] Demo LoongArch64 (loongarch64)               |
  +====================================================+
  |  Arrow keys: navigate  Enter: boot  Q: quit       |
  +====================================================+
```

### 键盘操作

| 按键 | 功能 |
|------|------|
| ↑ / ↓ | 上下移动选择 |
| Enter | 启动选中的 OS |
| Q | 退出并关机 |
| R | 刷新界面 |
| Esc | 退出 |

### 启动 OS

选择并按 Enter 后，FerrumVM 将：

1. 从 EFI 分区读取对应的镜像文件
2. 分配 64 MiB 虚拟内存
3. 初始化目标架构的 CPU 仿真器（设置 PC 和栈指针）
4. 逐指令仿真执行（最多 100 万步）
5. 显示执行结果（指令数、仿真状态）
6. 按任意键返回菜单

## 网络访问

QEMU 默认配置了端口转发：

- 宿主机 `2222` 端口 → 虚拟机 `22` 端口（SSH）

```bash
ssh -p 2222 user@localhost
```

## 使用已安装的 ferrumvm 命令

通过 `install.sh` 安装后，可使用全局命令：

```bash
# 查看环境信息
ferrumvm info

# 启动虚拟机
ferrumvm run

# 以 AArch64 Host 加载 ISO
ferrumvm run --host aarch64 --iso /path/to/os.iso

# 自定义资源
ferrumvm run --ram 4G --cpus 4

# 从源码重新构建
ferrumvm build --release

# 清理
ferrumvm clean

# 查看版本
ferrumvm version
```
