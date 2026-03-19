# 构建指南

## 前置要求

### Rust 工具链

FerrumVM 使用 Rust `stable` 通道，并需要以下 UEFI 编译目标：

- `x86_64-unknown-uefi`
- `aarch64-unknown-uefi`

项目根目录的 `rust-toolchain.toml` 已声明这些配置，`rustup` 会在首次构建时自动安装。

### 系统依赖

| 依赖 | 用途 | 安装方式（Ubuntu/Debian） |
|------|------|--------------------------|
| QEMU | 运行和测试 UEFI 应用 | `sudo apt install qemu-system-x86 qemu-system-arm qemu-utils` |
| OVMF | x86_64 UEFI 固件 | `sudo apt install ovmf` |
| AAVMF | AArch64 UEFI 固件 | `sudo apt install qemu-efi-aarch64` |

其他发行版的安装命令：

```bash
# Fedora
sudo dnf install qemu-system-x86-core qemu-system-aarch64-core edk2-ovmf edk2-aarch64

# Arch Linux
sudo pacman -S qemu-full edk2-ovmf edk2-armvirt

# openSUSE
sudo zypper install qemu-x86 qemu-arm qemu-tools qemu-ovmf-x86_64 qemu-uefi-aarch64
```

### 一键安装依赖

```bash
./tools/install.sh --deps-only
```

此命令会自动检测发行版并安装所需依赖（包括 Rust 工具链）。

## 构建方式

### 使用构建脚本

```bash
# 自动检测当前架构，以 debug 模式构建
./tools/build.sh

# Release 模式构建
./tools/build.sh --release

# 为指定 Host 架构交叉编译
./tools/build.sh --host aarch64

# 为所有支持的架构构建
./tools/build.sh --host all
```

### 手动使用 Cargo

```bash
# 构建核心库
cargo build -p ferrumvm_core

# 构建 UEFI 应用（x86_64）
cargo build --target x86_64-unknown-uefi -p ferrumvm_boot

# 构建 UEFI 应用（AArch64）
cargo build --target aarch64-unknown-uefi -p ferrumvm_boot
```

## 构建产物

构建完成后，主要产物位于 `target/` 目录：

| 产物 | 路径 | 说明 |
|------|------|------|
| 核心库 | `target/debug/libferrumvm_core.rlib` | ferrumvm_core 编译结果 |
| x86_64 EFI | `target/x86_64-unknown-uefi/debug/ferrumvm_boot.efi` | x86_64 UEFI 可执行文件 |
| AArch64 EFI | `target/aarch64-unknown-uefi/debug/ferrumvm_boot.efi` | AArch64 UEFI 可执行文件 |

Release 模式下路径中的 `debug` 替换为 `release`。

## 清理

```bash
# 清理 Cargo 构建产物
./tools/clean.sh

# 同时清理 VM 运行时数据
./tools/clean.sh --vm-data

# 指定 VM 数据目录
./tools/clean.sh --vm-data --vm-dir /path/to/vm-data
```

## 安装到系统

```bash
# 默认安装到 /usr/local
./tools/install.sh

# 自定义安装前缀
./tools/install.sh --prefix /opt/ferrumvm

# 为所有架构构建并安装
./tools/install.sh --host all

# 卸载
./tools/install.sh --uninstall
```

安装后可通过 `ferrumvm` 命令使用：

```bash
ferrumvm info       # 查看环境信息
ferrumvm run        # 启动虚拟机
ferrumvm --help     # 查看帮助
```
