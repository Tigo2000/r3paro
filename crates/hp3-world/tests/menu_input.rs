//! Exercises the retail menu scripts without a window or changes to the install.
//! HP3_TEST_ROOT=/path/to/game cargo test -p hp3-world --test menu_input -- --ignored

mod common;
use common::TestGame;

use hp3_script::{ClassDb, ObjId, Value, Vm};
use hp3_world::{canvas, get, gui, input, interactions, world};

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
    let game = TestGame::from_env();
    let defaults = game.config();
    // Reproduce the broken restore and accidental mouse assignment.
    std::fs::write(game.path().join("System/hp3-settings.ini"), "[Engine.Input]\nW=\nA=\nS=\nD=\nLeftMouse=TURNLEFT\n").unwrap();
    let config = game.config();
    let set = game.packages();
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
    let reloaded = hp3_world::input::Input::from_config(&game.config());
    assert!(reloaded.binding("I").eq_ignore_ascii_case("MoveForward"));
    assert!(reloaded.binding("RightMouse").to_ascii_lowercase().contains("jump"));
    click(&mut vm, reset);
    assert_eq!(world(&mut vm).input.binding("I"), "");
    let reloaded = hp3_world::input::Input::from_config(&game.config());
    assert_eq!(reloaded.binding("W"), "MoveForward");
    assert_eq!(reloaded.binding("LeftMouse"), "Fire");
    let back = control(&mut vm, page, "ButtonBack");
    click(&mut vm, back);
    assert_ne!(gui::top_menu(&mut vm), Some(page), "Back closes the Input page");
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to the user's retail game data"]
fn escape_opens_input_options_with_live_bindings() {
    let game = TestGame::from_env();
    let set = game.packages();
    let mut db = ClassDb::new(&set);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &set.get("HP3_Adv1Express").unwrap(), game.config()).unwrap();
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    input::exec(&mut vm, pc, "BypassCutscene");
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    assert_eq!(hp3_world::save::save_dir(&vm), game.path().join("Save"));
    assert!(game.path().join("Save/Save0.usa").is_file(), "the real level autosave must be confined to scratch");
    assert!(game.path().join("Save/Save1.usa").is_file(), "the chapter checkpoint must be confined to scratch");
    // Remember Input as the last tab, just as when it is revisited in gameplay.
    assert!(interactions::open_menu(&mut vm, "HGame.Tab_OptionsInput"));
    let page = gui::top_menu(&mut vm).unwrap();
    let back = control(&mut vm, page, "ButtonBack");
    click(&mut vm, back);
    assert!(!gui::menu_open(&mut vm));
    hp3_world::set(&mut vm, pc, "strGameMenu", Value::Str("HGame.Tab_OptionsInput".into()));

    for _ in 0..2 {
        // The real Escape path runs ShowMenu from input::apply. Opening the page
        // directly never exercises the input table's availability to its scripts.
        world(&mut vm).input.key_down("Escape");
        input::apply(&mut vm, pc, 1.0 / 60.0);
        world(&mut vm).input.key_up("Escape");
        assert_eq!(gui::top_menu_class(&mut vm).as_deref(), Some("Tab_OptionsInput"));
        let page = gui::top_menu(&mut vm).unwrap();
        let forward = control(&mut vm, page, "btnKeyForward");
        assert!(get(&mut vm, forward, "Caption").as_str().contains('W'), "forward caption: {:?}", get(&mut vm, forward, "Caption"));
        let reset = control(&mut vm, page, "btnReset");
        click(&mut vm, reset);
        let back = control(&mut vm, page, "ButtonBack");
        click(&mut vm, back);
        assert!(!gui::menu_open(&mut vm));
        assert_eq!(world(&mut vm).input.binding("W"), "MoveForward");
        // ReadInput still sees the movement aliases after returning to play.
        world(&mut vm).input.key_down("W");
        input::apply(&mut vm, pc, 1.0 / 60.0);
        assert!(get(&mut vm, pc, "aBaseY").as_float() > 0.0);
        world(&mut vm).input.key_up("W");
    }
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
