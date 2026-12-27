#![cfg_attr(not(test), windows_subsystem = "windows")]

mod clipboard;
mod engine;
mod gfx;
mod rng;
mod ui;
mod win32;

fn main() {
    let exit_code = ui::run();
    std::process::exit(exit_code);
}
