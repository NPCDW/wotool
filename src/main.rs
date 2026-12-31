#![cfg_attr(windows, windows_subsystem = "windows")]

mod desktop;
mod ui;
use ui::Locale;

fn main() -> std::process::ExitCode {
    if let Err(error) = ui::run() {
        desktop::message(&format!("{error:#}"));
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
