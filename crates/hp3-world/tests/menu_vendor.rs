//! Shop text rendered through the retail GUI scripts in a disposable install.
mod common;
use common::TestGame;
use hp3_script::{ClassDb, Value, Vm};
use hp3_world::{canvas, get, gui, interactions, set, world};

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn shop_labels_use_readable_ink_and_keep_explicit_colors() {
    let game = TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP_preamble").unwrap(), game.config()).unwrap();
    assert!(interactions::open_menu(&mut vm, "HGame.HPPageVendor"));
    let page = gui::top_menu(&mut vm).unwrap();
    for (name, caption) in [("lblInfo0", "Grogan Stump"), ("lblInfo1", "Popular Minister for Magic, appointed 1811."),
        ("lblInfo2", "You can't afford this item right now.")]
    {
        let label = get(&mut vm, page, name).as_obj().unwrap();
        set(&mut vm, label, "Caption", Value::Str(caption.into()));
        let tiles = canvas::render(&mut vm, 1280, 720);
        let slot = hp3_world::slot(&mut vm, label, "Bounds").unwrap();
        let values = vm.db.objects.values(label).unwrap();
        let bounds: Vec<_> = (0..4).map(|i| values[slot + i].as_float()).collect();
        let inside = |t: &&canvas::Tile| t.x >= bounds[0] && t.x < bounds[2] && t.y >= bounds[1] && t.y < bounds[3]
            && t.w < 50.0 && t.h < 50.0;
        assert!(tiles.iter().filter(inside).any(|t| t.color == [40, 28, 16, 255]), "readable {name}");
        assert!(!tiles.iter().filter(inside).any(|t| t.color == [255; 4]), "no white {name}");
        // Drawing must not rewrite the component's declared color.
        assert!(get(&mut vm, label, "TextColor").fields().iter().all(|v| v.as_byte() == 255));
    }
    let label = get(&mut vm, page, "lblInfo0").as_obj().unwrap();
    set(&mut vm, label, "TextColor", Value::Struct(vec![Value::Byte(200), Value::Byte(0), Value::Byte(0), Value::Byte(255)].into()));
    assert!(canvas::render(&mut vm, 1280, 720).iter().any(|t| t.color == [200, 0, 0, 255]), "keep explicitly colored labels");
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
