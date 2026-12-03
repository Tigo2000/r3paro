//! Exercises the retail menu scripts without a window or changes to the install.
//! HP3_TEST_ROOT=/path/to/game cargo test -p hp3-world --test menu_input -- --ignored

use std::path::PathBuf;

use hp3_package::PackageSet;
use hp3_script::{ClassDb, ObjId, Vm};
use hp3_world::{canvas, get, gui, interactions, world};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn control(vm: &mut Vm<'_>, page: ObjId, name: &str) -> ObjId {
    get(vm, page, name).as_obj().unwrap_or_else(|| panic!("missing {name}"))
}

fn click(vm: &mut Vm<'_>, o: ObjId) {
    canvas::render(vm, 1280, 720);
    let slot = hp3_world::slot(vm, o, "Bounds").unwrap();
    let values = vm.db.objects.values(o).unwrap();
    let x = (values[slot].as_float() + values[slot + 2].as_float()) / 2.0;
    let y = (values[slot + 1].as_float() + values[slot + 3].as_float()) / 2.0;
    gui::mouse_move(vm, x, y);
    gui::mouse_button(vm, true);
    gui::mouse_button(vm, false);
}

fn press(vm: &mut Vm<'_>, key: u8) {
    gui::key(vm, key, 1, 0.0);
    gui::key(vm, key, 3, 0.0);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to the user's retail game data"]
fn restore_capture_and_restart_with_retail_scripts() {
    let root = PathBuf::from(std::env::var_os("HP3_TEST_ROOT").expect("set HP3_TEST_ROOT"));
    let scratch = Scratch(std::env::temp_dir().join(format!("hp3-menu-input-{}", std::process::id())));
    let system = scratch.0.join("System");
    std::fs::create_dir_all(&system).unwrap();
    let original = hp3_core::Config::load(&root);
    for entry in std::fs::read_dir(&original.system).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if matches!(name.as_str(), "default.ini" | "user.ini" | "defuser.ini") {
            std::fs::copy(entry.path(), system.join(entry.file_name())).unwrap();
        }
    }
    // Reproduce the broken restore and accidental mouse assignment.
    std::fs::write(system.join("hp3-settings.ini"), "[Engine.Input]\nW=\nA=\nS=\nD=\nLeftMouse=TURNLEFT\n").unwrap();
    let config = hp3_core::Config::load(&scratch.0);
    let defaults = original;
    let set = PackageSet::open(&root).unwrap();
    let mut db = ClassDb::new(&set);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    let map = set.get("HP_preamble").unwrap();
    hp3_world::load(&mut vm, &map, config).unwrap();
    assert!(interactions::open_menu(&mut vm, "HGame.Tab_OptionsInput"));
    let page = gui::top_menu(&mut vm).unwrap();
    let reset = control(&mut vm, page, "btnReset");
    click(&mut vm, reset);
    for key in ["W", "A", "S", "D", "LeftMouse", "RightMouse", "Space", "Tab", "Enter", "Escape"] {
        assert_eq!(world(&mut vm).input.binding(key), defaults.get_in("DefUser.ini", "Engine.Input", key).unwrap(), "restore {key}");
    }

    for (name, code) in [("btnKeyForward", b'W'), ("btnKeyBackward", b'S'), ("btnKeyStrafeLeft", b'A'), ("btnKeyStrafeRight", b'D')] {
        let button = control(&mut vm, page, name);
        let before = world(&mut vm).input.binding("LeftMouse");
        click(&mut vm, button);
        assert!(get(&mut vm, page, "bPolling").as_bool(), "click starts capture for {name}");
        assert_eq!(world(&mut vm).input.binding("LeftMouse"), before, "opening capture must not bind the click");
        gui::tick(&mut vm, 0.6);
        assert!(get(&mut vm, button, "Caption").as_str().starts_with("< "), "show pending capture");
        press(&mut vm, code);
        assert!(!get(&mut vm, page, "bPolling").as_bool());
        assert_eq!(world(&mut vm).input.binding(&(code as char).to_string()), defaults.get_in("DefUser.ini", "Engine.Input", &(code as char).to_string()).unwrap());
    }

    // A different key persists, and another click can deliberately bind a mouse button.
    let forward = control(&mut vm, page, "btnKeyForward");
    click(&mut vm, forward);
    press(&mut vm, b'I');
    assert!(world(&mut vm).input.binding("I").eq_ignore_ascii_case("MoveForward"));
    let jump = control(&mut vm, page, "btnKeyJump");
    click(&mut vm, jump);
    gui::key(&mut vm, 2, 1, 0.0);
    assert!(world(&mut vm).input.binding("RightMouse").to_ascii_lowercase().contains("jump"));
    let reloaded = hp3_world::input::Input::from_config(&hp3_core::Config::load(&scratch.0));
    assert!(reloaded.binding("I").eq_ignore_ascii_case("MoveForward"));
    assert!(reloaded.binding("RightMouse").to_ascii_lowercase().contains("jump"));
    click(&mut vm, reset);
    assert_eq!(world(&mut vm).input.binding("I"), "");
    let reloaded = hp3_world::input::Input::from_config(&hp3_core::Config::load(&scratch.0));
    assert_eq!(reloaded.binding("W"), "MoveForward");
    assert_eq!(reloaded.binding("LeftMouse"), "Fire");
    let back = control(&mut vm, page, "ButtonBack");
    click(&mut vm, back);
    assert_ne!(gui::top_menu(&mut vm), Some(page), "Back closes the Input page");
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
