mod common;

use glam::Vec3;
use hp3_script::{ClassDb, Value, Vm};
use hp3_world::{fire, get, input, physics, set, world};

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn second_glacius_slide_drop_stays_on_track() {
    slide_drop(false);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn falling_away_from_glacius_slide_keeps_reset_armed() {
    slide_drop(true);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn later_glacius_fall_resets_during_normal_world_ticks() {
    late_slide_fall(false);
}

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn falling_creature_cannot_erase_slide_history() {
    late_slide_fall(true);
}

fn late_slide_fall(falling_frog: bool) {
    let game = common::TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP3_Ch3Glacius").unwrap(), game.config()).unwrap();
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    input::exec(&mut vm, pc, "BypassCutscene");
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    let pawn = get(&mut vm, pc, "Pawn").as_obj().unwrap();
    // The latest log's last supported point (79s), then its airborne sample
    // (80s). All actors and the retail reset timer tick during the replay.
    let rotation = Value::Struct(vec![Value::Int(0), Value::Int(19982), Value::Int(0)].into());
    for a in [pc, pawn] {
        set(&mut vm, a, "Rotation", rotation.clone());
        set(&mut vm, a, "DesiredRotation", rotation.clone());
    }
    assert!(physics::far_move(&mut vm, pawn, Vec3::new(-1823.6791, -315.22406, 8958.162), false, false));
    hp3_world::update_physics_volume(&mut vm, pawn);
    physics::begin_frame(&mut vm);
    set(&mut vm, pawn, "Velocity", physics::value(Vec3::new(-197.99521, 519.41614, 0.0)));
    physics::step_actor(&mut vm, pawn, 1.0 / 60.0);
    let checkpoint = world(&mut vm).actors.clone().into_iter().find(|&a| {
        vm.db.names.get(vm.db.objects.get(a).name) == "TelePit6"
    }).unwrap();
    fire(&mut vm, checkpoint, "Activate", &mut [Value::Object(Some(pawn)), Value::Object(Some(pawn))]);
    assert_eq!(get(&mut vm, pc, "aActiveTelepit").as_obj(), Some(checkpoint));
    set(&mut vm, pawn, "Location", physics::value(Vec3::new(-1948.1094, 132.1074, 8868.284)));
    set(&mut vm, pawn, "Physics", Value::Byte(physics::PHYS_FALLING));
    set(&mut vm, pawn, "Velocity", physics::value(Vec3::new(4.782714, 396.53983, -322.5)));
    let camera = get(&mut vm, pc, "Camera").as_obj().unwrap();
    fire(&mut vm, camera, "InitTarget", &mut [Value::Object(Some(pawn)), Value::Float(0.0)]);
    if falling_frog {
        let frog_class = hp3_world::find_object(&mut vm, "HGame.ChocolateFrog").unwrap();
        let frog = hp3_world::natives::spawn(&mut vm, Some(pawn), &[
            Value::Object(Some(frog_class)), Value::Object(None), Value::Empty,
            physics::value(Vec3::new(1030.0, -4200.0, 10600.0)),
        ]).unwrap().as_obj().unwrap();
        assert!(!vm.db.objects.get(frog).deleted);
        set(&mut vm, frog, "Physics", Value::Byte(physics::PHYS_FALLING));
    } else {
        // These are the route's actual pickup spawners, triggered just before
        // the failed fall in the player's log. Their falling pickups used to
        // erase the hero's height on every world tick.
        for a in world(&mut vm).actors.clone() {
            let tag = get(&mut vm, a, "Tag").as_name();
            if vm.db.names.get(tag).starts_with("RmF_SlideSpawn_") {
                fire(&mut vm, a, "Trigger", &mut [Value::Object(Some(pawn)), Value::Object(Some(pawn))]);
            }
        }
    }
    let mut reset_started = false;
    for _ in 0..180 {
        hp3_world::tick(&mut vm, 1.0 / 60.0);
        let at = physics::vec(&get(&mut vm, pawn, "Location"));
        if !reset_started && get(&mut vm, checkpoint, "bFading").as_bool() {
            assert!(at.z > 6000.0, "reset must start before reaching the bottom geometry: {at}");
            reset_started = true;
        }
        if reset_started && at.distance(Vec3::new(3686.0, -4518.18, 11014.53)) < 64.0 { return; }
    }
    panic!("the later slide fall did not return to the salamander-room checkpoint (reset started: {reset_started})");
}

fn slide_drop(leave_track: bool) {
    let game = common::TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP3_Ch3Glacius").unwrap(), game.config()).unwrap();
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    input::exec(&mut vm, pc, "BypassCutscene");
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    let pawn = get(&mut vm, pc, "Pawn").as_obj().expect("Harry after intro scene");
    // Recorded position just before the second slide's drop. Step the pawn's
    // native physics separately so camera steering does not alter the replay.
    let rotation = Value::Struct(vec![Value::Int(0), Value::Int(32768), Value::Int(0)].into());
    for a in [pc, pawn] {
        set(&mut vm, a, "Rotation", rotation.clone());
        set(&mut vm, a, "DesiredRotation", rotation.clone());
    }
    set(&mut vm, pawn, "Velocity", physics::value(Vec3::new(-600.0, 0.0, 0.0)));
    assert!(physics::far_move(&mut vm, pawn, Vec3::new(1614.0, -4555.0, 11050.0), false, false));
    hp3_world::update_physics_volume(&mut vm, pawn);
    let camera = get(&mut vm, pc, "Camera").as_obj().unwrap();
    fire(&mut vm, camera, "InitTarget", &mut [Value::Object(Some(pawn)), Value::Float(0.0)]);
    physics::begin_frame(&mut vm);
    physics::step_actor(&mut vm, pawn, 1.0 / 60.0);
    assert!(get(&mut vm, pawn, "bIsSliding").as_bool());
    let start = if leave_track { Vec3::new(1030.0, -4200.0, 10600.0) }
        else { Vec3::new(1030.2375, -4559.8926, 11037.74) };
    set(&mut vm, pawn, "Location", physics::value(start));
    set(&mut vm, pawn, "Physics", Value::Byte(physics::PHYS_FALLING));
    set(&mut vm, pawn, "Velocity", physics::value(Vec3::new(-582.9053, -3.3105466, -442.49997)));
    let mut landed_after_drop = false;
    let level = world(&mut vm).level_info.unwrap();
    let now = get(&mut vm, level, "TimeSeconds").as_float();
    for frame in 0..90 {
        set(&mut vm, level, "TimeSeconds", Value::Float(now + (frame + 1) as f32 / 60.0));
        physics::begin_frame(&mut vm);
        physics::step_actor(&mut vm, pawn, 1.0 / 60.0);
        let at = physics::vec(&get(&mut vm, pawn, "Location"));
        let off = get(&mut vm, pc, "bFlewOffTrack").as_bool();
        if leave_track {
            assert_eq!(get(&mut vm, pawn, "Physics").as_byte(), physics::PHYS_FALLING, "off-track replay must stay airborne at {at}");
            assert!(off, "an actual fall must keep its off-track reset armed at {at}");
            continue;
        }
        if at.z < 10700.0 && get(&mut vm, pawn, "Physics").as_byte() == physics::PHYS_WALKING {
            landed_after_drop = true;
            assert!(!off, "normal slide landing must cancel the off-track reset at {at}");
        }
    }
    if !leave_track { assert!(landed_after_drop, "must traverse the drop on the second slide"); }
    // Let the retail controller's timeout run with a real checkpoint assigned.
    // The airborne case must start a reset; the successful landing must not.
    let telepit_class = vm.db.find("TelePit").unwrap();
    let checkpoint = world(&mut vm).actors.clone().into_iter().find(|&a| {
        vm.db.objects.get(a).class.is_some_and(|c| vm.is_child_of(c, telepit_class))
    }).unwrap();
    assert!(!get(&mut vm, checkpoint, "bFading").as_bool());
    set(&mut vm, pc, "aActiveTelepit", Value::Object(Some(checkpoint)));
    fire(&mut vm, pc, "PlayerTick", &mut [Value::Float(1.0 / 60.0)]);
    assert_eq!(get(&mut vm, checkpoint, "bFading").as_bool(), leave_track,
        "only an actual off-track fall should start the checkpoint fade");
}
