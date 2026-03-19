#!/bin/bash
#
# FerrumVM 构建脚本
#
# 自动检测当前编译环境 (Build) 和目标宿主机 (Host) 架构。
# 三个维度:
#   Build  — 当前执行 cargo build 的机器架构
#   Host   — FerrumVM UEFI 运行的目标机器架构（可通过 --host 指定，默认与 Build 相同）
#   Target — 客户机仿真架构（运行时配置，所有架构的仿真器都会编译进去）
#
# 用法:
#   ./build.sh                        # 自动检测，构建 Host = Build 架构
#   ./build.sh --host aarch64         # 交叉编译：为 AArch64 Host 构建
#   ./build.sh --host x86_64          # 交叉编译：为 x86_64 Host 构建
#   ./build.sh --host all             # 为所有支持的 Host 架构构建
#   ./build.sh --release              # Release 模式
#   ./build.sh --host aarch64 --release
#
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

cd "$PROJECT_DIR"

CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

BUILD_MODE="debug"
CARGO_FLAGS=""
HOST_ARCH=""

# 解析参数
while [[ $# -gt 0 ]]; do
    case "$1" in
        --release)
            BUILD_MODE="release"
            CARGO_FLAGS="--release"
            shift
            ;;
        --host)
            HOST_ARCH="$2"
            shift 2
            ;;
        *)
            echo "Unknown option: $1"
            echo "Usage: $0 [--release] [--host <x86_64|aarch64|all>]"
            exit 1
            ;;
    esac
done

# 检测当前 Build 架构
detect_build_arch() {
    local machine
    machine=$(uname -m)
    case "$machine" in
        x86_64|amd64)       echo "x86_64" ;;
        aarch64|arm64)       echo "aarch64" ;;
        riscv64)             echo "riscv64" ;;
        loongarch64)         echo "loongarch64" ;;
        *)
            echo "unknown"
            ;;
    esac
}

BUILD_ARCH=$(detect_build_arch)

# 如果没有指定 --host，默认与 Build 架构相同
if [ -z "$HOST_ARCH" ]; then
    HOST_ARCH="$BUILD_ARCH"
fi

# 架构 -> UEFI target triple 映射
arch_to_uefi_target() {
    case "$1" in
        x86_64)       echo "x86_64-unknown-uefi" ;;
        aarch64)      echo "aarch64-unknown-uefi" ;;
        # RISC-V 和 LoongArch 的 UEFI target 尚未稳定，暂不支持直接 UEFI 构建
        riscv64)      echo "riscv64gc-unknown-uefi" ;;
        loongarch64)  echo "loongarch64-unknown-uefi" ;;
        *)
            echo ""
            ;;
    esac
}

# 构建指定 Host 架构
build_for_host() {
    local host_arch="$1"
    local uefi_target
    uefi_target=$(arch_to_uefi_target "$host_arch")

    if [ -z "$uefi_target" ]; then
        echo -e "${YELLOW}WARNING: Unsupported Host architecture: $host_arch, skipping.${NC}"
        return
    fi

    echo -e "${GREEN}[Step 1]${NC} Building ferrumvm_core (host target: $host_arch)..."
    cargo build -p ferrumvm_core $CARGO_FLAGS
    echo "         Done."
    echo

    echo -e "${GREEN}[Step 2]${NC} Building ferrumvm_boot (UEFI target: $uefi_target)..."
    cargo build --target "$uefi_target" -p ferrumvm_boot $CARGO_FLAGS
    echo "         Done."
    echo

    local EFI_PATH="target/$uefi_target/$BUILD_MODE/ferrumvm_boot.efi"

    echo "Build artifacts ($host_arch):"
    echo "  Core lib:  target/$BUILD_MODE/libferrumvm_core.rlib"
    echo "  UEFI app:  $EFI_PATH"
    echo

    if [ -f "$EFI_PATH" ]; then
        local EFI_SIZE
        EFI_SIZE=$(du -h "$EFI_PATH" | cut -f1)
        echo "  EFI size:  $EFI_SIZE"
        echo
    fi
}

# 显示构建信息
echo -e "${CYAN}"
echo "  ╔═══════════════════════════════════════════╗"
echo "  ║          FerrumVM Build System            ║"
echo "  ╠═══════════════════════════════════════════╣"
echo "  ║  Build arch:  $(printf '%-28s' "$BUILD_ARCH")║"
echo "  ║  Host target: $(printf '%-28s' "$HOST_ARCH")║"
echo "  ║  Mode:        $(printf '%-28s' "$BUILD_MODE")║"
echo "  ╚═══════════════════════════════════════════╝"
echo -e "${NC}"

if [ "$HOST_ARCH" = "all" ]; then
    for arch in x86_64 aarch64; do
        echo -e "${CYAN}=== Building for Host: $arch ===${NC}"
        echo
        build_for_host "$arch"
    done
else
    build_for_host "$HOST_ARCH"
fi

echo "下一步:"
echo "  启动 FerrumVM:            ./tools/run_qemu.sh"
echo "  指定 Host 架构启动:       ./tools/run_qemu.sh --arch aarch64"
echo "  加载 ISO:                 ./tools/run_qemu.sh --iso /path/to/os.iso"
