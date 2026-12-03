//! HP3_TEST_ROOT=/path/to/game cargo test -p hp3-world --test menu_exit -- --ignored
use std::path::PathBuf;
use hp3_package::PackageSet;
use hp3_script::{ClassDb, ObjId, Value, Vm};
use hp3_world::{canvas, get, gui, world};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn control(vm: &mut Vm<'_>, owner: ObjId, name: &str) -> ObjId {
    get(vm, owner, name).as_obj().unwrap_or_else(|| panic!("missing {name}"))
}

fn click(vm: &mut Vm<'_>, o: ObjId) {
    canvas::render(vm, 1280, 720);
    let slot = hp3_world::slot(vm, o, "Bounds").unwrap();
    let values = vm.db.objects.values(o).unwrap();
    let (x, y) = ((values[slot].as_float() + values[slot + 2].as_float()) / 2.0,
        (values[slot + 1].as_float() + values[slot + 3].as_float()) / 2.0);
    gui::mouse_move(vm, x, y);
    gui::mouse_button(vm, true);
    gui::mouse_button(vm, false);
    hp3_world::tick(vm, 1.0 / 60.0);
}

fn top(vm: &mut Vm<'_>, class: &str) -> ObjId {
    assert_eq!(gui::top_menu_class(vm).as_deref(), Some(class));
    gui::top_menu(vm).unwrap()
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn options_exit_returns_to_frontend_and_quit_still_exits() {
    let root = PathBuf::from(std::env::var_os("HP3_TEST_ROOT").expect("set HP3_TEST_ROOT"));
    let scratch = Scratch(std::env::temp_dir().join(format!("hp3-menu-exit-{}", std::process::id())));
    let system = scratch.0.join("System");
    std::fs::create_dir_all(&system).unwrap();
    let original = hp3_core::Config::load(&root);
    for entry in std::fs::read_dir(&original.system).unwrap().flatten() {
        if matches!(entry.file_name().to_string_lossy().to_ascii_lowercase().as_str(), "default.ini" | "user.ini" | "defuser.ini") {
            std::fs::copy(entry.path(), system.join(entry.file_name())).unwrap();
        }
    }
    let set = PackageSet::open(&root).unwrap();
    let mut db = ClassDb::new(&set);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &set.get("HP_preamble").unwrap(), hp3_core::Config::load(&scratch.0)).unwrap();
    let pc = world(&mut vm).player.unwrap();

    // Enter through the real front-end button: opening a page directly misses
    // bOptionsMenuOnly and does not reproduce the stuck options menu.
    for (tab, class) in [("btnInput", "Tab_OptionsInput"), ("btnSndVid", "Tab_OptionsSoundVid"), ("btnAdvanced", "Tab_OptionsAdvanced")] {
        let front = top(&mut vm, "HPPageFrontend");
        let options = control(&mut vm, front, "btnOptionsMask");
        click(&mut vm, options);
        assert!(get(&mut vm, pc, "bOptionsMenuOnly").as_bool());
        if gui::top_menu_class(&mut vm).as_deref() != Some(class) {
            let page = gui::top_menu(&mut vm).unwrap();
            let button = control(&mut vm, page, tab);
            click(&mut vm, button);
        }
        let page = top(&mut vm, class);
        let exit = control(&mut vm, page, "buttonQuit");
        click(&mut vm, exit);
        let confirm = top(&mut vm, "HPPageExit");
        let no = control(&mut vm, confirm, "btnNo");
        click(&mut vm, no);
        assert_eq!(top(&mut vm, class), page, "No keeps the options page open");
        assert!(!world(&mut vm).quit_requested);

        click(&mut vm, exit);
        let confirm = top(&mut vm, "HPPageExit");
        let yes = control(&mut vm, confirm, "btnYes");
        click(&mut vm, yes);
        top(&mut vm, "HPPageFrontend");
        assert!(!world(&mut vm).quit_requested, "Exit to Main Menu keeps the application open");
        assert!(!get(&mut vm, pc, "bOptionsMenuOnly").as_bool());
        let gui = world(&mut vm).viewport.gui.unwrap();
        let Value::Array(pages) = get(&mut vm, gui, "MenuStack") else { panic!("missing menu stack") };
        assert_eq!(pages.len(), 1, "reuse the existing front end");
    }

    let front = top(&mut vm, "HPPageFrontend");
    let quit = control(&mut vm, front, "btnQuitMask");
    click(&mut vm, quit);
    let confirm = top(&mut vm, "HPPageQuit");
    let no = control(&mut vm, confirm, "btnNo");
    click(&mut vm, no);
    top(&mut vm, "HPPageFrontend");
    assert!(!world(&mut vm).quit_requested);
    click(&mut vm, quit);
    let confirm = top(&mut vm, "HPPageQuit");
    let yes = control(&mut vm, confirm, "btnYes");
    click(&mut vm, yes);
    assert!(world(&mut vm).quit_requested, "main-menu Quit still closes the application");
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
