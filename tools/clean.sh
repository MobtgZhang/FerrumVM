#!/bin/bash
#
# FerrumVM 清理脚本
#
# 清理构建产物与（可选）运行时数据：
#   1. target/     — Cargo 构建输出（含 ferrumvm_core、ferrumvm_boot.efi 等）
#   2. VM 数据目录 — run_qemu.sh 生成的磁盘、ESP、efivars 等（需加 --vm-data）
#
# 用法:
#   ./clean.sh              # 仅清理 target/（cargo clean）
#   ./clean.sh --vm-data    # 同时清理 target/ 和默认 VM 数据目录 ~/ferrumvm-data
#   ./clean.sh --vm-data --vm-dir /path/to/dir   # 指定要清理的 VM 目录
#
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
VM_DIR="${VM_DIR:-$HOME/ferrumvm-data}"

CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

CLEAN_VM_DATA=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --vm-data)   CLEAN_VM_DATA=1; shift ;;
        --vm-dir)    VM_DIR="$2"; shift 2 ;;
        -h|--help)
            echo "用法: $0 [选项]"
            echo "  --vm-data    同时清理 VM 数据目录 (默认 ~/ferrumvm-data)"
            echo "  --vm-dir DIR 指定要清理的 VM 目录（需与 --vm-data 一起用）"
            echo "  -h, --help   显示此帮助"
            exit 0
            ;;
        *)           echo "未知选项: $1 (用 -h 查看帮助)"; exit 1 ;;
    esac
done

cd "$PROJECT_DIR"

echo -e "${CYAN}FerrumVM Clean${NC}"
echo "  PROJECT_DIR=$PROJECT_DIR"
echo

echo -e "${GREEN}[1]${NC} 清理 Cargo 构建产物 (target/)..."
cargo clean
echo "      Done."
echo

if [[ "$CLEAN_VM_DATA" -eq 1 ]]; then
    if [[ -d "$VM_DIR" ]]; then
        echo -e "${GREEN}[2]${NC} 清理 VM 数据目录: $VM_DIR"
        rm -rf "$VM_DIR"
        echo "      Done."
    else
        echo -e "${YELLOW}[2]${NC} VM 数据目录不存在，跳过: $VM_DIR"
    fi
    echo
fi

echo "清理完成。"
