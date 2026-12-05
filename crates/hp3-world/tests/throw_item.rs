//! HP3_TEST_ROOT=/path/to/game cargo test -p hp3-world --test throw_item -- --ignored
mod common;

use hp3_script::{ClassDb, Value, Vm};
use hp3_world::{fire, get, input, set, world};

#[test]
#[ignore = "requires HP3_TEST_ROOT pointing to retail data"]
fn frozen_throw_animation_finishes_and_restores_walking() {
    let game = common::TestGame::from_env();
    let packages = game.packages();
    let mut db = ClassDb::new(&packages);
    db.load_all_classes();
    let mut vm = Vm::new(db);
    hp3_world::load(&mut vm, &packages.get("HP3_Ch1CarpeRetractum").unwrap(), game.config()).unwrap();
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    input::exec(&mut vm, pc, "BypassCutscene");
    for _ in 0..3600 {
        hp3_world::tick(&mut vm, 1.0 / 60.0);
        if world(&mut vm).player.is_some_and(|p| get(&mut vm, p, "Pawn").as_obj().is_some()) { break; }
    }
    for _ in 0..120 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let pc = world(&mut vm).player.unwrap();
    let pawn = get(&mut vm, pc, "Pawn").as_obj().unwrap();
    let class = hp3_world::find_object(&mut vm, "HGame.WizardCracker").unwrap();
    let cracker = hp3_world::natives::spawn(&mut vm, Some(pawn), &[Value::Object(Some(class))]).unwrap().as_obj().unwrap();
    // Exercise the retail throw state directly, without depending on a player
    // save or having to complete the Imp tutorial first.
    set(&mut vm, pawn, "aHolding", Value::Object(Some(cracker)));
    assert_eq!(get(&mut vm, pawn, "aHolding").as_obj(), Some(cracker));
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
    let throw = vm.db.names.intern("stateThrowItem");
    vm.goto_state(pawn, throw, hp3_script::Name::NONE).unwrap();
    let state = |vm: &Vm<'_>| vm.state_of(pawn).map(|s| vm.db.names.get(vm.db.get(s).name).to_string()).unwrap_or_default();
    assert!(state(&vm).eq_ignore_ascii_case("stateThrowItem"), "throw must start, got {}", state(&vm));
    for frame in 0..240 {
        hp3_world::tick(&mut vm, 1.0 / 60.0);
        if frame == 20 {
            // HPCharacter.blendOutCast freezes both cast channels. One of them
            // is also the throw channel, whose FinishAnim must then stop waiting.
            assert!(matches!(vm.latent.get(&pawn), Some(hp3_script::vm::Latent::Other("anim"))), "throw must be waiting for its animation");
            fire(&mut vm, pawn, "blendOutCast", &mut [Value::Float(0.3)]);
            assert!(!fire(&mut vm, pawn, "IsAnimating", &mut [Value::Int(12)]).as_bool(), "a frozen throw channel is no longer animating");
        }
    }
    assert!(!state(&vm).eq_ignore_ascii_case("stateThrowItem"), "throw never completed");
    assert!(get(&mut vm, pawn, "GroundSpeed").as_float() > 0.0, "walking speed must recover");
    let before = hp3_world::physics::vec(&get(&mut vm, pawn, "Location"));
    world(&mut vm).input.key_down("W");
    for _ in 0..30 { hp3_world::tick(&mut vm, 1.0 / 60.0); }
    let after = hp3_world::physics::vec(&get(&mut vm, pawn, "Location"));
    assert!((after - before).truncate().length() > 10.0, "walking must work after throwing");
    assert!(world(&mut vm).errors.is_empty(), "{:?}", world(&mut vm).errors);
}
