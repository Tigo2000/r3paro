//! HP3_TEST_ROOT=/path/to/game cargo test --release -p hp3-world --test menu_hippogriff -- --ignored
mod common;

use hp3_script::{ClassDb, ObjId, Value, Vm};
use hp3_world::{canvas, fire, get, gui, world};

fn control(vm: &mut Vm<'_>, page: ObjId, name: &str) -> ObjId {
    get(vm, page, name).as_obj().unwrap_or_else(|| panic!("missing {name}"))
}

fn click(vm: &mut Vm<'_>, button: ObjId) {
    canvas::render(vm, 1280, 720);
    let slot = hp3_world::slot(vm, button, "Bounds").unwrap();
    let values = vm.db.objects.values(button).unwrap();
    let x = (values[slot].as_float() + values[slot + 2].as_float()) / 2.0;
    let y = (values[slot + 1].as_float() + values[slot + 3].as_float()) / 2.0;
    gui::mouse_move(vm, x, y);
    gui::mouse_button(vm, true);
    gui::mouse_button(vm, false);
}

fn with_menu(check: impl FnOnce(&mut Vm<'_>, ObjId)) {
    let game = common::TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP_preamble").unwrap(), game.config()).unwrap();
    hp3_world::travel(&mut vm, "HP3_COMC?GameState=GState060").unwrap();
    for _ in 0..180 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    assert_eq!(gui::top_menu_class(&mut vm).as_deref(), Some("HPPageHippoFlyMenu"));
    let page = gui::top_menu(&mut vm).unwrap();
    check(&mut vm, page);
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn course_menu_exit_can_be_cancelled_and_confirmed() {
    with_menu(|vm, page| {
        // The retail page consumes all keyboard events, including Escape.
        assert!(gui::key(vm, 27, 1, 0.0));
        assert_eq!(gui::top_menu(vm), Some(page));
        let exit = control(vm, page, "btnExit");
        click(vm, exit);
        assert_eq!(gui::top_menu_class(vm).as_deref(), Some("HPPageExit"));
        let confirm = gui::top_menu(vm).unwrap();
        let no = control(vm, confirm, "btnNo");
        click(vm, no);
        assert_eq!(gui::top_menu(vm), Some(page));
        click(vm, exit);
        let confirm = gui::top_menu(vm).unwrap();
        let yes = control(vm, confirm, "btnYes");
        click(vm, yes);
        for _ in 0..120 {
            hp3_world::tick(vm, 1.0 / 60.0);
            if gui::top_menu_class(vm).as_deref() == Some("HPPageFrontend") {
                assert!(!world(vm).quit_requested);
                return;
            }
        }
        panic!("Exit to Main Menu never opened the front end");
    });
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn selecting_a_course_and_playing_closes_menu() {
    with_menu(|vm, page| {
        // Match a completed first course, with the second course available.
        let manager = control(vm, page, "GameManager");
        fire(vm, manager, "SetStats", &mut [Value::Int(0), Value::Int(2100)]);
        fire(vm, page, "UpdateTrackStats", &mut []);
        let track = control(vm, page, "btnTrack0");
        click(vm, track);
        assert_eq!(get(vm, page, "Selection").as_int(), 0);
        let second = control(vm, page, "btnTrack1");
        assert_ne!(get(vm, second, "MenuState").as_byte(), gui::MSAT_DISABLED);
        click(vm, second);
        assert_eq!(get(vm, page, "Selection").as_int(), 1);
        let locked = control(vm, page, "btnTrack4");
        assert_eq!(get(vm, locked, "MenuState").as_byte(), gui::MSAT_DISABLED);
        click(vm, locked);
        assert_eq!(get(vm, page, "Selection").as_int(), 1, "locked courses remain unavailable");
        let play = control(vm, page, "btnPlay");
        click(vm, play);
        assert!(!gui::menu_open(vm), "Play must close the course menu");
        assert_eq!(fire(vm, manager, "GetCurTrack", &mut []).as_int(), 1, "Play starts the selected course");
        let li = world(vm).level_info.unwrap();
        assert!(get(vm, li, "Pauser").as_obj().is_none(), "Play must unpause the level");
    });
}
