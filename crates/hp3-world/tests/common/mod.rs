//! Disposable retail-game roots. Both PackageSet and Config must use this root:
//! saves use PackageSet::root(), independently of Config::system.

#![allow(dead_code)] // Integration test binaries use different parts of this helper.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("hp3-test-{}-{stamp}-{id}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create test directory {}: {e}", path.display()),
            }
        }
    }

    pub fn path(&self) -> &Path { &self.0 }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // remove_dir_all does not follow the asset symlinks.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct TestGame {
    dir: TempDir,
}

impl TestGame {
    pub fn from_env() -> Self {
        let source = std::env::var_os("HP3_TEST_ROOT").expect("set HP3_TEST_ROOT to the retail asset source");
        Self::from_source(Path::new(&source))
    }

    pub fn from_source(source: &Path) -> Self {
        let source = source.canonicalize().expect("retail asset source must exist");
        let game = Self { dir: TempDir::new() };
        let system = game.path().join("System");
        std::fs::create_dir(&system).unwrap();
        // Mutable directories are always new real directories, even if the
        // source install has symlinks here. Never import the player's saves.
        for name in ["Save", "logs", "hp3-cache"] {
            std::fs::create_dir(game.path().join(name)).unwrap();
        }
        let source_system = ["System", "system"].iter().map(|name| source.join(name))
            .find(|path| path.is_dir()).expect("retail source needs System or system");
        copy_system(&source_system, &system).unwrap();
        for entry in std::fs::read_dir(&source).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            let text = name.to_string_lossy();
            if entry.path().is_dir() && matches!(text.to_ascii_lowercase().as_str(),
                "maps" | "textures" | "staticmeshes" | "animations" | "sounds" | "music" | "movies")
            {
                share_assets(&entry.path(), &game.path().join(&name)).unwrap();
            } else if matches!(text.as_ref(), ".flipendo-language" | ".flipendo-voice-language") {
                std::fs::copy(entry.path(), game.path().join(&name)).unwrap();
            }
        }
        game
    }

    pub fn path(&self) -> &Path { self.dir.path() }

    pub fn config(&self) -> hp3_core::Config { hp3_core::Config::load(self.path()) }

    pub fn packages(&self) -> hp3_package::PackageSet {
        hp3_package::PackageSet::open(self.path()).expect("open disposable game root")
    }
}

fn copy_system(source: &Path, target: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let dest = target.join(&name);
        if entry.path().is_dir() {
            // Localization and cutscene files can be in subdirectories too.
            std::fs::create_dir(&dest)?;
            copy_system(&entry.path(), &dest)?;
        } else if !name.to_string_lossy().eq_ignore_ascii_case("hp3-settings.ini") {
            // Start from the shipped configuration. Copy even symlinked files,
            // so no System write reaches source or imports live overrides.
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn share_assets(source: &Path, target: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

// Windows symlinks can require privileges. Use independent copies there.
#[cfg(not(unix))]
fn share_assets(source: &Path, target: &Path) -> io::Result<()> {
    std::fs::create_dir(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let dest = target.join(entry.file_name());
        if entry.path().is_dir() {
            share_assets(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}
