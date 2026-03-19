#![no_main]
#![no_std]

extern crate alloc;

mod config;
mod loader;
mod ui;

use log::info;
use uefi::prelude::*;

#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();
    info!("FerrumVM Boot Manager starting...");

    boot::set_watchdog_timer(0, 0x10000, None).unwrap();

    let config = config::load_config().unwrap_or_default();

    let mut menu = ui::BootMenu::new(config);
    menu.run();

    Status::SUCCESS
}
