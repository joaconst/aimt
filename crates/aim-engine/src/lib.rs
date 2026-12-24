pub mod beat;
pub mod camera;
pub mod modes;
mod palette;
pub mod physics;
pub mod raycast;
#[cfg(target_arch = "wasm32")]
pub mod renderer;
pub mod visuals;
#[cfg(target_arch = "wasm32")]
mod wasm_api;
#[cfg(target_arch = "wasm32")]
pub use wasm_api::{analyze_track, AimEngine};
