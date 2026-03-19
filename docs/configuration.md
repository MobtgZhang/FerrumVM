# 配置参考

## 配置文件

FerrumVM 的启动配置文件位于 EFI 系统分区的以下路径：

```
\EFI\ferrumvm\config.txt
```

配置文件采用 INI 风格的纯文本格式，支持注释和分段。

## 配置格式

### 基本语法

- 以 `#` 开头的行为注释
- 空行会被忽略
- 使用 `[section]` 定义段
- 使用 `key=value` 定义键值对（等号两侧的空白会被自动去除）

### 段类型

| 段名 | 用途 | 可出现次数 |
|------|------|-----------|
| `[default]` | 全局默认设置 | 1 次 |
| `[os]` | 定义一个可启动的 OS 条目 | 多次 |

## 配置项详解

### [default] 段

| 键 | 类型 | 默认值 | 说明 |
|----|------|--------|------|
| `timeout` | 整数 | 30 | 自动启动倒计时（秒） |
| `default` | 整数 | 0 | 默认选中的 OS 条目索引（从 0 开始） |

### [os] 段

每个 `[os]` 段定义一个可启动的操作系统条目：

| 键 | 类型 | 必填 | 说明 |
|----|------|------|------|
| `name` | 字符串 | 是 | 显示名称（出现在启动菜单中） |
| `arch` | 字符串 | 是 | 目标 CPU 架构 |
| `path` | 字符串 | 是 | 镜像文件在 EFI 分区中的路径 |
| `desc` | 字符串 | 否 | 描述信息（启动时显示） |

### arch 支持的值

| 值 | 架构 | 别名 |
|----|------|------|
| `x86_64` | x86-64 | `x86-64`, `amd64` |
| `aarch64` | ARM 64-bit | `arm64` |
| `riscv64` | RISC-V 64-bit | `riscv` |
| `loongarch64` | LoongArch 64-bit | `loongarch`, `la64` |

## 完整配置示例

```ini
# FerrumVM Boot Configuration

[default]
timeout=30
default=0

[os]
name=Ubuntu Server (x86_64)
arch=x86_64
path=\EFI\ferrumvm\images\ubuntu_x86.bin
desc=Ubuntu 22.04 x86_64 镜像

[os]
name=Debian ARM
arch=aarch64
path=\EFI\ferrumvm\images\debian_arm.bin
desc=Debian 12 AArch64 镜像

[os]
name=Fedora RISC-V
arch=riscv64
path=\EFI\ferrumvm\images\fedora_riscv.bin
desc=Fedora RISC-V64 实验镜像

[os]
name=Loongnix
arch=loongarch64
path=\EFI\ferrumvm\images\loongnix.bin
desc=Loongnix LoongArch64 系统
```

## 默认配置

如果配置文件不存在或解析失败，FerrumVM 将使用内置的默认配置，包含四个 Demo 条目：

| 条目 | 架构 | 镜像路径 | 内容 |
|------|------|----------|------|
| Demo x86_64 | x86_64 | `\EFI\ferrumvm\images\demo_x86.bin` | NOP × 3 + HLT |
| Demo AArch64 | aarch64 | `\EFI\ferrumvm\images\demo_arm.bin` | NOP + HLT |
| Demo RISC-V64 | riscv64 | `\EFI\ferrumvm\images\demo_riscv.bin` | NOP + ECALL |
| Demo LoongArch64 | loongarch64 | `\EFI\ferrumvm\images\demo_la64.bin` | NOP + SYSCALL |

## 镜像文件

镜像文件是目标架构的原始二进制机器码。FerrumVM 将镜像加载到虚拟内存地址 `0x0` 处，并将 PC 设置为 `0x0`，栈指针设置为 `内存大小 - 4096`。

当前虚拟内存大小固定为 **64 MiB**，仿真最大执行步数为 **100 万条指令**。

## 配置文件放置

### QEMU 运行时

`run_qemu.sh` 会自动生成配置文件到 ESP 目录：

```
~/ferrumvm-data/<arch>/esp/EFI/ferrumvm/config.txt
```

可手动编辑此文件添加自定义 OS 条目。

### 物理机部署

将配置文件放置到 EFI 系统分区对应路径：

```
/boot/efi/EFI/ferrumvm/config.txt
```

同时将镜像文件放置到配置中指定的路径。
