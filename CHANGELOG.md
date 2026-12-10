# Changelog

## [0.12.2] - 2026-12-10

- chore(release): prepare 0.12.2 (3d78ef5)
- feat(ui): add CPUI i18n with English and Chinese (c2f8daf)
- chore(deps): update cpui to 0.2.0 (05df2ef)


## [0.12.1] - 2026-12-07

- chore(release): prepare 0.12.1 (382c0b3)
- feat(ui): add compact card and list library views (d20614c)
- style(ui): replace editor descriptions with compact tooltips (75f0d0e)
- fix(ui): center settings rows and controls (8a32897)
- feat(ui): align management and game settings with the winc settings style (f35b150)
- style(ui): simplify the card-size slider (487abfb)
- feat(storage): move the library to SQLite with UUID profiles (75f8b0c)
- feat(ui): refine library sizing and game actions (2113868)
- feat(library): adopt Playnite-style covers and extract EXE icons (026c3b4)


## [0.12.0] - 2026-12-06

- docs: prepare the 0.12.0 release (db3bd3c)
- style(ui): remove the top-bar wordmark (2b5507c)
- refactor(ui): align the desktop with the winc design study (5c5f656)
- feat(ui): add app-drawn window chrome and drop legacy settings (909d909)
- test: make the remaining gate evidence deterministic (37fb399)
- fix: finish the pass-2 gate blockers (49d4da1)
- test: cover the Wine-prefix deletion fence (b658235)
- fix: close the pass-2 gate gaps (08ccd6b)
- feat(ui): add card launch-log access and document layout sources (03a1d01)
- refactor(ui): split shell, dialogs, and launch feedback (96394c3)
- feat(ui): restore Wine tools on the components page (0f8024b)
- feat(ui): add Bottles-style library and management pages (6a6442b)
- docs: mark the CPUI desktop as a preview (4c736de)
- feat(ui): replace GPUI with CPUI and remove legacy crates (78cd8ad)
- docs(roadmap): record gate A progress (2ffb701)
- test(plugin): serialize fixture spawns to avoid ETXTBSY (2025c52)
- docs: track the reliability and structure roadmap (b42edc9)
- docs: plan named Wine prefix lifecycle (e226ffa)
- feat(launch): report observed startup outcomes and guard active profiles (6f2392c)


## [0.11.1] - 2026-12-02

- chore(release): prepare 0.11.1 with gpui-kit 0.12 (d84c4a2)
- docs: shorten the README to setup and essentials (1a50a52)
- fix(ci): install Fontconfig headers for release builds (ba5ad50)


## [0.11.0] - 2026-12-02

- fix(release): read inherited workspace version (61b825a)
- feat: improve scan editing, launch feedback, and notifications (be57217)
- feat: complete game library and plugin workspace improvements (85edda5)
- feat(profiles): manage preserved profiles after game removal (776a7a9)
- fix(log): compact and align diagnostic records (8c74f2f)
- style(ui): simplify the button radius fallback (1201333)
- fix(ui): use style-specific button radii (167749d)
- docs(ui): clarify shared surfaces and switch fallback colors (9f192cc)
- docs: document entry pickers, cover discovery, and the Wine roadmap (f4c2ae0)
- fix(ui): name the scan depth callback type (26462ec)
- fix(ui): differentiate control styles and switch contrast (bb6113f)
- feat(scan): discover NW.js package icons and fallback covers (32fa82d)
- feat(ui): use a bounded stepper for scan depth (f2ef673)
- fix(editor): preserve selected files when adding a game (cf5272b)
- docs: describe the workspace boundaries and desktop usage (a8e828a)
- feat(cli): rebuild the binary on the application API (4094f83)
- feat(ui): rebuild the desktop with a reusable component library (a9ca2ff)
- feat(api): add typed application service and library storage (2fe6fcc)
- feat(plugin): add runner and shared runtime plugins (e1f5c97)
- feat(core): add domain, configuration, logging, and sandbox crates (75e186f)


## [0.10.4] - 2026-10-20

- chore(release): 0.10.4 (5a180c7)
- fix(desktop): refresh Bottles when opening game settings (8122ebd)
- fix(bottles): read bottle catalog from disk (158d02c)
- chore(deps): update iced-shadcn-v2 and add serde_yaml (0c5d49a)
- fix: fix window border style (23a14f2)


## [0.10.3] - 2026-09-05

- chore(release): 0.10.3 (41fa63d)
- fix(desktop): decouple startup from Bottles discovery (f2061e7)


## [0.10.2] - 2026-08-19

- chore(release): 0.10.2 (c0c4391)
- feat(core): enhance NW.js package resolution and icon extraction (a4d629e)


## [0.10.1] - 2026-08-17

- chore(release): 0.10.1 (7de6eba)
- fix(core): stop overriding HOME for Bottles CLI launches (164f5bc)
- ci: remove .github/workflows/ci.yml (ab869cc)
- feat(desktop): remember window size between launches (db2016a)
- ci: split quality checks from release workflow (c9e70a6)


## [0.10.0] - 2026-08-16

- feat: complete 0.10 migration (8de3e93)
- feat: add launch feedback and download progress (77ab367)
- feat: complete initial iced migration (80fc7f9)
- feat(desktop): port runtime and engine management (1bce662)
- feat(desktop): port game settings and runner controls (fda380b)
- feat(desktop): port import and scan dialogs (c126df0)
- feat(desktop): port game library and launch flow (eb564a0)
- feat(desktop): add native platform adapters (8898e63)
- feat(desktop): add iced shell and window frame (8651de0)
- feat(core): compose compatible application services (127b9f6)
- feat(core): add typed runtime operations (9fe9841)
- feat(core): port game launcher strategies (4d98721)
- feat(core): add game library import and scan services (4dabd8d)
- feat(core): port compatible profiles and cover extraction (77488e7)
- feat(core): port engine toml registry and detection (1a69d59)
- feat(core): preserve v0.9 database and profile data (b0f024f)
- feat(core): add compatible paths and domain models (63f7d74)
- feat(workspace): initialize iced application crates (10163c0)

