//! Verifies the retail-test fixture without requiring any retail game files.
mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use common::{TempDir, TestGame};

fn source_install() -> TempDir {
    let source = TempDir::new();
    for name in ["System", "Maps", "Save", "logs", "hp3-cache"] {
        std::fs::create_dir(source.path().join(name)).unwrap();
    }
    for (name, data) in [
        ("System/Default.ini", "[Engine.Engine]\nLanguage=int\n"),
        ("System/User.ini", "[Engine.Input]\nW=MoveForward\n"),
        ("System/hp3-settings.ini", "[Engine.Input]\nW=PlayerCustomBinding\n"),
        ("Maps/test.unr", "immutable package bytes"),
        ("Save/Save0.usa", "player autosave"),
        ("Save/Save1.usa", "player checkpoint"),
        ("logs/game.log", "player log"),
        ("hp3-cache/player.cache", "player cache"),
        (".flipendo-language", "int"),
    ] {
        std::fs::write(source.path().join(name), data).unwrap();
    }
    source
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(path.strip_prefix(root).unwrap().to_path_buf(), std::fs::read(path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

#[test]
fn mutable_state_and_parallel_test_roots_are_independent() {
    let source = source_install();
    let before = snapshot(source.path());
    let first = TestGame::from_source(source.path());
    let second = TestGame::from_source(source.path());
    assert_ne!(first.path(), second.path(), "tests in one process need unique roots");
    assert_eq!(first.packages().root(), first.path());
    assert_eq!(first.config().system, first.path().join("System"));
    assert_eq!(first.config().get("Engine.Input", "W"), Some("MoveForward"), "ignore live settings overrides");
    assert_eq!(std::fs::read(first.path().join("Maps/test.unr")).unwrap(), b"immutable package bytes");

    for dir in ["Save", "logs", "hp3-cache", "System"] {
        assert!(!std::fs::symlink_metadata(first.path().join(dir)).unwrap().file_type().is_symlink());
    }
    for dir in ["Save", "logs", "hp3-cache"] {
        assert_eq!(std::fs::read_dir(first.path().join(dir)).unwrap().count(), 0, "do not inherit player {dir}");
        std::fs::write(first.path().join(dir).join("test-output"), b"test bytes").unwrap();
        assert_eq!(std::fs::read_dir(second.path().join(dir)).unwrap().count(), 0);
    }
    first.config().set_setting("Engine.Input", "W", "TestBinding");
    std::fs::write(first.path().join("System/User.ini"), b"changed during a test").unwrap();
    std::fs::write(first.path().join(".flipendo-language"), b"rus").unwrap();
    assert_eq!(second.config().get("Engine.Input", "W"), Some("MoveForward"));
    assert_eq!(snapshot(source.path()), before);

    let first_path = first.path().to_path_buf();
    drop(first);
    assert!(!first_path.exists());
    assert!(second.path().exists());
    drop(second);
    assert_eq!(snapshot(source.path()), before, "cleanup must not follow asset links");
}

#[test]
fn failed_tests_clean_up_only_their_own_directory() {
    let source = source_install();
    let before = snapshot(source.path());
    let mut scratch_path = PathBuf::new();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let game = TestGame::from_source(source.path());
        scratch_path = game.path().to_path_buf();
        std::fs::write(game.path().join("Save/Save0.usa"), b"test autosave").unwrap();
        panic!("simulate a failing gameplay assertion");
    }));
    assert!(failed.is_err());
    assert!(!scratch_path.exists());
    assert_eq!(snapshot(source.path()), before);
}
