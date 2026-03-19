use core::fmt;

/// 支持的 CPU 架构。
/// 同一个枚举同时用于 Host（宿主机）和 Target（客户机/仿真目标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    AArch64,
    RiscV64,
    LoongArch64,
}

impl fmt::Display for Architecture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Architecture::X86_64 => write!(f, "x86_64"),
            Architecture::AArch64 => write!(f, "aarch64"),
            Architecture::RiscV64 => write!(f, "riscv64"),
            Architecture::LoongArch64 => write!(f, "loongarch64"),
        }
    }
}

impl Architecture {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "x86_64" | "x86-64" | "amd64" => Some(Architecture::X86_64),
            "aarch64" | "arm64" => Some(Architecture::AArch64),
            "riscv64" | "riscv" => Some(Architecture::RiscV64),
            "loongarch64" | "loongarch" | "la64" => Some(Architecture::LoongArch64),
            _ => None,
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            Architecture::X86_64 => "x86_64",
            Architecture::AArch64 => "aarch64",
            Architecture::RiscV64 => "riscv64",
            Architecture::LoongArch64 => "loongarch64",
        }
    }

    /// 返回该架构所有可以仿真的目标架构
    /// （即排除自身——自身通常用硬件虚拟化而非仿真）。
    pub fn cross_targets(&self) -> &'static [Architecture] {
        match self {
            Architecture::X86_64 => &[
                Architecture::AArch64,
                Architecture::RiscV64,
                Architecture::LoongArch64,
            ],
            Architecture::AArch64 => &[
                Architecture::X86_64,
                Architecture::RiscV64,
                Architecture::LoongArch64,
            ],
            Architecture::RiscV64 => &[
                Architecture::X86_64,
                Architecture::AArch64,
                Architecture::LoongArch64,
            ],
            Architecture::LoongArch64 => &[
                Architecture::X86_64,
                Architecture::AArch64,
                Architecture::RiscV64,
            ],
        }
    }
}

/// 所有已支持架构的列表。
pub const ALL_ARCHITECTURES: &[Architecture] = &[
    Architecture::X86_64,
    Architecture::AArch64,
    Architecture::RiscV64,
    Architecture::LoongArch64,
];

/// 编译期根据 `target_arch` 检测当前的 Host 架构。
/// 如果在不支持的架构上编译，返回 None。
pub const fn host_arch() -> Option<Architecture> {
    #[cfg(target_arch = "x86_64")]
    {
        return Some(Architecture::X86_64);
    }
    #[cfg(target_arch = "aarch64")]
    {
        return Some(Architecture::AArch64);
    }
    #[cfg(target_arch = "riscv64")]
    {
        return Some(Architecture::RiscV64);
    }
    #[cfg(target_arch = "loongarch64")]
    {
        return Some(Architecture::LoongArch64);
    }
    #[allow(unreachable_code)]
    None
}

/// 返回 Host 架构的可读字符串，用于 UI 展示。
pub fn host_arch_name() -> &'static str {
    match host_arch() {
        Some(arch) => match arch {
            Architecture::X86_64 => "x86_64",
            Architecture::AArch64 => "AArch64",
            Architecture::RiscV64 => "RISC-V64",
            Architecture::LoongArch64 => "LoongArch64",
        },
        None => "Unknown",
    }
}
