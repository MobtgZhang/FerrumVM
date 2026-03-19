#!/bin/bash
#
# FerrumVM — 多架构 QEMU 启动器
#
# 支持在 QEMU 中以不同 Host 架构启动 FerrumVM (UEFI)，
# 然后由 FerrumVM 加载并运行跨架构 OS 镜像。
#
# 三个维度:
#   Build  — 当前运行此脚本的机器
#   Host   — FerrumVM UEFI 运行的 QEMU 模拟的架构 (--host)
#   Target — 客户机仿真架构 (运行时由 FerrumVM 配置)
#
# 用法:
#   ./run_qemu.sh                                  # 自动检测 Host 架构
#   ./run_qemu.sh --host aarch64                   # 以 AArch64 Host 启动
#   ./run_qemu.sh --host x86_64                    # 以 x86_64 Host 启动
#   ./run_qemu.sh --iso /path/to/windows.iso       # 加载 ISO
#   ./run_qemu.sh --iso /path/to.iso --target-arch x86_64 --ram 4G --cpus 4
#
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

# ============================================================
# 颜色输出
# ============================================================
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m'

info()  { echo -e "${GREEN}[INFO]${NC}  $*"; }
warn()  { echo -e "${YELLOW}[WARN]${NC}  $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; exit 1; }

# ============================================================
# 默认配置
# ============================================================

VM_DIR="$HOME/ferrumvm-data"
DISK_SIZE="40G"
VM_CPUS=2
VM_RAM="2G"
VNC_PORT=""

ISO_PATH=""
TARGET_ARCH="x86_64"
HOST_ARCH=""
MODE=""
SKIP_BUILD=0

# ============================================================
# 参数解析
# ============================================================

usage() {
    echo "用法: $0 [选项]"
    echo
    echo "选项:"
    echo "  --host ARCH        QEMU Host 架构 (x86_64, aarch64; 默认: 自动检测)"
    echo "  --iso PATH         指定要加载的 ISO 镜像路径"
    echo "  --target-arch ARCH ISO 的目标仿真架构 (默认: x86_64)"
    echo "  --install          强制重新安装（重建磁盘和 ESP）"
    echo "  --boot             仅从磁盘启动（跳过构建步骤）"
    echo "  --ram SIZE         虚拟机内存 (默认: 2G)"
    echo "  --cpus N           虚拟机 CPU 核心数 (默认: 2)"
    echo "  --disk-size SIZE   磁盘大小 (默认: 40G)"
    echo "  --vm-dir DIR       VM 数据目录 (默认: ~/ferrumvm-data)"
    echo "  --vnc PORT         使用 VNC 显示 (端口号)"
    echo "  -h, --help         显示帮助"
    exit 0
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --host)        HOST_ARCH="$2"; shift 2 ;;
        --iso)         ISO_PATH="$2"; shift 2 ;;
        --target-arch) TARGET_ARCH="$2"; shift 2 ;;
        --install)     MODE="install"; shift ;;
        --boot)        MODE="boot"; SKIP_BUILD=1; shift ;;
        --ram)         VM_RAM="$2"; shift 2 ;;
        --cpus)        VM_CPUS="$2"; shift 2 ;;
        --disk-size)   DISK_SIZE="$2"; shift 2 ;;
        --vm-dir)      VM_DIR="$2"; shift 2 ;;
        --vnc)         VNC_PORT="$2"; shift 2 ;;
        -h|--help)     usage ;;
        *)             error "未知选项: $1\n使用 --help 查看帮助" ;;
    esac
done

# ============================================================
# 自动检测 Host 架构
# ============================================================

detect_host_arch() {
    local machine
    machine=$(uname -m)
    case "$machine" in
        x86_64|amd64)       echo "x86_64" ;;
        aarch64|arm64)       echo "aarch64" ;;
        riscv64)             echo "riscv64" ;;
        loongarch64)         echo "loongarch64" ;;
        *)                   echo "x86_64" ;;
    esac
}

if [ -z "$HOST_ARCH" ]; then
    HOST_ARCH=$(detect_host_arch)
fi

# Host 架构相关变量
case "$HOST_ARCH" in
    x86_64)
        QEMU_SYSTEM="qemu-system-x86_64"
        UEFI_TARGET="x86_64-unknown-uefi"
        EFI_BOOT_NAME="BOOTX64.EFI"
        ;;
    aarch64)
        QEMU_SYSTEM="qemu-system-aarch64"
        UEFI_TARGET="aarch64-unknown-uefi"
        EFI_BOOT_NAME="BOOTAA64.EFI"
        ;;
    *)
        error "当前不支持 Host 架构: $HOST_ARCH (QEMU 启动)\n支持: x86_64, aarch64"
        ;;
esac

VM_DIR="$VM_DIR/$HOST_ARCH"
DISK_IMG="$VM_DIR/ferrumvm_disk.qcow2"
EFIVARS="$VM_DIR/efivars.fd"
ESP_DIR="$VM_DIR/esp"

# ============================================================
# 前置检查
# ============================================================

check_deps() {
    if ! command -v "$QEMU_SYSTEM" &>/dev/null; then
        error "未找到 $QEMU_SYSTEM\n  请安装对应架构的 QEMU"
    fi
    if ! command -v qemu-img &>/dev/null; then
        error "未找到 qemu-img\n  安装: sudo apt install qemu-utils"
    fi
}

# ============================================================
# 查找 UEFI 固件
# ============================================================

find_firmware() {
    FIRMWARE_CODE=""
    FIRMWARE_VARS_TEMPLATE=""

    if [ "$HOST_ARCH" = "aarch64" ]; then
        for candidate in \
            /usr/share/AAVMF/AAVMF_CODE.fd \
            /usr/share/AAVMF/AAVMF_CODE.no-secboot.fd \
            /usr/share/qemu-efi-aarch64/QEMU_EFI.fd \
            /usr/share/edk2/aarch64/QEMU_EFI.fd \
            /usr/share/edk2-armvirt/aarch64/QEMU_EFI-pflash.raw \
            /usr/share/AAVMF/AAVMF_CODE.ms.fd; do
            if [ -f "$candidate" ]; then
                FIRMWARE_CODE="$candidate"
                break
            fi
        done
        for candidate in \
            /usr/share/AAVMF/AAVMF_VARS.fd \
            /usr/share/AAVMF/AAVMF_VARS.no-secboot.fd \
            /usr/share/edk2/aarch64/vars-template-pflash.raw \
            /usr/share/edk2-armvirt/aarch64/vars-template-pflash.raw \
            /usr/share/AAVMF/AAVMF_VARS.ms.fd; do
            if [ -f "$candidate" ]; then
                FIRMWARE_VARS_TEMPLATE="$candidate"
                break
            fi
        done
    elif [ "$HOST_ARCH" = "x86_64" ]; then
        for candidate in \
            /usr/share/OVMF/OVMF_CODE.fd \
            /usr/share/OVMF/OVMF_CODE_4M.fd \
            /usr/share/edk2/ovmf/OVMF_CODE.fd \
            /usr/share/edk2-ovmf/x64/OVMF_CODE.fd \
            /usr/share/qemu/OVMF.fd; do
            if [ -f "$candidate" ]; then
                FIRMWARE_CODE="$candidate"
                break
            fi
        done
        for candidate in \
            /usr/share/OVMF/OVMF_VARS.fd \
            /usr/share/OVMF/OVMF_VARS_4M.fd \
            /usr/share/edk2/ovmf/OVMF_VARS.fd \
            /usr/share/edk2-ovmf/x64/OVMF_VARS.fd; do
            if [ -f "$candidate" ]; then
                FIRMWARE_VARS_TEMPLATE="$candidate"
                break
            fi
        done
    fi

    if [ -z "$FIRMWARE_CODE" ]; then
        error "未找到 ${HOST_ARCH} UEFI 固件！\n  AArch64: sudo apt install qemu-efi-aarch64\n  x86_64:  sudo apt install ovmf"
    fi
}

# ============================================================
# 构建 FerrumVM UEFI 应用
# ============================================================

build_ferrumvm() {
    if [ "$SKIP_BUILD" -eq 1 ]; then
        info "跳过构建步骤 (--boot 模式)"
        return
    fi

    cd "$PROJECT_DIR"

    info "构建 ferrumvm_boot ($UEFI_TARGET)..."
    cargo build --target "$UEFI_TARGET" -p ferrumvm_boot
    info "构建成功"
}

# ============================================================
# 创建/初始化 VM 磁盘和 ESP
# ============================================================

init_vm() {
    mkdir -p "$VM_DIR"

    if [ -n "$FIRMWARE_VARS_TEMPLATE" ] && [ -f "$FIRMWARE_VARS_TEMPLATE" ]; then
        local expected_size
        expected_size=$(stat -c%s "$FIRMWARE_VARS_TEMPLATE")
        local needs_recreate=0

        if [ ! -f "$EFIVARS" ] || [ "$MODE" = "install" ]; then
            needs_recreate=1
        elif [ -f "$EFIVARS" ]; then
            local current_size
            current_size=$(stat -c%s "$EFIVARS")
            if [ "$current_size" != "$expected_size" ]; then
                warn "efivars.fd 大小异常 (${current_size} != ${expected_size})，重新创建"
                needs_recreate=1
            fi
        fi

        if [ "$needs_recreate" -eq 1 ]; then
            info "创建 UEFI 变量存储: $EFIVARS (${expected_size} bytes)"
            cp "$FIRMWARE_VARS_TEMPLATE" "$EFIVARS"
        fi
    else
        warn "未找到 UEFI VARS 模板，将由 QEMU 自动处理"
    fi

    if [ ! -f "$DISK_IMG" ] || [ "$MODE" = "install" ]; then
        info "创建虚拟数据磁盘: $DISK_IMG ($DISK_SIZE)"
        qemu-img create -f qcow2 "$DISK_IMG" "$DISK_SIZE"
    fi
}

# ============================================================
# 安装 FerrumVM 到 ESP 分区
# ============================================================

install_ferrumvm_to_esp() {
    info "准备 EFI System Partition ($HOST_ARCH)..."

    mkdir -p "$ESP_DIR/EFI/BOOT"
    mkdir -p "$ESP_DIR/EFI/ferrumvm/images"

    local efi_src="$PROJECT_DIR/target/$UEFI_TARGET/debug/ferrumvm_boot.efi"

    if [ ! -f "$efi_src" ]; then
        error "未找到 FerrumVM EFI 文件: $efi_src\n  请先构建: cargo build --target $UEFI_TARGET -p ferrumvm_boot"
    fi

    cp "$efi_src" "$ESP_DIR/EFI/BOOT/$EFI_BOOT_NAME"
    info "已安装 FerrumVM → ESP/EFI/BOOT/$EFI_BOOT_NAME"

    generate_config
}

# ============================================================
# 生成 FerrumVM 配置文件
# ============================================================

generate_config() {
    local config_file="$ESP_DIR/EFI/ferrumvm/config.txt"

    cat > "$config_file" << CONFIGEOF
# FerrumVM Boot Configuration
# 由 run_qemu.sh 自动生成
# Host 架构: $HOST_ARCH

[default]
timeout=30
default=0
CONFIGEOF

    if [ -n "$ISO_PATH" ]; then
        local iso_name
        iso_name=$(basename "$ISO_PATH")

        cat >> "$config_file" << CONFIGEOF

[os]
name=$iso_name
arch=$TARGET_ARCH
source=cdrom
desc=从 ISO 加载的 ${TARGET_ARCH} 系统 (通过 FerrumVM 在 ${HOST_ARCH} 上跨架构仿真)
CONFIGEOF

        info "已添加 ISO 配置: $iso_name (target=$TARGET_ARCH, source=cdrom)"
    fi

    cat >> "$config_file" << CONFIGEOF

[os]
name=Demo x86_64
arch=x86_64
path=\\EFI\\ferrumvm\\images\\demo_x86.bin
desc=x86_64 guest on ${HOST_ARCH} host

[os]
name=Demo AArch64
arch=aarch64
path=\\EFI\\ferrumvm\\images\\demo_arm.bin
desc=AArch64 guest on ${HOST_ARCH} host

[os]
name=Demo RISC-V64
arch=riscv64
path=\\EFI\\ferrumvm\\images\\demo_riscv.bin
desc=RISC-V64 guest on ${HOST_ARCH} host

[os]
name=Demo LoongArch64
arch=loongarch64
path=\\EFI\\ferrumvm\\images\\demo_la64.bin
desc=LoongArch64 guest on ${HOST_ARCH} host
CONFIGEOF

    # x86_64 demo: NOP NOP NOP HLT
    printf '\x90\x90\x90\xf4' > "$ESP_DIR/EFI/ferrumvm/images/demo_x86.bin"
    # AArch64 demo: NOP HLT
    printf '\x1f\x20\x03\xd5\x00\x00\x44\xd4' > "$ESP_DIR/EFI/ferrumvm/images/demo_arm.bin"
    # RISC-V64 demo: NOP ECALL
    printf '\x13\x00\x00\x00\x73\x00\x00\x00' > "$ESP_DIR/EFI/ferrumvm/images/demo_riscv.bin"
    # LoongArch64 demo: NOP(ANDI r0,r0,0) SYSCALL(code=0)
    printf '\x00\x00\x40\x03\x00\x00\x2b\x00' > "$ESP_DIR/EFI/ferrumvm/images/demo_la64.bin"

    info "配置已写入: $config_file"
}

# ============================================================
# 构建 QEMU 启动命令
# ============================================================

build_qemu_cmd() {
    local cmd=("$QEMU_SYSTEM")

    if [ "$HOST_ARCH" = "aarch64" ]; then
        cmd+=(
            -machine virt
            -cpu cortex-a72
        )
    elif [ "$HOST_ARCH" = "x86_64" ]; then
        cmd+=(
            -machine q35
            -cpu qemu64
            -enable-kvm
        )
        if ! grep -q vmx /proc/cpuinfo 2>/dev/null && ! grep -q svm /proc/cpuinfo 2>/dev/null; then
            cmd=("${cmd[@]/-enable-kvm/}")
            warn "KVM 不可用，使用纯软件模拟"
        fi
    fi

    # UEFI 固件
    cmd+=(-drive "if=pflash,format=raw,readonly=on,file=$FIRMWARE_CODE")
    if [ -f "$EFIVARS" ]; then
        cmd+=(-drive "if=pflash,format=raw,file=$EFIVARS")
    fi

    cmd+=(
        -smp "$VM_CPUS"
        -m "$VM_RAM"

        # ESP 分区
        -drive "id=efidisk,format=raw,file=fat:rw:$ESP_DIR,if=none"
        -device "virtio-blk-pci,drive=efidisk,bootindex=0"

        # 数据磁盘
        -drive "if=none,format=qcow2,file=$DISK_IMG,id=datadisk"
        -device "virtio-blk-pci,drive=datadisk"

        # 显示
        -device virtio-gpu-pci

        # USB 控制器 + 输入
        -device qemu-xhci,id=xhci
        -device usb-kbd
        -device usb-tablet

        # 网络
        -device virtio-net-pci,netdev=net0
        -netdev user,id=net0,hostfwd=tcp::2222-:22

        # 串口
        -serial stdio
    )

    if [ -n "$ISO_PATH" ]; then
        if [ ! -f "$ISO_PATH" ]; then
            error "ISO 文件不存在: $ISO_PATH"
        fi
        cmd+=(
            -drive "file=$ISO_PATH,id=iso_cdrom,if=none,media=cdrom,readonly=on"
            -device "usb-storage,drive=iso_cdrom,bootindex=99"
        )
    fi

    if [ -n "$VNC_PORT" ]; then
        cmd+=(-vnc ":$VNC_PORT")
    fi

    echo "${cmd[@]}"
}

# ============================================================
# 主流程
# ============================================================

main() {
    echo -e "${CYAN}"
    echo "  ╔══════════════════════════════════════════════════════╗"
    echo "  ║            FerrumVM — 多架构 QEMU 启动器              ║"
    echo "  ╠══════════════════════════════════════════════════════╣"
    printf "  ║  Host 架构:  %-40s║\n" "$HOST_ARCH ($QEMU_SYSTEM)"
    printf "  ║  Target:     %-40s║\n" "x86_64 / aarch64 / riscv64 / loongarch64"
    printf "  ║  CPU:        %-40s║\n" "$VM_CPUS cores"
    printf "  ║  RAM:        %-40s║\n" "$VM_RAM"
    echo "  ╚══════════════════════════════════════════════════════╝"
    echo -e "${NC}"

    check_deps
    find_firmware

    echo -e "${CYAN}[步骤 1/4] 构建 FerrumVM${NC}"
    build_ferrumvm
    echo

    echo -e "${CYAN}[步骤 2/4] 初始化 VM 环境${NC}"
    init_vm
    echo

    echo -e "${CYAN}[步骤 3/4] 安装 FerrumVM 到 ESP${NC}"
    install_ferrumvm_to_esp
    echo

    echo -e "${CYAN}[步骤 4/4] 启动 QEMU${NC}"
    info "VM 数据目录:   $VM_DIR"
    info "数据磁盘:      $DISK_IMG"
    info "ESP 分区:      $ESP_DIR"
    info "UEFI 固件:     $FIRMWARE_CODE"
    info "Host: $HOST_ARCH × $VM_CPUS  |  内存: $VM_RAM"

    if [ -n "$ISO_PATH" ]; then
        warn "ISO 镜像:      $ISO_PATH"
        warn "Target 架构:   $TARGET_ARCH"
        echo
        info "FerrumVM 将加载 ${TARGET_ARCH} ISO 并通过跨架构仿真引擎运行"
    else
        info "未指定 ISO，FerrumVM 将显示启动菜单（可选择 demo 系统）"
    fi

    echo
    info "SSH 端口转发: 主机 2222 → 虚拟机 22"
    if [ -n "$VNC_PORT" ]; then
        info "VNC 连接地址: localhost:$((5900 + VNC_PORT))"
    fi
    echo

    local qemu_cmd
    qemu_cmd=$(build_qemu_cmd)

    info "启动 $QEMU_SYSTEM..."
    echo -e "${CYAN}$qemu_cmd${NC}"
    echo

    eval "$qemu_cmd"
}

main "$@"
