//! Collection availability follows the shipped scripts, including disabled controls.
mod common;
use common::TestGame;
use hp3_script::{ClassDb, ObjId, Value, Vm};
use hp3_world::{canvas, fire, get, gui, interactions, set, world};

fn control(vm: &mut Vm<'_>, page: ObjId, name: &str) -> ObjId {
    get(vm, page, name).as_obj().unwrap_or_else(|| panic!("missing {name}"))
}

fn hover(vm: &mut Vm<'_>, o: ObjId) {
    canvas::render(vm, 1280, 720);
    let slot = hp3_world::slot(vm, o, "Bounds").unwrap();
    let values = vm.db.objects.values(o).unwrap();
    let x = (values[slot].as_float() + values[slot + 2].as_float()) / 2.0;
    let y = (values[slot + 1].as_float() + values[slot + 3].as_float()) / 2.0;
    gui::mouse_move(vm, x, y);
}

fn click(vm: &mut Vm<'_>, o: ObjId) {
    hover(vm, o);
    gui::mouse_button(vm, true);
    gui::mouse_button(vm, false);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn empty_categories_stay_disabled_and_owned_cards_still_open() {
    let game = TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP_preamble").unwrap(), game.config()).unwrap();
    assert!(interactions::open_menu(&mut vm, "HGame.Tab_CardsFolio"));
    let folio = gui::top_menu(&mut vm).unwrap();
    for category in ["WZ", "WI", "QU", "VP", "GB", "HG", "GI", "DR", "BE", "BO"] {
        let button = control(&mut vm, folio, &format!("btnCard{category}"));
        assert_eq!(get(&mut vm, button, "MenuState").as_byte(), 4, "empty {category}");
        hover(&mut vm, button);
        assert_eq!(get(&mut vm, button, "MenuState").as_byte(), 4, "hover must retain placeholder for {category}");
        let mask = control(&mut vm, folio, &format!("btnCard{category}Mask"));
        let gui = world(&mut vm).viewport.gui.unwrap();
        assert_eq!(get(&mut vm, gui, "ActiveControl").as_obj(), Some(mask), "retail masks intentionally supply category hints");
        gui::mouse_button(&mut vm, true);
        gui::mouse_button(&mut vm, false);
        assert_eq!(gui::top_menu(&mut vm), Some(folio), "empty {category} cannot open");
        assert_eq!(get(&mut vm, button, "MenuState").as_byte(), 4);
    }

    // Collect one real card through the manager's script, then reopen the folio.
    let manager = control(&mut vm, folio, "wcm");
    let card = vm.db.find("WC_GroganStump").unwrap();
    let card_class = vm.db.get(card).object;
    fire(&mut vm, manager, "MarkWizardCardAsOwned", &mut [Value::Object(Some(card_class))]);
    assert_eq!(fire(&mut vm, manager, "CardsFoundInCardSet", &mut [Value::Str("WZ".into())]).as_int(), 1);
    assert!(interactions::open_menu(&mut vm, "HGame.Tab_CardsFolio"));
    let folio = gui::top_menu(&mut vm).unwrap();
    let wizards = control(&mut vm, folio, "btnCardWZ");
    assert_eq!(get(&mut vm, wizards, "MenuState").as_byte(), 0);
    hover(&mut vm, wizards);
    assert_eq!(get(&mut vm, wizards, "MenuState").as_byte(), 1);
    click(&mut vm, wizards);
    assert_eq!(gui::top_menu_class(&mut vm).as_deref(), Some("Tab_CardsDetail"));
    let details = gui::top_menu(&mut vm).unwrap();
    // The retail page selects the first page with an owned card automatically.
    assert_eq!(get(&mut vm, details, "Page").as_int(), 1);
    for index in [0, 2, 3, 4] {
        let button = control(&mut vm, details, &format!("btnCard{index}"));
        assert_eq!(get(&mut vm, button, "MenuState").as_byte(), 4, "uncollected individual card {index}");
        click(&mut vm, button);
        assert_eq!(get(&mut vm, button, "MenuState").as_byte(), 4);
        assert_eq!(gui::top_menu(&mut vm), Some(details));
    }
    // Navigate to a completely empty page, then back to Grogan Stump (wizard 7).
    let right = control(&mut vm, details, "btnRight");
    click(&mut vm, right);
    assert_eq!(get(&mut vm, details, "Page").as_int(), 2);
    for index in 0..5 {
        let button = control(&mut vm, details, &format!("btnCard{index}"));
        click(&mut vm, button);
        assert_eq!(get(&mut vm, button, "MenuState").as_byte(), 4);
    }
    let left = control(&mut vm, details, "btnLeft");
    click(&mut vm, left);
    let owned = control(&mut vm, details, "btnCard1");
    assert_eq!(get(&mut vm, owned, "MenuState").as_byte(), 0);
    set(&mut vm, details, "SelectedCardSlot", Value::Int(0));
    click(&mut vm, owned);
    assert_eq!(get(&mut vm, details, "SelectedCardSlot").as_int(), 1);

    // A control disabled after becoming active must also reject the next click
    // and stay disabled when the pointer leaves it.
    set(&mut vm, owned, "MenuState", Value::Byte(4));
    set(&mut vm, details, "SelectedCardSlot", Value::Int(0));
    gui::mouse_button(&mut vm, true);
    gui::mouse_button(&mut vm, false);
    assert_eq!(get(&mut vm, owned, "MenuState").as_byte(), 4);
    assert_eq!(get(&mut vm, details, "SelectedCardSlot").as_int(), 0, "disabled active control cannot click");
    gui::mouse_move(&mut vm, 0.0, 0.0);
    assert_eq!(get(&mut vm, owned, "MenuState").as_byte(), 4);
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
