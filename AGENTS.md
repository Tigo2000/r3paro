# Protect the player's installation

Treat every supplied retail game directory (`HP3_TEST_ROOT`, `HP3_DIR`, or a
launcher argument) as a source of assets. Tests and diagnostic gameplay runs must
never write to its saves, settings, logs, caches, or language preferences.

Loading and ticking a level can autosave immediately. Skipping a cutscene,
triggering an event, opening a menu, or travelling to another map can also write
state. A headless run is not inherently read-only.

## Retail integration tests

- Use `crates/hp3-world/tests/common::TestGame::from_env()` for world tests.
  `HP3_TEST_ROOT` identifies the asset source; `game.path()` is the disposable
  runtime installation. Use `game.packages()` and `game.config()` together.
- **Both roots must be isolated.** `save::save_dir()` uses `PackageSet::root()`;
  settings use `Config::system`. A temporary Config with a live PackageSet can
  overwrite the player's autosave and chapter checkpoint.
- Keep `Save`, `System`, `logs`, `hp3-cache`, and root preferences private to
  each test. Never symlink or hardlink mutable state to the source install.
  Only known immutable asset directories may be shared for reading.
- Allocate a unique directory per test, including tests in the same process,
  and clean it up on success and panic. Never clean up the source installation.
- Test actual persistence paths: the fixture tests cover independent saves,
  settings, logs, caches, concurrent roots, and panic cleanup. The gameplay input
  test verifies the retail level's real autosaves land in scratch.

Run the isolation tests without retail data:

```sh
cargo test --locked --release -p hp3-world --test test_isolation
```

Run the retail menu tests using their isolated fixtures:

```sh
HP3_TEST_ROOT=/absolute/path/to/retail-data cargo test --locked --release \
  -p hp3-world --test menu_input --test menu_exit --test menu_video -- --ignored
```

## Manual diagnostics

Before running `hp3-run level`, `hp3-run levels`, the desktop game, or anything
that executes gameplay against retail data, create a disposable game root using
the same layout. Pass that root as the command's game-folder argument. Copy any
save needed for reproduction into the disposable `Save` directory. Backups and
special test slot numbers do not replace isolation: the scripts can still save
to slots 0 and 1 without an explicit save command.

Do not restore, replace, delete, or recreate the player's saves during debugging
unless the user explicitly requests that change.
