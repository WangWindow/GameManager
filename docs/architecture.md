# Architecture

GameManager is a Rust workspace with a thin binary, a UI crate, an application
service, and small domain crates. The desktop UI and the CLI share one typed
message API; neither calls storage, scanning, or process launch directly.

## Crate graph

```text
gamemanager (binary and CLI)
├── gamemanager-ui
│   ├── gamemanager-api
│   └── cpui
└── gamemanager-app
    ├── gamemanager-api
    ├── gamemanager-config
    ├── gamemanager-plugin
    │   ├── gamemanager-plugin-nwjs
    │   ├── gamemanager-plugin-umu → gamemanager-plugin-python
    │   ├── gamemanager-plugin-python
    │   └── gamemanager-plugin-utils (also used by all three plugins)
    └── gamemanager-sandbox
```

```text
gamemanager-core        domain records and runner value objects
gamemanager-log         leveled file logger and stderr mirror
gamemanager-config      paths, preferences, scan defaults, pinned runtime specs
gamemanager-sandbox     per-game profile directories and environment
gamemanager-plugin      runner trait, registry, component lifecycle dispatch
gamemanager-api         Message, Event, Context, and owned view models
gamemanager-app         Service: implements Context and owns persistence/scanning
gamemanager-ui          CPUI desktop: library, launch, and editor
gamemanager             binary: builds Service and routes CLI/UI
```

`gamemanager-ui` does not depend on `gamemanager-app`, `gamemanager-config`,
`gamemanager-plugin`, or `gamemanager-core`; it compiles against
`gamemanager-api` for application behavior. The root binary constructs the
concrete `Service`. `gamemanager-log` is a leaf used by the binary, app, config,
and plugin layers; the UI reads the active path/level through `Snapshot` and
`Preferences`.

`gamemanager-ui` uses CPUI 0.2 directly for widgets, theming, icons, dialogs,
toasts, and file dialogs. There is no project-owned UI component crate.
Interface text is installed as a CPUI Fluent translation catalog from
`crates/ui/locales/`; English is the source language and Simplified Chinese is
a complete second language.

## Message boundary

The UI-facing port is:

```rust
pub trait Context: Send + Sync {
    fn dispatch(&self, message: Message) -> Result<Event, ApiError>;
    fn dispatch_with_progress(
        &self,
        message: Message,
       progress: &mut dyn FnMut(OperationProgress),
    ) -> Result<Event, ApiError>;
    fn launch(
        &self,
        id: u64,
        on_exit: Option<LaunchExitCallback>,
    ) -> Result<LaunchReport, LaunchError>;
}
```

`Message` covers the remaining request/response operations:

```text
Snapshot
AddGame(GameDraft)
UpdateGame { id, draft }
RemoveGame { id }
ListProfiles
RemoveOrphanProfile { id }
Scan(ScanRequest)
Import(Vec<ScanSelection>)
ImportPaths(Vec<PathBuf>)
Component { component, action }
PrepareWine
PrepareWinePrefix { id }
RunWineTool { id, program }
InstallPython
RemoveWinePrefix { id }
ClearLog
SavePreferences(Preferences)
```

`Event` is the matching response vocabulary: `Snapshot`, `GameSaved`,
`GameRemoved`, `ProfilesListed`, `OrphanProfileRemoved`, `Scanned`, `Imported`,
`PathsImported`, `ComponentChanged`, `WinePrepared`,
`WinePrefixPrepared`, `WinePrefixRemoved`, `WineToolStarted`, `PythonInstalled`,
`LogCleared`, and `PreferencesSaved`.

The CPUI app drains an `mpsc` queue in `App::update`; workers send a typed
job and wake the app. The CLI runs the same application messages
synchronously. This keeps filesystem work, validation, and process
launch out of render callbacks. Runtime installation can emit byte counts for
each archive and indeterminate progress for stages such as extraction. The
desktop shows that progress by the action that initiated the operation,
including dependency downloads. The message still has one final result.

Launch has its own typed result because the initial observation and the
eventual exit of the observed process are separate. Desktop and CLI use the
same method. A clean early exit is distinct from a process still running, a
wrapper handoff, or an observation failure. A missing game entry is reported
with its path, and a recorded launch log can be opened from the failure.

Native file drops send all selected paths in one `ImportPaths` request. The
service detects direct entries and publishes the recognized subset in one
library transaction. Dropping an ordinary folder does not start a scan.

The API uses owned view models (`Snapshot`, `GameSummary`, `GameDraft`,
`ProfileSummary`, `ScanCandidate`, `ScanEntry`) so the UI never opens the
database, resolves covers, inspects component directories, or decides whether a
runner is ready.
`needs_setup` and `cover_image` are computed by the application service.
Resolving a cover may populate the rebuildable `cache/exe-icons/` directory
from a Windows executable. This does not change the library or the game.

## Data flow

```text
CPUI app ──Context──► Service::dispatch / Service::launch
                         ├── Library     (SQLite transactions)
                         ├── scan        (read-only traversal + review)
                         ├── Registry    (Runner trait per launch method)
                         ├── Sandbox     (per-game HOME/XDG/TMP)
                         └── plugin      (shared components, Proton, Wine prefixes)
                              │
                              └──result──► controller ──► view state
```

`library.db` is SQLite and holds game records and preferences. Schema changes
are applied in order from `PRAGMA user_version`; the migration list lives in
`crates/app/src/library/store.rs`. Writes use immediate transactions and reads
use a consistent read transaction. Game profile directories are named by a
UUID stored with the game, so profile paths do not reveal or reuse the
monotonic game ID. Shared runtimes are separate trees; removing a library
record never removes either.
`ListProfiles` lists associated and unlinked UUID profiles and measures
regular-file sizes without following symlinks. Normal library snapshots do not
walk profile contents. Deletion requires confirmation and rechecks that the
profile is unlinked under the library lock. Spawn and deletion also share
`profile-use.lock`. Before releasing it, GameManager records the observed
child's process identity in `.gamemanager-processes.toml` in the profile. This
protects the profile after a short-lived CLI exits without changing the
library schema. It does not track detached children or older launches that
were never recorded.
UMU games point to the default Wine prefix or a named prefix, while
HOME/XDG/temp stay per game. A snapshot
without a prefix field still selects the original default prefix. Wine
prefixes are created explicitly; launch never creates a hidden per-game
Wine tree or falls back to another prefix. Named prefixes are stored outside
the UMU installation, and UMU removal also retains the legacy default prefix.
Older per-game `profiles/<id>/wine` directories are not migrated or deleted.

## Configuration

- `crates/config/scan.toml` — built-in scan depth and exclusion expressions.
- `crates/config/components.toml` — pinned NW.js/UMU/Python definitions.
- `$XDG_DATA_HOME/io.choco.gamemanager/library.db` — SQLite games and preferences.
- `$XDG_DATA_HOME/io.choco.gamemanager/library.toml.migrated` — the previous
  file kept after a successful one-time import.
- `$XDG_DATA_HOME/io.choco.gamemanager/profiles/<uuid>/` — per-game HOME/XDG.
  Temporary files live in a short `gamemanager-<prefix>` directory below
  `$XDG_RUNTIME_DIR` (or `/tmp`) so Chromium's Unix socket stays valid.
- `$XDG_DATA_HOME/io.choco.gamemanager/runtimes/umu/wine/` — default Wine prefix.
- `$XDG_DATA_HOME/io.choco.gamemanager/wine-prefixes/<id>/` — named Wine prefixes.
- `$XDG_DATA_HOME/io.choco.gamemanager/runtimes/` — shared components.
- `$XDG_DATA_HOME/io.choco.gamemanager/logs/gamemanager.log` — diagnostics.
  `GAMEMANAGER_LOG` overrides the level, `GAMEMANAGER_LOG_STDERR=1` mirrors it.

Preferences are stored as JSON in the database and include runner-output
logging, library sort and view, scan defaults, log level, and the app-drawn
title bar choice. Missing fields use defaults. Obsolete `card_width` and
older theme/style/view keys are ignored without a database schema change.

The first open of an empty database imports a legacy 0.12 `library.toml`.
Every game and unlinked numeric profile directory receives a stable UUIDv5
derived from its old numeric name, so an interrupted migration can be retried
safely. The old file is renamed to `library.toml.migrated` after the database
transaction commits. Unsafe active profile paths abort the import rather than
silently redirecting saves. Close running games before the first upgraded
start; directory renames are not coordinated with already-open game processes.

## Extending runners

A launch method implements `gamemanager_plugin::Runner`:

```rust
pub trait Runner: Send + Sync {
    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command>;
    fn hands_off(&self) -> bool;
}
```

The built-in implementations cover Native, NW.js, UMU, and External. The
`Registry` selects one by `game.target.kind()`, applies arguments and profile
environment once, and observes the spawned process briefly for startup
failures. It reaps processes that outlive that check in the background.
With launch logging enabled, child output and manager diagnostics append to
the game's `profiles/<uuid>/launch.log`. The desktop can subscribe to that
launch's exit status without blocking other actions after the initial check.
This observes the process GameManager starts, not any detached game or its
window.

A new built-in runner needs a `RunnerKind` variant, a target shape in `core`,
and a registry entry. The UI may need a label or icon, but does not own the
runner's launch logic.

### Plugin boundaries

Keep plugin registration and component lifecycle in the host. Each built-in
plugin owns its runtime-specific implementation:

| Crate | Responsibility |
| --- | --- |
| `gamemanager-plugin` | Registers built-ins, routes component actions, and owns the lock and launch lifecycle boundaries. |
| `gamemanager-plugin-nwjs` | Installs NW.js and prepares package or HTML launches. |
| `gamemanager-plugin-umu` | Installs UMU, manages Proton and Wine prefixes, and prepares Windows launches. |
| `gamemanager-plugin-python` | Provides the managed interpreter used by UMU; it is not a game runner. |
| `gamemanager-plugin-utils` | Reusable bounded downloads, archive extraction, and rollback-safe filesystem publication. |

The host depends on the built-in implementations, not the other way around.
UMU uses Python through its readiness and installation functions. Shared
utilities do not depend on the registry, individual plugins, or application
storage. Register built-ins in the host; keep runtime-specific update and
removal rules with the owning plugin. For example, replacing NW.js and removing
the UMU launcher have different rules for what must be preserved. Component
changes share one runtime lock; when UMU installs Python it uses the
already-locked entry point rather than acquiring that lock again.
These crates are workspace interfaces, not a versioned third-party SDK.

Keep `gamemanager-api` as the CLI/desktop message boundary. `gamemanager-core`
already exposes the domain types, and `gamemanager-sandbox` already exposes
launch context and profile operations. Do not add `core-api` or `sandbox-api`
crates that only re-export them. Extract a `plugin-api` when there is a
concrete consumer of a host-independent runner or runtime provider contract.
The built-in `RunnerKind` and `LaunchTarget` enums are closed; a third-party
runner would also need an extensible target representation and a registration
contract. The current split does not introduce dynamic plugin loading or
change persisted targets, runtime locations, or Wine prefixes.

## UI structure

The desktop is a CPUI app. It draws its own title bar and window controls by
default; **Manage > Settings** can switch to the system decorations, which
takes effect after a restart. CPUI's default light/dark themes follow the
system appearance. Spacing and component structure follow
[`ui-design.md`](ui-design.md):

- one 40px top bar that doubles as the title bar, a 40px library control row,
  and a 26px status bar;
- library page with Refresh, Add game, Scan, search, sort, and a saved choice
  between fixed-size portrait cards and a compact list;
- launch results distinguish a running process, a wrapper handoff, an early
  exit, and an unconfirmed start; a failure card offers the recorded log and
  entry relocation;
- Add/Edit is one dialog over a typed draft with native file pickers; existing
  cover and Wine prefix fields are preserved;
- a scan dialog uses the desktop portal folder picker, depth, preferred runner,
  and exclusion expressions, then imports selected candidates;
- Management pages cover shared components, Wine prefixes (create, repair,
  Winecfg, run a program, delete), managed Python, profiles, maintenance
  paths/log actions, and general preferences. Each page has the same header,
  section labels, and grouped-card rows;
- the card grid and list are virtualized by rows and share cover images decoded
  and cropped on a worker thread. Cards reveal actions on hover; the list keeps
  actions visible. Remove and the launch log live in Game settings, which also
  opens the profile folder;
- the application-drawn title bar has drag, minimize, maximize/restore, and
  close controls; system decorations remain available as a preference.
  CPUI's default themes are used and there is no project-owned widget crate.
  The artwork-card library follows the Bottles layout with Playnite's
  cover-first cards and hover controls. Spacing, grouped rows and the app-drawn
  chrome follow the studies in [`ui-design.md`](ui-design.md), reimplemented
  with CPUI widgets rather than copied from those projects.

Application contract tests live in `crates/app/tests/{library,scan,service}.rs`.
Runner and component contract tests live in `crates/plugin/tests/`. Tests that
need private plugin implementation details remain unit tests under
`crates/plugin/tests/unit/`.
