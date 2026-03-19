use alloc::format;
use core::fmt::Write;
use core::time::Duration;
use uefi::prelude::*;
use uefi::proto::console::text::{Color, Key, ScanCode};

use ferrumvm_core::arch::host_arch_name;

use crate::config::{BootConfig, OsEntry};
use crate::loader;

pub struct BootMenu {
    config: BootConfig,
    selected: usize,
}

impl BootMenu {
    pub fn new(config: BootConfig) -> Self {
        let default = config.default_entry;
        Self {
            config,
            selected: default,
        }
    }

    pub fn run(&mut self) {
        self.draw();

        loop {
            if let Some(action) = self.wait_and_handle_key() {
                match action {
                    Action::Redraw => self.draw(),
                    Action::Boot => {
                        self.boot_selected();
                        self.draw();
                    }
                    Action::Quit => {
                        self.shutdown();
                        return;
                    }
                }
            }
        }
    }

    fn draw(&self) {
        uefi::system::with_stdout(|out| {
            let _ = out.clear();

            let title = format!("FerrumVM Boot Manager v0.1.0 [{} Host]", host_arch_name());

            set_color(out, Color::LightCyan, Color::Black);
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "  +====================================================+"
            );
            let _ = writeln!(
                out,
                "  |                                                    |"
            );

            set_color(out, Color::White, Color::Black);
            let _ = write!(out, "  |    ");
            set_color(out, Color::LightCyan, Color::Black);
            let _ = write!(out, "{}", title);
            pad(out, 52 - 4 - title.len());
            let _ = writeln!(out, "|");

            set_color(out, Color::LightCyan, Color::Black);
            let _ = writeln!(
                out,
                "  |                                                    |"
            );
            let _ = writeln!(
                out,
                "  +====================================================+"
            );
            let _ = writeln!(
                out,
                "  |                                                    |"
            );

            if self.config.entries.is_empty() {
                set_color(out, Color::Yellow, Color::Black);
                let _ = writeln!(
                    out,
                    "  |   No operating systems configured.                 |"
                );
                let _ = writeln!(
                    out,
                    "  |                                                    |"
                );
                let _ = writeln!(
                    out,
                    "  |   Place config file at:                            |"
                );
                let _ = writeln!(
                    out,
                    "  |   \\EFI\\ferrumvm\\config.txt                         |"
                );
            } else {
                set_color(out, Color::LightGray, Color::Black);
                let _ = writeln!(
                    out,
                    "  |   Select an operating system to boot:              |"
                );
                let _ = writeln!(
                    out,
                    "  |                                                    |"
                );

                for (i, entry) in self.config.entries.iter().enumerate() {
                    self.draw_entry(out, i, entry);
                }
            }

            set_color(out, Color::LightCyan, Color::Black);
            let _ = writeln!(
                out,
                "  |                                                    |"
            );
            let _ = writeln!(
                out,
                "  +====================================================+"
            );
            let _ = writeln!(
                out,
                "  |                                                    |"
            );

            set_color(out, Color::DarkGray, Color::Black);
            let _ = write!(out, "  |  ");
            let _ = write!(out, "Arrow keys: navigate  Enter: boot  Q: quit");
            set_color(out, Color::LightCyan, Color::Black);
            pad(out, 52 - 2 - 43);
            let _ = writeln!(out, "|");

            let _ = writeln!(
                out,
                "  |                                                    |"
            );
            let _ = writeln!(
                out,
                "  +====================================================+"
            );

            set_color(out, Color::LightGray, Color::Black);
        });
    }

    fn draw_entry(
        &self,
        out: &mut uefi::proto::console::text::Output,
        index: usize,
        entry: &OsEntry,
    ) {
        let marker = if index == self.selected { ">" } else { " " };
        let arch_str = format!("{}", entry.arch);
        let label = format!("{} [{}] {} ({})", marker, index + 1, entry.name, arch_str);

        if index == self.selected {
            set_color(out, Color::White, Color::Blue);
        } else {
            set_color(out, Color::LightGray, Color::Black);
        }

        let _ = write!(out, "  |   ");
        let _ = write!(out, "{}", label);

        let content_width = 3 + label.len();
        let total_inner = 52;
        let remaining = if content_width < total_inner {
            total_inner - content_width
        } else {
            1
        };

        set_color(out, Color::LightCyan, Color::Black);
        pad(out, remaining);
        let _ = writeln!(out, "|");
    }

    fn wait_and_handle_key(&mut self) -> Option<Action> {
        let key = read_key();
        match key {
            Key::Special(ScanCode::UP) => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
                Some(Action::Redraw)
            }
            Key::Special(ScanCode::DOWN) => {
                if self.selected + 1 < self.config.entries.len() {
                    self.selected += 1;
                }
                Some(Action::Redraw)
            }
            Key::Printable(c) => {
                let val = u16::from(c);
                match val {
                    0x0D => Some(Action::Boot), // Enter
                    0x71 | 0x51 => Some(Action::Quit), // 'q' or 'Q'
                    0x72 | 0x52 => Some(Action::Redraw), // 'r' or 'R'
                    _ => None,
                }
            }
            Key::Special(ScanCode::ESCAPE) => Some(Action::Quit),
            _ => None,
        }
    }

    fn boot_selected(&self) {
        if self.selected >= self.config.entries.len() {
            return;
        }
        let entry = &self.config.entries[self.selected];

        uefi::system::with_stdout(|out| {
            let _ = out.clear();
            set_color(out, Color::LightGreen, Color::Black);
            let _ = writeln!(out);
            let _ = writeln!(out, "  Booting: {} ({})", entry.name, entry.arch);
            let _ = writeln!(out, "  Path:    {}", entry.path);
            if !entry.description.is_empty() {
                let _ = writeln!(out, "  Info:    {}", entry.description);
            }
            let _ = writeln!(out);
        });

        match loader::load_and_run(entry) {
            Ok(steps) => {
                uefi::system::with_stdout(|out| {
                    set_color(out, Color::LightGreen, Color::Black);
                    let _ = writeln!(out, "  VM executed {} instruction(s).", steps);
                    let _ = writeln!(out);
                    set_color(out, Color::Yellow, Color::Black);
                    let _ = writeln!(
                        out,
                        "  {} host -> {} cross-arch emulation active.",
                        host_arch_name(),
                        entry.arch
                    );
                    let _ = writeln!(out);
                    set_color(out, Color::LightGray, Color::Black);
                    let _ = writeln!(out, "  Press any key to return to menu...");
                });
            }
            Err(msg) => {
                uefi::system::with_stdout(|out| {
                    set_color(out, Color::LightRed, Color::Black);
                    let _ = writeln!(out, "  Error: {}", msg);
                    let _ = writeln!(out);
                    set_color(out, Color::LightGray, Color::Black);
                    let _ = writeln!(out, "  Press any key to return to menu...");
                });
            }
        }

        read_key();
    }

    fn shutdown(&self) {
        uefi::system::with_stdout(|out| {
            let _ = out.clear();
            set_color(out, Color::LightCyan, Color::Black);
            let _ = writeln!(out);
            let _ = writeln!(out, "  FerrumVM shutting down...");
        });
        boot::stall(Duration::from_secs(2));
        uefi::runtime::reset(uefi::runtime::ResetType::SHUTDOWN, Status::SUCCESS, None);
    }
}

enum Action {
    Redraw,
    Boot,
    Quit,
}

fn read_key() -> Key {
    loop {
        let result = uefi::system::with_stdin(|stdin| stdin.read_key());
        if let Ok(Some(key)) = result {
            return key;
        }
        boot::stall(Duration::from_millis(10));
    }
}

fn set_color(out: &mut uefi::proto::console::text::Output, fg: Color, bg: Color) {
    let _ = out.set_color(fg, bg);
}

fn pad(out: &mut uefi::proto::console::text::Output, n: usize) {
    for _ in 0..n {
        let _ = write!(out, " ");
    }
}
