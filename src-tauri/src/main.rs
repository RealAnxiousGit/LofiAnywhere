#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Request dedicated NVIDIA / AMD GPU for hardware-accelerated Vibe Mode rendering.
#[no_mangle]
pub static NvOptimusEnablement: u32 = 1;

#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: u32 = 1;

fn main() {
    lofi_anywhere_lib::run();
}
