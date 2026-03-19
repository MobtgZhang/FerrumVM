use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use ferrumvm_core::arch::Architecture;

#[derive(Debug, Clone)]
pub struct OsEntry {
    pub name: String,
    pub arch: Architecture,
    pub path: String,
    pub description: String,
}

#[derive(Debug)]
pub struct BootConfig {
    pub entries: Vec<OsEntry>,
    pub timeout: u32,
    pub default_entry: usize,
}

impl Default for BootConfig {
    fn default() -> Self {
        let host = ferrumvm_core::arch::host_arch_name();
        Self {
            entries: vec![
                OsEntry {
                    name: String::from("Demo x86_64"),
                    arch: Architecture::X86_64,
                    path: String::from("\\EFI\\ferrumvm\\images\\demo_x86.bin"),
                    description: format!("x86_64 guest on {} host", host),
                },
                OsEntry {
                    name: String::from("Demo AArch64"),
                    arch: Architecture::AArch64,
                    path: String::from("\\EFI\\ferrumvm\\images\\demo_arm.bin"),
                    description: format!("AArch64 guest on {} host", host),
                },
                OsEntry {
                    name: String::from("Demo RISC-V64"),
                    arch: Architecture::RiscV64,
                    path: String::from("\\EFI\\ferrumvm\\images\\demo_riscv.bin"),
                    description: format!("RISC-V64 guest on {} host", host),
                },
                OsEntry {
                    name: String::from("Demo LoongArch64"),
                    arch: Architecture::LoongArch64,
                    path: String::from("\\EFI\\ferrumvm\\images\\demo_la64.bin"),
                    description: format!("LoongArch64 guest on {} host", host),
                },
            ],
            timeout: 30,
            default_entry: 0,
        }
    }
}

pub fn load_config() -> Option<BootConfig> {
    let sfs = uefi::boot::get_image_file_system(uefi::boot::image_handle()).ok()?;
    let mut fs = uefi::fs::FileSystem::new(sfs);
    let data = fs
        .read(uefi::cstr16!("\\EFI\\ferrumvm\\config.txt"))
        .ok()?;
    let text = core::str::from_utf8(&data).ok()?;
    Some(parse_config(text))
}

fn parse_config(text: &str) -> BootConfig {
    let mut config = BootConfig {
        entries: Vec::new(),
        timeout: 30,
        default_entry: 0,
    };

    let mut cur_name: Option<String> = None;
    let mut cur_arch: Option<Architecture> = None;
    let mut cur_path: Option<String> = None;
    let mut cur_desc: Option<String> = None;
    let mut in_os = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line == "[os]" {
            if in_os {
                push_entry(
                    &mut config.entries,
                    &mut cur_name,
                    &mut cur_arch,
                    &mut cur_path,
                    &mut cur_desc,
                );
            }
            in_os = true;
            continue;
        }

        if line == "[default]" {
            if in_os {
                push_entry(
                    &mut config.entries,
                    &mut cur_name,
                    &mut cur_arch,
                    &mut cur_path,
                    &mut cur_desc,
                );
            }
            in_os = false;
            continue;
        }

        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();

            if in_os {
                match key {
                    "name" => cur_name = Some(String::from(value)),
                    "arch" => cur_arch = Architecture::from_str(value),
                    "path" => cur_path = Some(String::from(value)),
                    "desc" => cur_desc = Some(String::from(value)),
                    _ => {}
                }
            } else {
                match key {
                    "timeout" => {
                        if let Ok(t) = value.parse() {
                            config.timeout = t;
                        }
                    }
                    "default" => {
                        if let Ok(d) = value.parse() {
                            config.default_entry = d;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if in_os {
        push_entry(
            &mut config.entries,
            &mut cur_name,
            &mut cur_arch,
            &mut cur_path,
            &mut cur_desc,
        );
    }

    config
}

fn push_entry(
    entries: &mut Vec<OsEntry>,
    name: &mut Option<String>,
    arch: &mut Option<Architecture>,
    path: &mut Option<String>,
    desc: &mut Option<String>,
) {
    if let (Some(n), Some(a), Some(p)) = (name.take(), arch.take(), path.take()) {
        entries.push(OsEntry {
            name: n,
            arch: a,
            path: p,
            description: desc.take().unwrap_or_default(),
        });
    } else {
        *name = None;
        *arch = None;
        *path = None;
        *desc = None;
    }
}
