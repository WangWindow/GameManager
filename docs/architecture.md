# Architecture

GameManager is a Rust workspace with a thin binary, a UI crate, an application
service, and small domain crates. The desktop UI and the CLI share one typed
message API; neither calls storage, scanning, or process launch directly.

## Crate graph

```text
gamemanager (binary and CLI)
├── gamemanager-ui
│   ├── gamemanager-api
│   ├── gamemanager-ui-kit
│   └── gamemanager-ui-components
│       ├── gamemanager-ui-kit
│       └── gamemanager-ui-theme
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
gamemanager-ui-kit      GPUI facade, embedded assets, and builder utilities
gamemanager-ui-theme    Dependency-free sRGB palettes and semantic colors
gamemanager-ui-components
                        Public controls, widget styles, and palette bindings
gamemanager-ui          GPUI Wayland shell, library views, and dialogs
gamemanager             binary: builds Service and routes CLI/UI
```

`gamemanager-ui` does not depend on `gamemanager-app`, `gamemanager-config`,
`gamemanager-plugin`, or `gamemanager-core`; it compiles against
`gamemanager-api` for application behavior. The root binary constructs the
concrete `Service`. `gamemanager-log` is a leaf used by the binary, app, config,
and plugin layers; the UI reads the active path/level through `Snapshot` and
`Preferences`. `gamemanager-ui-theme` has no dependencies. The conversion to
GPUI colors and widget-specific bindings belongs to `gamemanager-ui-components`.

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
ClearLog
SavePreferences(Preferences)
```

`Event` is the matching response vocabulary: `Snapshot`, `GameSaved`,
`GameRemoved`, `ProfilesListed`, `OrphanProfileRemoved`, `Scanned`, `Imported`,
`PathsImported`, `ComponentChanged`, `WinePrepared`,
`WinePrefixPrepared`, `WineToolStarted`, `PythonInstalled`, `LogCleared`, and
`PreferencesSaved`.

The controller in `gamemanager-ui::shell` runs each message on a background
task and posts the result back to the GPUI entity. The CLI runs the same
messages synchronously. This keeps filesystem work, validation, and process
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
`ProfileSummary`, `ScanCandidate`, `ScanEntry`) so the UI never reads
`library.toml`, resolves covers, inspects component directories, or decides
whether a runner is ready.
`needs_setup` and `cover_image` are computed by the application service.
Resolving a cover may populate the rebuildable `cache/exe-icons/` directory
from a Windows executable. This does not change the library or the game.

## Data flow

```text
GPUI view ──Context──► Service::dispatch / Service::launch
                         ├── Library     (locked TOML snapshot)
                         ├── scan        (read-only traversal + review)
                         ├── Registry    (Runner trait per launch method)
                         ├── Sandbox     (per-game HOME/XDG/TMP)
                         └── plugin      (shared components, Proton, Wine prefixes)
                              │
                              └──result──► controller ──► view state
```

`library.toml` holds game records and preferences. It is published atomically
under a lock. Game profiles and shared runtimes are separate trees;
removing a library record never removes either. Game IDs are monotonic and
never reused. `ListProfiles` lists associated and unused profiles and measures
regular-file sizes without following symlinks. Normal library snapshots do
not walk profile contents. Deletion requires confirmation and rechecks that
the profile is unlinked under the library lock. Spawn and deletion also share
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
- `$XDG_DATA_HOME/io.choco.gamemanager/library.toml` — games and preferences.
- `$XDG_DATA_HOME/io.choco.gamemanager/profiles/<id>/` — per-game HOME/XDG/temp.
- `$XDG_DATA_HOME/io.choco.gamemanager/runtimes/umu/wine/` — default Wine prefix.
- `$XDG_DATA_HOME/io.choco.gamemanager/wine-prefixes/<id>/` — named Wine prefixes.
- `$XDG_DATA_HOME/io.choco.gamemanager/runtimes/` — shared components.
- `$XDG_DATA_HOME/io.choco.gamemanager/logs/gamemanager.log` — diagnostics.
  `GAMEMANAGER_LOG` overrides the level, `GAMEMANAGER_LOG_STDERR=1` mirrors it.

`Preferences` includes appearance, runner-output logging, compact grid,
default library sort, and scan defaults. Older snapshots deserialize with
defaults for fields they do not contain.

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
the game's `profiles/<id>/launch.log`. The desktop can subscribe to that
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

The desktop is one library page:

- title bar with app identity, Scan, Add, and a direct Settings gear;
- library header with card/list toggle, density, sort, search, runner filter,
  and refresh; scan and settings use a bounded minus/value/plus depth control
  and an itemized exclusion-rule editor shared by both surfaces;
- separate file and folder pickers; the entry path determines whether NW.js
  opens a package or a standalone HTML document;
- Settings is tabbed: General, Components, Python, Profiles, and Maintenance.
  Wine prefixes are managed within the UMU component;
- one scroll region for the card grid or list rows;
- status bar with the last action and game count.

Feature work happens in dialogs: Add / Game settings, Scan, and Settings.
Component management is the Components tab inside Settings. Settings uses fixed
tabs above a scrolling content area. Each dialog owns one draft, scrolls its own
body, and keeps its footer actions visible. Closing a dialog
discards scan review state and editor drafts; saving publishes through the
same message API.

`Components` in Settings means shared runtime components (NW.js, UMU, and
Wine prefixes), not design widgets or runner plugins. The `plugin` crate holds
launch strategies; `ui-components` holds reusable controls. The two names stay
separate because the managed objects are runtimes, not installable UI plugins.

`crates/ui-kit` exposes the GPUI backend and the complete embedded icon catalog.
`crates/ui-theme` defines six semantic sRGB palettes. `crates/ui-components`
owns public controls, the Base, Fluent, and GitHub widget styles, and
the semantic bindings that apply a palette to each control. Separate
`Control style` and `Color theme` preferences can be combined at runtime.
There is no `ui-style` crate: style-specific control decisions stay with the
components they affect.

Control builders inherit both choices by default. For example,
`AppButton::rounded` and `AppButton::custom` override
one button's radius or colors, and `Card::background` overrides one card's
surface. These overrides leave the active style and theme unchanged.

The library renders compact cover cards or information-dense list rows from
the same sorted `GameSummary` data.

Control styles draw from [shadcn/ui](https://ui.shadcn.com/docs/theming),
[Fluent 2](https://fluent2.microsoft.design/), and
[GitHub Primer](https://primer.style/). Shape, density, switch geometry,
surface treatment, and native shadow differ by style even when the palette is
unchanged. Path fields pair the value with a folder action and, when editable,
a native picker.

### Control library

The [shadcn component index](https://ui.shadcn.com/docs/components) is a
coverage reference, not a requirement to reproduce the React or CSS API.
Use the native interaction model for focus, keyboard input, accessibility,
scrolling, and state. The public API is grouped by responsibility:

| Module | Purpose |
| --- | --- |
| `button`, `surface` | Actions, cards, badges, and semantic tones |
| `form_controls`, `selection`, `path` | Inputs, text areas, OTP, fields, selects, comboboxes, date pickers, checkboxes, radio groups, switches, sliders, toggles, and file paths |
| `navigation`, `overlays` | Tabs, menus, breadcrumbs, pagination, accordions, dialogs, drawers, sheets, popovers, hover cards, command palettes, and tooltips |
| `composition`, `layout` | Typography, item slots, sizing, code blocks, scrolling, and resize handles |
| `data` | Tables, lists, charts, carousels, avatars, messages, and traces |
| `feedback` | Alerts, toasts, progress, skeletons, and empty states |

Use `Configure::configure` or the builder methods to change one instance.
Call `gamemanager_ui_components::init` once at startup with a style and theme.
For app-wide customization, start with `UiTheme::new(style, theme)`, override
the desired tokens, and pass the result to `install_configuration`. Import
common controls directly from `gamemanager_ui_components`, or use its
individual modules to access their parts and builders.

Native equivalents are intentional: the desktop drawer is a bottom sheet
rather than a touch-swipe panel; the non-searchable select is a native-kit
popup rather than an HTML select. This crate does not target React, CSS, or
the separate shadcn AI Elements registry.

Application contract tests live in `crates/app/tests/{library,scan,service}.rs`.
Runner and component contract tests live in `crates/plugin/tests/`. Tests that
need private plugin implementation details remain unit tests under
`crates/plugin/tests/unit/`.
