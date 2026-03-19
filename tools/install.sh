#!/bin/bash
#
# FerrumVM 安装脚本
#
# 将 FerrumVM 构建并安装到宿主机环境中，包括：
#   1. 检查并安装系统依赖（Rust 工具链、QEMU、UEFI 固件等）
#   2. 以 Release 模式构建 FerrumVM
#   3. 将 EFI 文件、工具脚本安装到系统目录
#   4. 创建 ferrumvm 命令行入口
#
# 用法:
#   ./install.sh                           # 默认安装到 /usr/local
#   ./install.sh --prefix /opt/ferrumvm    # 自定义安装前缀
#   ./install.sh --host aarch64            # 指定目标 Host 架构
#   ./install.sh --host all                # 安装所有支持的架构
#   ./install.sh --deps-only               # 仅安装系统依赖，不构建
#   ./install.sh --skip-deps               # 跳过依赖检查
#   ./install.sh --uninstall               # 卸载 FerrumVM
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
BOLD='\033[1m'
NC='\033[0m'

info()  { echo -e "${GREEN}[INFO]${NC}  $*"; }
warn()  { echo -e "${YELLOW}[WARN]${NC}  $*"; }
error() { echo -e "${RED}[ERROR]${NC} $*"; exit 1; }
step()  { echo -e "${CYAN}${BOLD}$*${NC}"; }

# ============================================================
# 默认配置
# ============================================================
PREFIX="/usr/local"
HOST_ARCH=""
DEPS_ONLY=0
SKIP_DEPS=0
UNINSTALL=0

SUPPORTED_ARCHS=("x86_64" "aarch64")

INSTALL_DIR=""          # ${PREFIX}/share/ferrumvm
BIN_DIR=""              # ${PREFIX}/bin
DATA_DIR=""             # ~/ferrumvm-data

# ============================================================
# 参数解析
# ============================================================
usage() {
    echo "用法: $0 [选项]"
    echo
    echo "选项:"
    echo "  --prefix DIR    安装前缀 (默认: /usr/local)"
    echo "  --host ARCH     目标 Host 架构 (x86_64, aarch64, all; 默认: 自动检测)"
    echo "  --deps-only     仅安装系统依赖，不构建和安装 FerrumVM"
    echo "  --skip-deps     跳过系统依赖检查与安装"
    echo "  --uninstall     卸载 FerrumVM"
    echo "  -h, --help      显示帮助"
    exit 0
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)       PREFIX="$2"; shift 2 ;;
        --host)         HOST_ARCH="$2"; shift 2 ;;
        --deps-only)    DEPS_ONLY=1; shift ;;
        --skip-deps)    SKIP_DEPS=1; shift ;;
        --uninstall)    UNINSTALL=1; shift ;;
        -h|--help)      usage ;;
        *)              error "未知选项: $1\n使用 --help 查看帮助" ;;
    esac
done

INSTALL_DIR="$PREFIX/share/ferrumvm"
BIN_DIR="$PREFIX/bin"
DATA_DIR="$HOME/ferrumvm-data"

# ============================================================
# 工具函数
# ============================================================

detect_host_arch() {
    local machine
    machine=$(uname -m)
    case "$machine" in
        x86_64|amd64)   echo "x86_64" ;;
        aarch64|arm64)   echo "aarch64" ;;
        *)               echo "x86_64" ;;
    esac
}

detect_distro() {
    if [ -f /etc/os-release ]; then
        . /etc/os-release
        echo "$ID"
    elif command -v lsb_release &>/dev/null; then
        lsb_release -is | tr '[:upper:]' '[:lower:]'
    else
        echo "unknown"
    fi
}

need_sudo() {
    if [ "$(id -u)" -ne 0 ]; then
        if command -v sudo &>/dev/null; then
            echo "sudo"
        else
            error "需要 root 权限，请使用 sudo 运行或以 root 登录"
        fi
    else
        echo ""
    fi
}

arch_to_uefi_target() {
    case "$1" in
        x86_64)   echo "x86_64-unknown-uefi" ;;
        aarch64)  echo "aarch64-unknown-uefi" ;;
        *)        echo "" ;;
    esac
}

arch_to_efi_boot_name() {
    case "$1" in
        x86_64)   echo "BOOTX64.EFI" ;;
        aarch64)  echo "BOOTAA64.EFI" ;;
        *)        echo "" ;;
    esac
}

# ============================================================
# 卸载
# ============================================================
do_uninstall() {
    step "=== FerrumVM 卸载 ==="
    echo
    echo "将移除以下内容:"
    echo "  $INSTALL_DIR"
    echo "  $BIN_DIR/ferrumvm"
    echo
    echo -e "${YELLOW}注意: VM 数据目录 ($DATA_DIR) 不会被删除。${NC}"
    echo -e "${YELLOW}如需清理，请手动运行: rm -rf $DATA_DIR${NC}"
    echo

    read -rp "确认卸载? [y/N] " confirm
    case "$confirm" in
        [yY]|[yY][eE][sS]) ;;
        *) echo "取消卸载。"; exit 0 ;;
    esac

    local SUDO
    SUDO=$(need_sudo)

    if [ -d "$INSTALL_DIR" ]; then
        info "移除 $INSTALL_DIR"
        $SUDO rm -rf "$INSTALL_DIR"
    fi

    if [ -f "$BIN_DIR/ferrumvm" ]; then
        info "移除 $BIN_DIR/ferrumvm"
        $SUDO rm -f "$BIN_DIR/ferrumvm"
    fi

    info "FerrumVM 已卸载。"
    exit 0
}

# ============================================================
# 安装系统依赖
# ============================================================
install_deps() {
    step "[步骤 1/4] 检查系统依赖"
    echo

    local distro
    distro=$(detect_distro)
    local SUDO
    SUDO=$(need_sudo)

    local missing_pkgs=()
    local need_rust=0

    # Rust 工具链
    if ! command -v rustup &>/dev/null; then
        need_rust=1
        warn "未找到 Rust 工具链 (rustup)"
    elif ! command -v cargo &>/dev/null; then
        need_rust=1
        warn "未找到 cargo"
    else
        info "Rust 工具链: $(rustc --version 2>/dev/null || echo '未知')"
    fi

    # QEMU
    if ! command -v qemu-system-x86_64 &>/dev/null && ! command -v qemu-system-aarch64 &>/dev/null; then
        warn "未找到 QEMU"
        case "$distro" in
            ubuntu|debian|linuxmint|pop)
                missing_pkgs+=("qemu-system-x86" "qemu-system-arm" "qemu-utils")
                ;;
            fedora|rhel|centos|rocky|alma)
                missing_pkgs+=("qemu-system-x86-core" "qemu-system-aarch64-core" "qemu-img")
                ;;
            arch|manjaro|endeavouros)
                missing_pkgs+=("qemu-full")
                ;;
            opensuse*|sles)
                missing_pkgs+=("qemu-x86" "qemu-arm" "qemu-tools")
                ;;
            *)
                warn "未知发行版 ($distro)，请手动安装 QEMU"
                ;;
        esac
    else
        info "QEMU: 已安装"
    fi

    # UEFI 固件
    local has_ovmf=0
    for f in /usr/share/OVMF/OVMF_CODE.fd /usr/share/OVMF/OVMF_CODE_4M.fd \
             /usr/share/edk2/ovmf/OVMF_CODE.fd /usr/share/qemu/OVMF.fd; do
        [ -f "$f" ] && has_ovmf=1 && break
    done

    local has_aavmf=0
    for f in /usr/share/AAVMF/AAVMF_CODE.fd /usr/share/qemu-efi-aarch64/QEMU_EFI.fd \
             /usr/share/edk2/aarch64/QEMU_EFI.fd; do
        [ -f "$f" ] && has_aavmf=1 && break
    done

    if [ "$has_ovmf" -eq 0 ]; then
        warn "未找到 x86_64 UEFI 固件 (OVMF)"
        case "$distro" in
            ubuntu|debian|linuxmint|pop)  missing_pkgs+=("ovmf") ;;
            fedora|rhel|centos|rocky|alma) missing_pkgs+=("edk2-ovmf") ;;
            arch|manjaro|endeavouros)      missing_pkgs+=("edk2-ovmf") ;;
            opensuse*|sles)                missing_pkgs+=("qemu-ovmf-x86_64") ;;
        esac
    else
        info "OVMF (x86_64): 已安装"
    fi

    if [ "$has_aavmf" -eq 0 ]; then
        warn "未找到 AArch64 UEFI 固件 (AAVMF)"
        case "$distro" in
            ubuntu|debian|linuxmint|pop)  missing_pkgs+=("qemu-efi-aarch64") ;;
            fedora|rhel|centos|rocky|alma) missing_pkgs+=("edk2-aarch64") ;;
            arch|manjaro|endeavouros)      missing_pkgs+=("edk2-armvirt") ;;
            opensuse*|sles)                missing_pkgs+=("qemu-uefi-aarch64") ;;
        esac
    else
        info "AAVMF (AArch64): 已安装"
    fi

    echo

    # 安装 Rust
    if [ "$need_rust" -eq 1 ]; then
        info "正在安装 Rust 工具链..."
        if command -v curl &>/dev/null; then
            curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
        elif command -v wget &>/dev/null; then
            wget -qO- https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
        else
            error "需要 curl 或 wget 来安装 Rust\n  安装: $SUDO apt install curl (或 yum/pacman ...)"
        fi
        # shellcheck source=/dev/null
        source "$HOME/.cargo/env" 2>/dev/null || true
        info "Rust 已安装: $(rustc --version)"
    fi

    # 添加 UEFI targets
    if command -v rustup &>/dev/null; then
        info "确保 UEFI 编译目标已添加..."
        rustup target add x86_64-unknown-uefi 2>/dev/null || true
        rustup target add aarch64-unknown-uefi 2>/dev/null || true
    fi

    # 去重
    local unique_pkgs=()
    local seen=()
    for pkg in "${missing_pkgs[@]}"; do
        local found=0
        for s in "${seen[@]}"; do
            [ "$s" = "$pkg" ] && found=1 && break
        done
        if [ "$found" -eq 0 ]; then
            unique_pkgs+=("$pkg")
            seen+=("$pkg")
        fi
    done

    # 安装系统包
    if [ "${#unique_pkgs[@]}" -gt 0 ]; then
        info "需要安装以下系统包: ${unique_pkgs[*]}"
        echo

        read -rp "是否自动安装这些包? [Y/n] " confirm
        case "$confirm" in
            [nN]|[nN][oO])
                warn "跳过包安装。请手动安装上述依赖。"
                ;;
            *)
                case "$distro" in
                    ubuntu|debian|linuxmint|pop)
                        $SUDO apt-get update
                        $SUDO apt-get install -y "${unique_pkgs[@]}"
                        ;;
                    fedora)
                        $SUDO dnf install -y "${unique_pkgs[@]}"
                        ;;
                    rhel|centos|rocky|alma)
                        $SUDO yum install -y "${unique_pkgs[@]}"
                        ;;
                    arch|manjaro|endeavouros)
                        $SUDO pacman -S --noconfirm "${unique_pkgs[@]}"
                        ;;
                    opensuse*|sles)
                        $SUDO zypper install -y "${unique_pkgs[@]}"
                        ;;
                    *)
                        warn "未知包管理器，请手动安装: ${unique_pkgs[*]}"
                        ;;
                esac
                info "系统依赖安装完成"
                ;;
        esac
    else
        info "所有系统依赖已就绪"
    fi

    echo
}

# ============================================================
# 构建
# ============================================================
build_ferrumvm() {
    step "[步骤 2/4] 构建 FerrumVM (Release 模式)"
    echo

    cd "$PROJECT_DIR"

    local archs_to_build=()

    if [ "$HOST_ARCH" = "all" ]; then
        archs_to_build=("${SUPPORTED_ARCHS[@]}")
    else
        archs_to_build=("$HOST_ARCH")
    fi

    for arch in "${archs_to_build[@]}"; do
        local uefi_target
        uefi_target=$(arch_to_uefi_target "$arch")

        if [ -z "$uefi_target" ]; then
            warn "不支持的架构: $arch，跳过"
            continue
        fi

        info "构建 ferrumvm_core..."
        cargo build -p ferrumvm_core --release

        info "构建 ferrumvm_boot (target: $uefi_target)..."
        cargo build --target "$uefi_target" -p ferrumvm_boot --release

        local efi_path="target/$uefi_target/release/ferrumvm_boot.efi"
        if [ -f "$efi_path" ]; then
            local efi_size
            efi_size=$(du -h "$efi_path" | cut -f1)
            info "构建成功: $efi_path ($efi_size)"
        else
            error "构建失败: 未生成 $efi_path"
        fi
    done

    echo
}

# ============================================================
# 安装文件
# ============================================================
install_files() {
    step "[步骤 3/4] 安装 FerrumVM 到 $PREFIX"
    echo

    local SUDO
    SUDO=$(need_sudo)

    # 创建安装目录
    $SUDO mkdir -p "$INSTALL_DIR/efi"
    $SUDO mkdir -p "$INSTALL_DIR/tools"
    $SUDO mkdir -p "$BIN_DIR"

    cd "$PROJECT_DIR"

    local archs_to_install=()
    if [ "$HOST_ARCH" = "all" ]; then
        archs_to_install=("${SUPPORTED_ARCHS[@]}")
    else
        archs_to_install=("$HOST_ARCH")
    fi

    # 安装 EFI 文件
    for arch in "${archs_to_install[@]}"; do
        local uefi_target
        uefi_target=$(arch_to_uefi_target "$arch")
        local efi_boot_name
        efi_boot_name=$(arch_to_efi_boot_name "$arch")

        local efi_src="target/$uefi_target/release/ferrumvm_boot.efi"

        if [ -f "$efi_src" ]; then
            $SUDO mkdir -p "$INSTALL_DIR/efi/$arch"
            $SUDO cp "$efi_src" "$INSTALL_DIR/efi/$arch/$efi_boot_name"
            info "已安装 EFI ($arch): $INSTALL_DIR/efi/$arch/$efi_boot_name"
        else
            warn "EFI 文件不存在，跳过: $efi_src"
        fi
    done

    # 安装工具脚本
    for script in build.sh clean.sh run_qemu.sh install.sh; do
        if [ -f "tools/$script" ]; then
            $SUDO cp "tools/$script" "$INSTALL_DIR/tools/$script"
            $SUDO chmod +x "$INSTALL_DIR/tools/$script"
        fi
    done
    info "已安装工具脚本到 $INSTALL_DIR/tools/"

    # 安装版本信息
    local version
    version=$(grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)".*/\1/')
    local build_date
    build_date=$(date '+%Y-%m-%d %H:%M:%S')
    local build_host
    build_host=$(uname -m)

    $SUDO tee "$INSTALL_DIR/VERSION" > /dev/null << EOF
FerrumVM $version
Build date: $build_date
Build host: $build_host
Installed archs: ${archs_to_install[*]}
Install prefix: $PREFIX
EOF
    info "已写入版本信息: $INSTALL_DIR/VERSION"

    # 创建 ferrumvm 入口命令
    $SUDO tee "$BIN_DIR/ferrumvm" > /dev/null << 'WRAPPER_EOF'
#!/bin/bash
#
# FerrumVM 命令行入口
#
set -e

FERRUMVM_HOME="__INSTALL_DIR__"
DATA_DIR="${FERRUMVM_HOME_DATA:-$HOME/ferrumvm-data}"

RED='\033[0;31m'
GREEN='\033[0;32m'
CYAN='\033[0;36m'
BOLD='\033[1m'
NC='\033[0m'

version_info() {
    if [ -f "$FERRUMVM_HOME/VERSION" ]; then
        cat "$FERRUMVM_HOME/VERSION"
    else
        echo "FerrumVM (版本信息不可用)"
    fi
}

usage() {
    echo -e "${CYAN}${BOLD}FerrumVM — 跨架构虚拟机管理器${NC}"
    echo
    version_info
    echo
    echo "用法: ferrumvm <命令> [选项]"
    echo
    echo "命令:"
    echo "  run [选项]          启动虚拟机 (通过 QEMU)"
    echo "  build [选项]        从源码构建 FerrumVM"
    echo "  clean [选项]        清理构建产物和 VM 数据"
    echo "  info                显示安装信息和环境状态"
    echo "  version             显示版本信息"
    echo "  help                显示此帮助"
    echo
    echo "示例:"
    echo "  ferrumvm run                            # 自动检测架构启动"
    echo "  ferrumvm run --host aarch64 --iso a.iso # 以 AArch64 Host 加载 ISO"
    echo "  ferrumvm run --ram 4G --cpus 4          # 自定义资源"
    echo "  ferrumvm info                           # 查看环境"
    echo
}

detect_arch() {
    local machine
    machine=$(uname -m)
    case "$machine" in
        x86_64|amd64)   echo "x86_64" ;;
        aarch64|arm64)   echo "aarch64" ;;
        *)               echo "x86_64" ;;
    esac
}

cmd_info() {
    echo -e "${CYAN}${BOLD}FerrumVM 环境信息${NC}"
    echo
    version_info
    echo
    echo "安装路径:   $FERRUMVM_HOME"
    echo "数据目录:   $DATA_DIR"
    echo "宿主架构:   $(uname -m)"
    echo

    echo "已安装的 EFI 文件:"
    if [ -d "$FERRUMVM_HOME/efi" ]; then
        for arch_dir in "$FERRUMVM_HOME/efi"/*/; do
            if [ -d "$arch_dir" ]; then
                local arch
                arch=$(basename "$arch_dir")
                local efi_files
                efi_files=$(ls "$arch_dir" 2>/dev/null)
                echo "  $arch: $efi_files"
            fi
        done
    else
        echo "  (无)"
    fi
    echo

    echo "QEMU 状态:"
    for qemu_bin in qemu-system-x86_64 qemu-system-aarch64; do
        if command -v "$qemu_bin" &>/dev/null; then
            echo -e "  ${GREEN}✓${NC} $qemu_bin: $($qemu_bin --version | head -1)"
        else
            echo -e "  ${RED}✗${NC} $qemu_bin: 未安装"
        fi
    done
    echo

    echo "UEFI 固件:"
    local ovmf_found=0
    for f in /usr/share/OVMF/OVMF_CODE.fd /usr/share/OVMF/OVMF_CODE_4M.fd \
             /usr/share/edk2/ovmf/OVMF_CODE.fd; do
        if [ -f "$f" ]; then
            echo -e "  ${GREEN}✓${NC} OVMF (x86_64): $f"
            ovmf_found=1
            break
        fi
    done
    [ "$ovmf_found" -eq 0 ] && echo -e "  ${RED}✗${NC} OVMF (x86_64): 未找到"

    local aavmf_found=0
    for f in /usr/share/AAVMF/AAVMF_CODE.fd /usr/share/qemu-efi-aarch64/QEMU_EFI.fd \
             /usr/share/edk2/aarch64/QEMU_EFI.fd; do
        if [ -f "$f" ]; then
            echo -e "  ${GREEN}✓${NC} AAVMF (AArch64): $f"
            aavmf_found=1
            break
        fi
    done
    [ "$aavmf_found" -eq 0 ] && echo -e "  ${RED}✗${NC} AAVMF (AArch64): 未找到"

    echo
    echo "VM 数据:"
    if [ -d "$DATA_DIR" ]; then
        du -sh "$DATA_DIR" 2>/dev/null | awk '{print "  总大小: "$1}'
        for arch_dir in "$DATA_DIR"/*/; do
            if [ -d "$arch_dir" ]; then
                local arch
                arch=$(basename "$arch_dir")
                local size
                size=$(du -sh "$arch_dir" 2>/dev/null | awk '{print $1}')
                echo "  $arch: $size"
            fi
        done
    else
        echo "  (尚未创建)"
    fi
}

cmd_run() {
    local host_arch
    host_arch=$(detect_arch)
    local efi_file=""
    local pass_args=("$@")

    for arg in "$@"; do
        if [ "$arg" = "--host" ]; then
            shift
            host_arch="$1"
            shift
            break
        fi
    done

    case "$host_arch" in
        x86_64)   efi_file="$FERRUMVM_HOME/efi/x86_64/BOOTX64.EFI" ;;
        aarch64)  efi_file="$FERRUMVM_HOME/efi/aarch64/BOOTAA64.EFI" ;;
    esac

    if [ -n "$efi_file" ] && [ ! -f "$efi_file" ]; then
        echo -e "${RED}[ERROR]${NC} EFI 文件不存在: $efi_file"
        echo "  请确保已为 $host_arch 架构构建并安装 FerrumVM"
        exit 1
    fi

    if [ -f "$FERRUMVM_HOME/tools/run_qemu.sh" ]; then
        exec bash "$FERRUMVM_HOME/tools/run_qemu.sh" "${pass_args[@]}"
    else
        echo -e "${RED}[ERROR]${NC} run_qemu.sh 不存在: $FERRUMVM_HOME/tools/run_qemu.sh"
        exit 1
    fi
}

case "${1:-help}" in
    run)
        shift
        cmd_run "$@"
        ;;
    build)
        shift
        if [ -f "$FERRUMVM_HOME/tools/build.sh" ]; then
            exec bash "$FERRUMVM_HOME/tools/build.sh" "$@"
        else
            echo -e "${RED}[ERROR]${NC} build.sh 未安装"
            exit 1
        fi
        ;;
    clean)
        shift
        if [ -f "$FERRUMVM_HOME/tools/clean.sh" ]; then
            exec bash "$FERRUMVM_HOME/tools/clean.sh" "$@"
        else
            echo -e "${RED}[ERROR]${NC} clean.sh 未安装"
            exit 1
        fi
        ;;
    info)
        cmd_info
        ;;
    version|-v|--version)
        version_info
        ;;
    help|-h|--help)
        usage
        ;;
    *)
        echo -e "${RED}未知命令: $1${NC}"
        echo "使用 'ferrumvm help' 查看可用命令"
        exit 1
        ;;
esac
WRAPPER_EOF

    # 替换安装路径占位符
    $SUDO sed -i "s|__INSTALL_DIR__|$INSTALL_DIR|g" "$BIN_DIR/ferrumvm"
    $SUDO chmod +x "$BIN_DIR/ferrumvm"
    info "已创建命令行入口: $BIN_DIR/ferrumvm"

    echo
}

# ============================================================
# 安装后验证
# ============================================================
post_install() {
    step "[步骤 4/4] 安装验证"
    echo

    local all_ok=1

    if [ -f "$BIN_DIR/ferrumvm" ]; then
        info "ferrumvm 命令: $BIN_DIR/ferrumvm"
    else
        warn "ferrumvm 命令未安装"
        all_ok=0
    fi

    if [ -d "$INSTALL_DIR/efi" ]; then
        for arch_dir in "$INSTALL_DIR/efi"/*/; do
            if [ -d "$arch_dir" ]; then
                local arch
                arch=$(basename "$arch_dir")
                local count
                count=$(find "$arch_dir" -name "*.EFI" 2>/dev/null | wc -l)
                info "EFI 文件 ($arch): ${count} 个"
            fi
        done
    fi

    if [ -d "$INSTALL_DIR/tools" ]; then
        local tool_count
        tool_count=$(find "$INSTALL_DIR/tools" -name "*.sh" 2>/dev/null | wc -l)
        info "工具脚本: ${tool_count} 个"
    fi

    # 检查 PATH
    if echo "$PATH" | tr ':' '\n' | grep -q "^${BIN_DIR}$"; then
        info "ferrumvm 已在 PATH 中"
    else
        echo
        warn "$BIN_DIR 不在 PATH 中"
        echo "  请将以下内容添加到 shell 配置文件 (~/.bashrc 或 ~/.zshrc):"
        echo
        echo "    export PATH=\"$BIN_DIR:\$PATH\""
        echo
    fi

    echo
    if [ "$all_ok" -eq 1 ]; then
        echo -e "${GREEN}${BOLD}FerrumVM 安装完成！${NC}"
    else
        echo -e "${YELLOW}${BOLD}FerrumVM 安装完成（存在警告）${NC}"
    fi
    echo
    echo "快速开始:"
    echo "  ferrumvm info                           # 查看环境信息"
    echo "  ferrumvm run                            # 启动虚拟机"
    echo "  ferrumvm run --host aarch64 --iso a.iso # AArch64 + ISO"
    echo "  ferrumvm --help                         # 查看所有命令"
    echo
}

# ============================================================
# 主流程
# ============================================================
main() {
    echo -e "${CYAN}${BOLD}"
    echo "  ╔══════════════════════════════════════════════════╗"
    echo "  ║         FerrumVM Installer                      ║"
    echo "  ╠══════════════════════════════════════════════════╣"
    printf "  ║  安装前缀:  %-37s║\n" "$PREFIX"
    printf "  ║  宿主架构:  %-37s║\n" "$(uname -m)"
    printf "  ║  目标架构:  %-37s║\n" "${HOST_ARCH:-auto}"
    printf "  ║  发行版:    %-37s║\n" "$(detect_distro)"
    echo "  ╚══════════════════════════════════════════════════╝"
    echo -e "${NC}"

    # 处理卸载
    if [ "$UNINSTALL" -eq 1 ]; then
        do_uninstall
    fi

    # 自动检测架构
    if [ -z "$HOST_ARCH" ]; then
        HOST_ARCH=$(detect_host_arch)
        info "自动检测 Host 架构: $HOST_ARCH"
        echo
    fi

    # 步骤1: 依赖
    if [ "$SKIP_DEPS" -eq 0 ]; then
        install_deps
    else
        info "跳过依赖检查 (--skip-deps)"
        echo
    fi

    if [ "$DEPS_ONLY" -eq 1 ]; then
        info "仅依赖安装模式，跳过构建和安装。"
        exit 0
    fi

    # 步骤2: 构建
    build_ferrumvm

    # 步骤3: 安装文件
    install_files

    # 步骤4: 验证
    post_install
}

main "$@"
