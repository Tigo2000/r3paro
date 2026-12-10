mod common;

use glam::Vec3;
use hp3_script::{ClassDb, Value, Vm};
use hp3_world::{fire, get, input, physics, set, world};

fn enter_course(jump: bool, ron_nearby: bool) {
    let game = common::TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP3_GroundsHub").unwrap(), game.config()).unwrap();
    let game_info = world(&mut vm).game.unwrap();
    set(&mut vm, game_info, "CurrentGameState", Value::Str("GState060".into()));
    for a in world(&mut vm).actors.clone() {
        fire(&mut vm, a, "FilterForCurrentGameState", &mut []);
        fire(&mut vm, a, "PostPersistentDataRestored", &mut []);
    }
    assert_eq!(hp3_world::current_game_state(&mut vm).as_deref(), Some("GState060"));
    for _ in 0..180 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let mut positions = vec![
        ("Hermione1", Vec3::new(-1790.0, 850.0, 612.8)),
        ("harry1", Vec3::new(-1860.0, 850.0, 612.8)),
    ];
    // Leaving Ron at the hub's start exercises several intermediate waypoints.
    // Before the fix he repeatedly reaches the first one and never advances.
    if ron_nearby { positions.insert(0, ("Ron1", Vec3::new(-1910.0, 850.0, 612.8))); }
    for (name, at) in positions {
        let a = world(&mut vm).actors.clone().into_iter().find(|&a| vm.db.names.get(vm.db.objects.get(a).name) == name).unwrap();
        assert!(physics::far_move(&mut vm, a, at, false, false));
    }
    let pc = world(&mut vm).player.unwrap();
    let pawn = get(&mut vm, pc, "Pawn").as_obj().unwrap();
    let rotation = Value::Struct(vec![Value::Int(0), Value::Int(16384), Value::Int(0)].into());
    for a in [pc, pawn] {
        set(&mut vm, a, "Rotation", rotation.clone());
        set(&mut vm, a, "DesiredRotation", rotation.clone());
    }
    world(&mut vm).input.key_down("W");
    let mut airborne_at_entry = false;
    let mut entered = false;
    for frame in 0..180 {
        if jump && frame == 15 { input::exec(&mut vm, pc, "Jump"); }
        let airborne = get(&mut vm, pawn, "Physics").as_byte() == physics::PHYS_FALLING;
        hp3_world::tick(&mut vm, 1.0 / 60.0);
        if get(&mut vm, pawn, "Controller").as_obj() != Some(pc) {
            entered = true;
            airborne_at_entry = airborne;
            break;
        }
    }
    world(&mut vm).input.key_up("W");
    assert!(entered, "walking through the entrance must start its scene");
    if jump { assert!(airborne_at_entry, "the entrance must be crossed while airborne"); }
    for _ in 0..6000 {
        hp3_world::tick(&mut vm, 1.0 / 60.0);
        if let Some(url) = hp3_world::take_travel(&mut vm) {
            assert!(url.to_ascii_lowercase().starts_with("hp3_comc"), "{url}");
            let loaded = hp3_world::travel(&mut vm, &url).expect("load the course after the entrance scene");
            assert!(loaded.name.eq_ignore_ascii_case("HP3_COMC"));
            return;
        }
    }
    for l in &vm.log { if l.contains("CHANGELEVEL_COMC") { eprintln!("{l}"); } }
    panic!("Buckbeak entrance never requested travel");
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn walking_into_buckbeak_course_loads_map() { enter_course(false, true); }

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn jumping_into_buckbeak_course_loads_map() { enter_course(true, true); }

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn buckbeak_entrance_with_distant_companion_advances_route() { enter_course(true, false); }
