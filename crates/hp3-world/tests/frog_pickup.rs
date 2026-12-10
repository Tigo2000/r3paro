//! HP3_TEST_ROOT=/path/to/game cargo test --release -p hp3-world --test frog_pickup -- --ignored
mod common;

use glam::Vec3;
use hp3_script::{ClassDb, ObjId, Value, Vm};
use hp3_world::{collision::Collision, get, input, physics, set, world};

fn with_arena(check: impl FnOnce(&mut Vm<'_>, ObjId, Vec3)) {
    let game = common::TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP3_Adv1Express").unwrap(), game.config()).unwrap();
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    input::exec(&mut vm, pc, "BypassCutscene");
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pawn = get(&mut vm, pc, "Pawn").as_obj().unwrap();

    // Keep the retail player/controller/pickup scripts, but use a flat floor
    // away from the level's other actors so scenery cannot mask a false step.
    let start = Vec3::new(100_000.0, 100_000.0, get(&mut vm, pawn, "CollisionHeight").as_float() + 0.5);
    let mut collision = Collision::new(None);
    let corners = [
        Vec3::new(start.x - 1000.0, start.y - 1000.0, 0.0),
        Vec3::new(start.x + 1000.0, start.y - 1000.0, 0.0),
        Vec3::new(start.x + 1000.0, start.y + 1000.0, 0.0),
        Vec3::new(start.x - 1000.0, start.y + 1000.0, 0.0),
    ];
    collision.add_triangle([corners[0], corners[1], corners[2]], None);
    collision.add_triangle([corners[0], corners[2], corners[3]], None);
    world(&mut vm).collision = collision;
    reset_pawn(&mut vm, pawn, start);
    check(&mut vm, pawn, start);
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}

fn reset_pawn(vm: &mut Vm<'_>, pawn: ObjId, start: Vec3) {
    set(vm, pawn, "Location", physics::value(start));
    set(vm, pawn, "Base", Value::Object(None));
    set(vm, pawn, "Physics", Value::Byte(physics::PHYS_WALKING));
    set(vm, pawn, "Velocity", physics::value(Vec3::X * 200.0));
    set(vm, pawn, "Acceleration", physics::value(Vec3::X * 500.0));
    set(vm, pawn, "SavedPrePivot", physics::value(Vec3::ZERO));
    set(vm, pawn, "Health", Value::Int(25));
}

fn frog_at(vm: &mut Vm<'_>, pawn: ObjId, at: Vec3) -> ObjId {
    let class = hp3_world::find_object(vm, "HGame.ChocolateFrog").unwrap();
    let frog = hp3_world::natives::spawn(vm, Some(pawn), &[
        Value::Object(Some(class)), Value::Object(None), Value::Empty, physics::value(at),
    ]).unwrap().as_obj().expect("spawn a retail Chocolate Frog");
    assert!(!vm.db.objects.get(frog).deleted, "frog must be alive before the move");
    frog
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn collected_frog_does_not_change_walking_step() {
    with_arena(|vm, pawn, start| {
        physics::begin_frame(vm);
        physics::step_actor(vm, pawn, 1.0 / 60.0);
        let unobstructed = physics::vec(&get(vm, pawn, "Location"));
        let offset = physics::vec(&get(vm, pawn, "SavedPrePivot"));
        reset_pawn(vm, pawn, start);
        let radius = get(vm, pawn, "CollisionRadius").as_float();
        let frog = frog_at(vm, pawn, Vec3::new(start.x + radius + 20.0 + 0.75, start.y, 10.5));
        physics::begin_frame(vm);
        physics::step_actor(vm, pawn, 1.0 / 60.0);
        assert!(vm.db.objects.get(frog).deleted, "walking into a frog must collect it");
        assert!(get(vm, pawn, "Health").as_int() > 25, "pickup must still restore health");
        let after = physics::vec(&get(vm, pawn, "Location"));
        assert!((after - unobstructed).length() < 0.1, "pickup changed the walking step: {after} vs {unobstructed}");
        assert!((physics::vec(&get(vm, pawn, "SavedPrePivot")) - offset).length() < 0.1, "pickup must not introduce a stair animation offset");
        assert_eq!(get(vm, pawn, "Physics").as_byte(), physics::PHYS_WALKING);
        assert_ne!(get(vm, pawn, "Base").as_obj(), Some(frog), "a collected frog cannot be a floor");
    });
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn pickup_sweep_continues_to_the_next_real_obstacle() {
    with_arena(|vm, pawn, start| {
        let frog = frog_at(vm, pawn, Vec3::new(start.x + 60.0, start.y, 10.5));
        physics::begin_frame(vm);
        let delta = Vec3::X * 100.0;
        let hit = physics::move_actor(vm, pawn, delta);
        assert!(vm.db.objects.get(frog).deleted);
        assert!(hit.is_none(), "a collected frog is no longer a blocking hit: {hit:?}");
        assert!((physics::vec(&get(vm, pawn, "Location")) - start - delta).length() < 0.1, "finish the move after collecting the frog");

        reset_pawn(vm, pawn, start);
        let first = frog_at(vm, pawn, Vec3::new(start.x + 60.0, start.y, 10.5));
        let second = frog_at(vm, pawn, Vec3::new(start.x + 110.0, start.y, 10.5));
        let wall = start.x + 170.0;
        let a = Vec3::new(wall, start.y - 100.0, 0.0);
        let b = Vec3::new(wall, start.y - 100.0, 200.0);
        let c = Vec3::new(wall, start.y + 100.0, 200.0);
        let d = Vec3::new(wall, start.y + 100.0, 0.0);
        world(vm).collision.add_triangle([a, b, c], None);
        world(vm).collision.add_triangle([a, c, d], None);
        physics::begin_frame(vm);
        let delta = Vec3::X * 250.0;
        let extent = Vec3::new(get(vm, pawn, "CollisionRadius").as_float(), get(vm, pawn, "CollisionRadius").as_float(), get(vm, pawn, "CollisionHeight").as_float());
        let expected = world(vm).collision.trace_static(start, start + delta, extent).unwrap();
        let hit = physics::move_actor(vm, pawn, delta).expect("the wall behind the frogs must still block");
        assert!(vm.db.objects.get(first).deleted && vm.db.objects.get(second).deleted);
        assert_eq!(hit.actor, None, "report the wall, not a collected frog");
        assert!((hit.time - expected.time).abs() < 0.001, "hit time must cover the original move: {} vs {}", hit.time, expected.time);
        assert!((physics::vec(&get(vm, pawn, "Location")) - expected.location).length() < 0.1);
    });
}
