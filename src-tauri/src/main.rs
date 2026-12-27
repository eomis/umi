#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    if umi::worker_mode() {
        return;
    }
    umi::run()
}
