//! SDL display state for the retail video menu. No changes are made from VM callbacks.

use hp3_script::Vm;
use hp3_world::{display::{self, Mode}, settings, world};
use sdl3::video::{Window, WindowFlags};

/// Input uses the same fitted rectangle as presentation, including any black bars.
#[derive(Clone, Copy)]
pub struct Coordinates {
    logical: (u32, u32),
    physical: (u32, u32),
    render: (u32, u32),
}

impl Coordinates {
    pub fn new(logical: (u32, u32), physical: (u32, u32), render: (u32, u32)) -> Self { Self { logical, physical, render } }
    pub fn point(self, x: f32, y: f32) -> (f32, f32) {
        let [left, top, width, height] = crate::present::fit_rect(self.render, self.physical);
        ((x * self.physical.0 as f32 / self.logical.0.max(1) as f32 - left) * self.render.0 as f32 / width,
         (y * self.physical.1 as f32 / self.logical.1.max(1) as f32 - top) * self.render.1 as f32 / height)
    }
}

pub fn render_size(vm: &mut Vm<'_>, window: &Window) -> (u32, u32) {
    let mode = world(vm).display.current;
    if current(window).fullscreen { (mode.width, mode.height) } else { window.size_in_pixels() }
}

pub fn resized(vm: &mut Vm<'_>, window: &Window) {
    if !current(window).fullscreen { display::resized(vm, current(window)); }
}

pub fn current(window: &Window) -> Mode {
    let (width, height) = window.size_in_pixels();
    Mode { width, height, fullscreen: WindowFlags::from(window.window_flags()).contains(WindowFlags::FULLSCREEN) }
}

pub fn configure(vm: &mut Vm<'_>, window: &Window) {
    let mut modes: Vec<_> = window.get_display().and_then(|d| d.get_fullscreen_modes()).map(|modes| {
        modes.into_iter().map(|m| (m.w as u32, m.h as u32)).collect()
    }).unwrap_or_default();
    // Some compositors expose only their desktop mode, with no exclusive mode list.
    if let Ok(desktop) = window.get_display().and_then(|d| d.get_mode()) {
        modes.push((desktop.w as u32, desktop.h as u32));
    }
    if modes.is_empty() {
        let m = current(window);
        modes.push((m.width, m.height));
    }
    let desktop = window.get_display().and_then(|d| d.get_mode()).ok();
    if let Some(desktop) = desktop {
        // Borderless fullscreen can render these sizes even if the display cannot
        // switch to them as exclusive modes. Include useful window sizes too.
        modes.extend([(512,384), (640,480), (800,600), (1024,768), (1280,720), (1280,800), (1280,1024),
            (1366,768), (1600,900), (1920,1080), (2560,1440), (3840,2160)].into_iter()
            .filter(|&(w,h)| w <= desktop.w as u32 && h <= desktop.h as u32));
    }
    let mode = if current(window).fullscreen && world(vm).display.current.fullscreen { world(vm).display.current } else { current(window) };
    display::configure(vm, mode, modes);
}

fn apply(window: &mut Window, mode: Mode) -> Result<(), String> {
    if Mode::parse(&mode.command(), mode.fullscreen).is_none() { return Err("invalid render resolution".into()); }
    // Keep the display at its desktop resolution. The presenter scales the chosen
    // render size with bars, avoiding the monitor/GPU stretching a 4:3 mode to 16:9.
    window.set_fullscreen(false).map_err(|e| e.to_string())?;
    window.set_size(mode.width, mode.height).map_err(|e| e.to_string())?;
    window.set_display_mode(None).map_err(|e| e.to_string())?;
    if mode.fullscreen { window.set_fullscreen(true).map_err(|e| e.to_string())?; }
    if !window.sync() { return Err("the window manager did not complete the display change".into()); }
    Ok(())
}

pub fn restore(vm: &mut Vm<'_>, window: &mut Window) {
    if cfg!(any(target_os = "android", target_os = "emscripten")) { configure(vm, window); return; }
    if let Some(mode) = settings::text(vm, settings::DISPLAY, "NativeVideoMode").and_then(|s| Mode::parse(&s, false)) {
        let old = current(window);
        if let Err(e) = apply(window, mode) {
            eprintln!("display: could not restore {}: {e}", mode.command());
            let _ = apply(window, old);
        } else {
            display::resized(vm, if mode.fullscreen { mode } else { current(window) });
        }
    }
    configure(vm, window);
}

/// Returns true after an applied change, so the caller rebuilds render targets before drawing.
pub fn update(vm: &mut Vm<'_>, window: &mut Window) -> bool {
    let mut changed = false;
    if let Some(mode) = world(vm).display.pending.take() {
        let old = world(vm).display.current;
        match apply(window, mode) {
            Ok(()) => {
                let applied = if mode.fullscreen { mode } else { current(window) };
                display::applied(vm, applied);
                eprintln!("display: {}, window {:?}", applied.command(), window.size_in_pixels());
                changed = true;
            }
            Err(e) => {
                eprintln!("display: could not apply {}: {e}", mode.command());
                let _ = apply(window, old);
                display::resized(vm, old);
                if hp3_world::gui::top_menu_class(vm).is_some_and(|c| c == "VideoChangeOK")
                    && let Some(gui) = world(vm).viewport.gui
                {
                    hp3_world::fire(vm, gui, "CloseMenu", &mut [hp3_script::Value::Bool(false)]);
                }
                display::refresh_menu(vm);
                changed = true; // a partially applied change may also have resized the window
            }
        }
    }
    display::save_confirmed(vm);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_coordinates_follow_letterboxing_and_display_scaling() {
        let c = Coordinates::new((2560,1440), (2560,1440), (640,480));
        assert_eq!(c.point(320.0, 0.0), (0.0, 0.0));
        assert_eq!(c.point(1280.0, 720.0), (320.0, 240.0));
        assert_eq!(c.point(2240.0, 1440.0), (640.0, 480.0));
        assert!(c.point(100.0, 720.0).0 < 0.0, "bars must not hit menu controls");
        let hidpi = Coordinates::new((1280,720), (2560,1440), (640,480));
        assert_eq!(hidpi.point(640.0, 360.0), (320.0, 240.0));
    }

    #[test]
    #[ignore = "run separately with SDL_VIDEODRIVER=dummy"]
    fn sdl_window_resolution_changes_and_restores() {
        let sdl = sdl3::init().unwrap();
        let video = sdl.video().unwrap();
        let mut window = video.window("hp3-display-test", 1280, 720).build().unwrap();
        let original = current(&window);
        let mode = Mode { width: 800, height: 600, fullscreen: false };
        apply(&mut window, mode).unwrap();
        assert_eq!(current(&window), mode);
        apply(&mut window, original).unwrap();
        assert_eq!(current(&window), original);
        assert!(apply(&mut window, Mode { width: 9999, height: 9999, fullscreen: true }).is_err());
        assert_eq!(current(&window), original, "an unsupported mode must leave the window intact");
        let desktop = window.get_display().unwrap().get_mode().unwrap();
        let fullscreen = Mode { width: desktop.w as u32, height: desktop.h as u32, fullscreen: true };
        apply(&mut window, fullscreen).unwrap();
        assert_eq!(current(&window), fullscreen);
        let low_fullscreen = Mode { width: 640, height: 480, fullscreen: true };
        apply(&mut window, low_fullscreen).unwrap();
        assert_eq!(current(&window), fullscreen, "low render resolution keeps the physical desktop mode");
        apply(&mut window, original).unwrap();
        assert_eq!(current(&window), original);
    }
}
