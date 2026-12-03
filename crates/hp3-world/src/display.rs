//! Display commands used by the shipped video options and confirmation scripts.
//! NOT yet verified against Engine.dll; the platform applies queued mode changes.

use hp3_script::{ObjId, Value, Vm};
use crate::{fire, get, gui, set, settings, world};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl Mode {
    pub fn parse(text: &str, fullscreen: bool) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let (size, fullscreen) = if let Some(size) = text.strip_suffix('f') {
            (size, true)
        } else if let Some(size) = text.strip_suffix('w') {
            (size, false)
        } else { (text.as_str(), fullscreen) };
        let parts: Vec<_> = size.split('x').collect();
        if !(2..=3).contains(&parts.len()) || (parts.len() == 3 && parts[2] != "32") { return None; }
        let (width, height) = (parts[0].parse().ok()?, parts[1].parse().ok()?);
        if !(320..=8192).contains(&width) || !(200..=8192).contains(&height) { return None; }
        Some(Self { width, height, fullscreen })
    }

    pub fn resolution(self) -> String { format!("{}x{}", self.width, self.height) }
    pub fn command(self) -> String { format!("{}x32{}", self.resolution(), if self.fullscreen { 'f' } else { 'w' }) }
}

pub struct Display {
    pub current: Mode,
    pub modes: Vec<(u32, u32)>,
    pub pending: Option<Mode>,
    preview: bool,
    /// Only the initial command of a confirmation uses the menu's mode choice;
    /// Cancel and timeout must retain the original command's window/fullscreen suffix.
    dialog: Option<ObjId>,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            current: Mode { width: 1280, height: 720, fullscreen: false },
            // Headless tools have no display. The app supplies SDL's actual modes.
            modes: vec![(512, 384), (640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 1024)],
            pending: None,
            preview: false,
            dialog: None,
        }
    }
}

pub fn configure(vm: &mut Vm<'_>, mode: Mode, mut modes: Vec<(u32, u32)>) {
    modes.retain(|&(w, h)| (320..=8192).contains(&w) && (200..=8192).contains(&h));
    modes.sort_unstable();
    modes.dedup();
    world(vm).display.modes = modes;
    resized(vm, mode);
}

pub fn resized(vm: &mut Vm<'_>, mode: Mode) {
    world(vm).display.current = mode;
    if let Some(gui) = world(vm).viewport.gui {
        set(vm, gui, "GameResolution", Value::Str(mode.resolution()));
    }
}

pub fn console(vm: &mut Vm<'_>, verb: &str, args: &[&str]) -> Option<String> {
    match verb.to_ascii_lowercase().as_str() {
        "supportedresolution" => {
            let param = |name: &str| args.iter().find_map(|s| {
                let (k, v) = s.split_once('=')?;
                k.eq_ignore_ascii_case(name).then(|| v.parse::<u32>().ok()).flatten()
            });
            let supported = param("BITDEPTH") == Some(32)
                && param("WIDTH").zip(param("HEIGHT")).is_some_and(|size| world(vm).display.modes.contains(&size));
            Some(if supported { "1" } else { "0" }.into())
        }
        "isfullscreen" => Some(if world(vm).display.current.fullscreen { "True" } else { "False" }.into()),
        "setres" => {
            if let Some(mut mode) = args.first().and_then(|s| Mode::parse(s, world(vm).display.current.fullscreen)) {
                // The retail ApplyChanges script unconditionally appends 'f'. Use the
                // explicit selector for the first command, while leaving its revert intact.
                if let Some(dialog) = gui::top_menu(vm)
                    && gui::top_menu_class(vm).as_deref() == Some("VideoChangeOK")
                    && world(vm).display.dialog != Some(dialog)
                {
                    world(vm).display.dialog = Some(dialog);
                    if let Some(page) = get(vm, dialog, "ParentPage").as_obj()
                        && let Some(combo) = get(vm, page, "cbColorDepth").as_obj()
                        && let Some(edit) = get(vm, combo, "Edit").as_obj()
                    {
                        match get(vm, edit, "TextStr").as_str() {
                            "Windowed" => mode.fullscreen = false,
                            "Fullscreen" => mode.fullscreen = true,
                            _ => {},
                        }
                    }
                }
                world(vm).display.pending = Some(mode);
            }
            Some(String::new())
        }
        _ => None,
    }
}

/// Acknowledges a successful platform change and starts the game's 15-second confirmation.
pub fn applied(vm: &mut Vm<'_>, mode: Mode) {
    resized(vm, mode);
    if let Some(page) = gui::top_menu(vm)
        && gui::top_menu_class(vm).is_some_and(|c| c == "VideoChangeOK")
    {
        world(vm).display.preview = true;
        // A revert is requested while the confirmation closes; do not restart its timer.
        if get(vm, page, "TimerInterval").as_float() == 0.0 {
            fire(vm, page, "StartTimer", &mut []);
        }
    } else {
        refresh_menu(vm);
        save(vm);
        world(vm).display.preview = false;
        world(vm).display.dialog = None;
    }
}

/// A cancel or failed platform change must also put the selector back to the actual mode.
pub fn refresh_menu(vm: &mut Vm<'_>) {
    if let Some(page) = gui::top_menu(vm)
        && gui::top_menu_class(vm).is_some_and(|c| c == "Tab_OptionsSoundVid")
        && let Some(combo) = get(vm, page, "cbResolution").as_obj()
    {
        let text = world(vm).display.current.resolution();
        fire(vm, combo, "SetText", &mut [Value::Str(text)]);
        if let Some(selector) = get(vm, page, "cbColorDepth").as_obj() {
            let mode = mode_label(world(vm).display.current.fullscreen);
            fire(vm, selector, "SetText", &mut [Value::Str(mode.into())]);
        }
        fire(vm, page, "GetSettings", &mut []);
        if let Some(apply) = get(vm, page, "btnApplyVideoChanges").as_obj() {
            set(vm, apply, "bVisible", Value::Bool(false));
        }
    }
}

pub fn save_confirmed(vm: &mut Vm<'_>) {
    if world(vm).display.preview && world(vm).display.pending.is_none()
        && gui::top_menu_class(vm).is_none_or(|c| c != "VideoChangeOK")
    {
        save(vm);
        world(vm).display.preview = false;
        world(vm).display.dialog = None;
    }
}

pub fn mode_label(fullscreen: bool) -> &'static str { if fullscreen { "Fullscreen" } else { "Windowed" } }

fn save(vm: &mut Vm<'_>) {
    let mode = world(vm).display.current.command();
    settings::store(vm, settings::DISPLAY, "NativeVideoMode", &mode);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mode_commands_and_rejects_unrenderable_requests() {
        let mode = Mode::parse("1920x1080x32f", false).unwrap();
        assert!(mode.fullscreen);
        assert_eq!(mode.command(), "1920x1080x32f");
        assert!(!Mode::parse("1280x720x32w", true).unwrap().fullscreen);
        for invalid in ["0x0", "99999x99999", "1920x1080x16f", "800x600x32x32", "800x", "garbage"] {
            assert!(Mode::parse(invalid, false).is_none(), "{invalid}");
        }
    }
}
