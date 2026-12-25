//! The Melon client. `app` is the client itself, `host` gives it a window or an offscreen target,
//! and `plug` holds the traits that connect the renderer, the GUI, entity models and worlds.

pub mod app;
pub mod audio;
pub mod control;
pub mod crash;
pub mod digging;
pub mod entity_render;
#[cfg(feature = "extras")]
pub mod extras;
pub mod figures;
pub mod gui;
pub mod host;
pub mod input;
pub mod memory;
pub mod menus;
pub mod options;
pub mod painter;
pub mod play;
pub mod plug;
pub mod render;
pub mod screenshot;
pub mod stepped;
pub mod timer;
