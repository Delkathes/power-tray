#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod icons;
mod log;
mod power;
mod single_instance;
mod tray_ui;
mod win;

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW};
use windows::core::PCWSTR;

use crate::win::wide;

const INSTANCE_MUTEX: &str = r"Local\power-tray-single-instance";

fn main() {
    log::install_panic_hook();
    let _instance = match single_instance::SingleInstance::acquire(INSTANCE_MUTEX) {
        Ok(Some(guard)) => guard,
        Ok(None) => return,
        Err(error) => {
            report_startup_failure(&error);
            return;
        }
    };
    if let Err(error) = app::run() {
        report_startup_failure(&error);
    }
}

pub(crate) fn report_startup_failure(error: &anyhow::Error) {
    log::error("startup", &format!("{error:#}"));
    show_error_dialog(
        "Power Tray",
        &format!("Power Tray could not start:\n\n{error:#}"),
    );
}

pub(crate) fn show_error_dialog(title: &str, message: &str) {
    let message = wide(message);
    let title = wide(title);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}
