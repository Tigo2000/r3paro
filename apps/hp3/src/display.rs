//! SDL display state for the retail video menu. No changes are made from VM callbacks.

use hp3_script::Vm;
use hp3_world::{display::{self, Mode}, settings, world};
use sdl3::video::{Window, WindowFlags};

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
    display::configure(vm, current(window), modes);
}

fn apply(window: &mut Window, mode: Mode) -> Result<(), String> {
    // Choose an exact SDL mode; a different refresh rate is fine, a different size isn't.
    let fullscreen = if mode.fullscreen {
        let display = window.get_display().map_err(|e| e.to_string())?;
        let modes = display.get_fullscreen_modes().unwrap_or_default();
        let exact = modes.into_iter().find(|m| m.w == mode.width as i32 && m.h == mode.height as i32);
        if exact.is_none() && !display.get_mode().is_ok_and(|m| m.w == mode.width as i32 && m.h == mode.height as i32) {
            return Err(format!("unsupported fullscreen resolution {}", mode.resolution()));
        }
        exact
    } else { None };
    window.set_fullscreen(false).map_err(|e| e.to_string())?;
    window.set_size(mode.width, mode.height).map_err(|e| e.to_string())?;
    window.set_display_mode(fullscreen).map_err(|e| e.to_string())?;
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
        }
    }
    configure(vm, window);
}

/// Returns true after an applied change, so the caller rebuilds render targets before drawing.
pub fn update(vm: &mut Vm<'_>, window: &mut Window) -> bool {
    let mut changed = false;
    if let Some(mode) = world(vm).display.pending.take() {
        let old = current(window);
        match apply(window, mode) {
            Ok(()) => {
                display::applied(vm, current(window));
                eprintln!("display: {}", current(window).command());
                changed = true;
            }
            Err(e) => {
                eprintln!("display: could not apply {}: {e}", mode.command());
                let _ = apply(window, old);
                display::resized(vm, current(window));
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
    #[ignore = "run separately with SDL_VIDEODRIVER=dummy"]
    fn sdl_window_resolution_changes_and_restores() {
        let sdl = sdl3::init().unwrap();
        let video = sdl.video().unwrap();
        let mut window = video.window("hp3-display-test", 1280, 720).hidden().build().unwrap();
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
        apply(&mut window, original).unwrap();
        assert_eq!(current(&window), original);
    }
}
