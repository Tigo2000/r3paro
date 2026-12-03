//! HP3_TEST_ROOT=/path/to/game cargo test -p hp3-world --test menu_video -- --ignored
use std::path::PathBuf;
use hp3_package::PackageSet;
use hp3_script::{ClassDb, ObjId, Value, Vm};
use hp3_world::{canvas, display::{self, Mode}, get, gui, interactions, world};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn object(vm: &mut Vm<'_>, owner: ObjId, name: &str) -> ObjId { get(vm, owner, name).as_obj().unwrap() }
fn bounds(vm: &mut Vm<'_>, o: ObjId) -> [f32; 4] {
    let slot = hp3_world::slot(vm, o, "Bounds").unwrap();
    let values = vm.db.objects.values(o).unwrap();
    std::array::from_fn(|i| values[slot + i].as_float())
}
fn click_at(vm: &mut Vm<'_>, x: f32, y: f32) {
    gui::mouse_move(vm, x, y);
    gui::mouse_button(vm, true);
    gui::mouse_button(vm, false);
}
fn click(vm: &mut Vm<'_>, o: ObjId) {
    canvas::render(vm, 1280, 720);
    let [l, t, r, b] = bounds(vm, o);
    click_at(vm, (l + r) / 2.0, (t + b) / 2.0);
}
fn items(vm: &mut Vm<'_>, list: ObjId) -> Vec<String> {
    match get(vm, list, "Elements") {
        Value::Array(values) => values.iter().map(|v| v.fields()[0].as_str().to_string()).collect(),
        _ => panic!("missing list"),
    }
}
fn select(vm: &mut Vm<'_>, combo: ObjId, text: &str) {
    let show = object(vm, combo, "MyShowListBtn");
    click(vm, show);
    let tiles = canvas::render(vm, 1280, 720);
    assert!(!tiles.iter().any(|t| t.w >= 1279.0 && t.h > 1.0 && t.h < 40.0 && t.y < 50.0), "scrollbar must not span the header");
    let list = object(vm, combo, "List");
    let [l, t, r, b] = bounds(vm, list);
    let entries = items(vm, list);
    let index = entries.iter().position(|s| s == text).unwrap();
    let rows = entries.len().min(8);
    assert!(t > 200.0 && r - l < 500.0, "popup under the selector");
    gui::mouse_move(vm, l + 30.0, t + 5.0);
    while index >= get(vm, list, "Top").as_int() as usize + rows {
        assert!(gui::mouse_wheel(vm, -1.0));
        canvas::render(vm, 1280, 720);
    }
    let top = get(vm, list, "Top").as_int().max(0) as usize;
    click_at(vm, l + 30.0, t + (b - t) / rows as f32 * ((index - top) as f32 + 0.5));
    let edit = object(vm, combo, "Edit");
    assert_eq!(get(vm, edit, "TextStr").as_str(), text);
    let popup = object(vm, combo, "MyListBox");
    assert!(!get(vm, popup, "bVisible").as_bool());
}

fn assert_centered(vm: &mut Vm<'_>, edit: ObjId) {
    let tiles = canvas::render(vm, 1280, 720);
    let [l,t,r,b] = bounds(vm, edit);
    let glyphs: Vec<_> = tiles.iter().filter(|q| q.x >= l && q.x < r && q.y >= t && q.y < b && q.w < 40.0 && q.h < b-t).collect();
    assert!(!glyphs.is_empty());
    let left = glyphs.iter().map(|q| q.x).fold(f32::INFINITY, f32::min);
    let right = glyphs.iter().map(|q| q.x+q.w).fold(f32::NEG_INFINITY, f32::max);
    assert!(((left+right)-(l+r)).abs() < 4.0, "text centre {} versus box centre {}", (left+right)/2.0, (l+r)/2.0);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn resolution_choices_render_apply_revert_and_persist() {
    let root = PathBuf::from(std::env::var_os("HP3_TEST_ROOT").expect("set HP3_TEST_ROOT"));
    let scratch = Scratch(std::env::temp_dir().join(format!("hp3-menu-video-{}", std::process::id())));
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
    let original_mode = Mode { width: 1280, height: 720, fullscreen: false };
    display::configure(&mut vm, original_mode, vec![(640,480), (800,600), (1024,768), (1280,720), (1280,800), (1280,1024),
        (1366,768), (1600,900), (1920,1080), (1920,1200), (2560,1440), (3840,2160)]);
    assert!(interactions::open_menu(&mut vm, "HGame.Tab_OptionsSoundVid"));
    let page = gui::top_menu(&mut vm).unwrap();
    let tiles = canvas::render(&mut vm, 1280, 720);
    let combo = object(&mut vm, page, "cbResolution");
    let edit = object(&mut vm, combo, "Edit");
    assert_eq!(get(&mut vm, edit, "TextStr").as_str(), "1280x720");
    let [l,t,r,b] = bounds(&mut vm, edit);
    assert!(tiles.iter().filter(|q| q.x >= l && q.x < r && q.y >= t && q.y < b && q.w < 40.0).count() >= 8, "the current resolution must draw as text");
    assert_centered(&mut vm, edit);
    let colours = object(&mut vm, page, "cbColorDepth");
    let colour_list = object(&mut vm, colours, "List");
    assert_eq!(items(&mut vm, colour_list), ["Windowed", "Fullscreen"]);
    let mode_edit = object(&mut vm, colours, "Edit");
    assert_eq!(get(&mut vm, mode_edit, "TextStr").as_str(), "Windowed");
    select(&mut vm, combo, "3840x2160");
    select(&mut vm, colours, "Fullscreen");
    let apply = object(&mut vm, page, "btnApplyVideoChanges");
    assert!(get(&mut vm, apply, "bVisible").as_bool());
    click(&mut vm, apply);
    assert_eq!(gui::top_menu_class(&mut vm).as_deref(), Some("VideoChangeOK"));
    let requested = world(&mut vm).display.pending.take().unwrap();
    assert_eq!(requested, Mode { width: 3840, height: 2160, fullscreen: true });
    display::applied(&mut vm, requested);
    for _ in 0..16 { gui::tick(&mut vm, 1.1); }
    let reverted = world(&mut vm).display.pending.take().expect("timeout must request the previous resolution");
    assert_eq!(reverted, original_mode);
    display::applied(&mut vm, reverted);
    assert_eq!(get(&mut vm, edit, "TextStr").as_str(), "1280x720");
    assert_eq!(get(&mut vm, mode_edit, "TextStr").as_str(), "Windowed");

    select(&mut vm, combo, "640x480");
    click(&mut vm, apply);
    let requested = world(&mut vm).display.pending.take().unwrap();
    assert_eq!(requested, Mode { width: 640, height: 480, fullscreen: false }, "Apply respects Windowed despite the original script's 'f' suffix");
    display::applied(&mut vm, requested);
    let confirm = gui::top_menu(&mut vm).unwrap();
    let accept = object(&mut vm, confirm, "btnAccept");
    click(&mut vm, accept);
    display::save_confirmed(&mut vm);
    let saved = hp3_core::Config::load(&scratch.0);
    assert_eq!(saved.get(hp3_world::settings::DISPLAY, "NativeVideoMode"), Some("640x480x32w"));

    // Changing only window mode must enable Apply and retain the same resolution.
    select(&mut vm, colours, "Fullscreen");
    assert!(get(&mut vm, apply, "bVisible").as_bool());
    click(&mut vm, apply);
    let full = world(&mut vm).display.pending.take().unwrap();
    assert_eq!(full, Mode { width: 640, height: 480, fullscreen: true });
    display::applied(&mut vm, full);
    let confirm = gui::top_menu(&mut vm).unwrap();
    let accept = object(&mut vm, confirm, "btnAccept");
    click(&mut vm, accept);
    display::save_confirmed(&mut vm);
    assert_eq!(hp3_core::Config::load(&scratch.0).get(hp3_world::settings::DISPLAY, "NativeVideoMode"), Some("640x480x32f"));

    select(&mut vm, colours, "Windowed");
    click(&mut vm, apply);
    let windowed = world(&mut vm).display.pending.take().unwrap();
    assert!(!windowed.fullscreen);
    display::applied(&mut vm, windowed);
    let confirm = gui::top_menu(&mut vm).unwrap();
    let cancel = object(&mut vm, confirm, "btnBack");
    click(&mut vm, cancel);
    assert_eq!(world(&mut vm).display.pending.take(), Some(full), "Cancel restores fullscreen, rather than reapplying the new selector");
    display::applied(&mut vm, full);
    assert_eq!(get(&mut vm, mode_edit, "TextStr").as_str(), "Fullscreen");

    assert!(interactions::open_menu(&mut vm, "HGame.Tab_OptionsAdvanced"));
    let advanced = gui::top_menu(&mut vm).unwrap();
    for name in ["cbWorldDetail", "cbActorDetail", "cbCharacterDetail", "cbShadows"] {
        let combo = object(&mut vm, advanced, name);
        let edit = object(&mut vm, combo, "Edit");
        assert_centered(&mut vm, edit);
    }
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
