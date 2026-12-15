// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Started by the content search to read a PDF (see `content::pdf_text`).
    if mrfilesys_lib::pdf_child() {
        return;
    }
    mrfilesys_lib::run()
}
