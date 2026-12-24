//! Runs an [`App`], either in a window or offscreen at the same pace.

use crate::app::{App, HostRequest};
use crate::input::{key_code, KeyEvent};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceEvent, ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget};
use winit::keyboard::{Key, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowBuilder};

const TITLE: &str = "Minecraft Minecraft Beta 1.7.3";
const OFFSCREEN_FRAME: Duration = Duration::from_millis(16);
/// Time a stuck frame gets after the deadline before the process is ended.
const GRACE: Duration = Duration::from_secs(10);
pub const DEADLINE_EXIT_CODE: i32 = 124;

/// Ends the program after a time limit, even when a frame hangs.
#[derive(Debug, Clone, Copy)]
pub struct Deadline(Option<Instant>);

impl Deadline {
    pub fn start(limit: Option<Duration>) -> Self {
        if let Some(limit) = limit {
            std::thread::spawn(move || {
                std::thread::sleep(limit + GRACE);
                eprintln!("deadline passed and the client did not stop");
                std::process::exit(DEADLINE_EXIT_CODE);
            });
        }
        Deadline(limit.map(|l| Instant::now() + l))
    }

    fn passed(&self) -> bool {
        self.0.is_some_and(|end| Instant::now() >= end)
    }
}

/// Returns false when the deadline ended the run.
pub fn run_offscreen(app: &mut App, deadline: Deadline) -> bool {
    loop {
        let started = Instant::now();
        app.frame();
        let quit = app.take_requests().contains(&HostRequest::Exit);
        if quit || deadline.passed() {
            app.shutdown();
            return quit;
        }
        std::thread::sleep(OFFSCREEN_FRAME.saturating_sub(started.elapsed()));
    }
}

pub fn create_window(size: (i32, i32), fullscreen: bool) -> Result<(EventLoop<()>, Arc<Window>), String> {
    let events = EventLoop::new().map_err(|e| format!("event loop: {e}"))?;
    let window = WindowBuilder::new()
        .with_title(TITLE)
        .with_inner_size(PhysicalSize::new(size.0 as u32, size.1 as u32))
        .with_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)))
        .build(&events)
        .map_err(|e| format!("window: {e}"))?;
    Ok((events, Arc::new(window)))
}

/// Returns false when the deadline ended the run.
pub fn run_window(app: &mut App, events: EventLoop<()>, window: Arc<Window>, deadline: Deadline) -> Result<bool, String> {
    let mut in_time = true;
    let result = events.run(|event, target| {
        target.set_control_flow(ControlFlow::Poll);
        match event {
            Event::WindowEvent { event, .. } => window_event(app, event, target),
            Event::DeviceEvent { event: DeviceEvent::MouseMotion { delta }, .. } if app.is_captured() => {
                app.input.add_motion(delta.0, -delta.1);
            }
            Event::AboutToWait => {
                app.frame();
                for request in app.take_requests() {
                    match request {
                        HostRequest::Grab(on) => grab(&window, on),
                        HostRequest::Fullscreen(on) => window.set_fullscreen(on.then_some(Fullscreen::Borderless(None))),
                        HostRequest::ShowFolder(folder) => show_folder(&folder),
                        HostRequest::Exit => target.exit(),
                    }
                }
                if deadline.passed() {
                    in_time = false;
                    target.exit();
                }
            }
            _ => {}
        }
    });
    app.shutdown();
    result.map(|_| in_time).map_err(|e| format!("event loop: {e}"))
}

fn window_event(app: &mut App, event: WindowEvent, target: &EventLoopWindowTarget<()>) {
    match event {
        WindowEvent::CloseRequested => target.exit(),
        WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => app.resize(size.width, size.height),
        WindowEvent::Focused(active) => app.set_active(active),
        WindowEvent::KeyboardInput { event, .. } => {
            let physical = match event.physical_key {
                PhysicalKey::Code(code) => Some(code),
                PhysicalKey::Unidentified(_) => None,
            };
            let layout = match &event.logical_key {
                Key::Character(text) => text.chars().next(),
                _ => None,
            };
            // SWARM-STUB: with Ctrl held this gives the control character, as LWJGL does; text fields paste on Ctrl+V.
            let ch = event.text_with_all_modifiers().and_then(|t| t.chars().next()).unwrap_or('\0');
            let down = event.state == ElementState::Pressed;
            let repeat = app.allows_key_repeat();
            app.input.push_key(KeyEvent { code: key_code(physical, layout), down, ch }, repeat);
        }
        WindowEvent::CursorMoved { position, .. } if !app.is_captured() => {
            app.input.move_pointer(position.x as i32, position.y as i32);
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let button = match button {
                MouseButton::Left => 0,
                MouseButton::Right => 1,
                MouseButton::Middle => 2,
                MouseButton::Back => 3,
                MouseButton::Forward => 4,
                MouseButton::Other(n) => n as i32,
            };
            app.input.push_button(button, state == ElementState::Pressed);
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let amount = match delta {
                MouseScrollDelta::LineDelta(_, y) => (y * 120.0) as i32,
                MouseScrollDelta::PixelDelta(p) => p.y as i32,
            };
            if amount != 0 {
                app.input.push_wheel(amount);
            }
        }
        _ => {}
    }
}

/// Failures are ignored: without a grab the game still works, only the pointer can leave.
fn grab(window: &Window, on: bool) {
    window.set_cursor_visible(!on);
    if on {
        let _ = window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
    } else {
        let _ = window.set_cursor_grab(CursorGrabMode::None);
        let size = window.inner_size();
        let _ = window.set_cursor_position(PhysicalPosition::new(size.width / 2, size.height / 2));
    }
}

fn show_folder(folder: &std::path::Path) {
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(folder).spawn() {
        eprintln!("cannot open {}: {e}", folder.display());
    }
}
