# Roadmap

Working checklist for the reliability and structure work after 0.11.1.
On `feat/cpui`, version 0.12.0 is a CPUI desktop preview; the phases below
resume on `main` and are not a release gate for that branch.
Status values: done, next, todo, decision, blocked.

## Baseline

- done: typed launch reports; missing-entry recovery; recorded-process profile
  protection; named Wine prefix lifecycle plan (`6f2392c`, `e226ffa`).

## P0 — close out the first batch

- next A1: manually verify the desktop recovery flow on Wayland. Move a game
  entry, open recovery, choose the new entry, save, retry. Game ID, arguments,
  and profile save data must be unchanged.
- done A2: deletion is refused while a recorded process uses the profile and
  allowed after exit. UI copy says only GameManager-started processes are
  checked. Evidence: focused `tests/workflows.rs` run and static copy review.
- done A3: fixture spawns are serialized through the existing spawn hook;
  startup observation remains parallel. Default-parallel launch tests passed
  10/10 runs (`2025c52`).
- decision A4: push the local roadmap and test commits. Requires explicit user
  approval; adjust this text if the local set changes.

## Phase 2 — scan and dialogs

- todo B1: explicit scan states: no directory, ready, scanning, failed, empty,
  results.
- todo B2: a failed scan keeps path, depth, and exclusions and offers retry in
  place.
- todo B3: tie results to directory, options, and a generation. Stale results
  must not replace newer ones.
- todo B4: one close rule for footer, Escape, overlay, and title-bar close.
  Decide whether closing cancels or continues the task.
- todo B5: state clearly whether edits apply only to this scan or are saved as
  defaults; confirm a successful save visibly.
- todo B6: import selected entries only; one application-side validation and
  deduplication path; remove duplicate `ReviewRow::imports` use.
- todo B7: unify singular/plural and units (KB vs KiB); use shared sort labels.

Acceptance: a failed scan is recoverable without reopening the dialog; old
results cannot be imported; only selected entries are imported.

## Phase 3 — library, components, Wine prefixes

### Queries and recovery

- todo C1: separate the game list query from the full runtime snapshot. CLI
  `list` must not read Wine/Proton or generate covers.
- todo C2: load games and preferences once per snapshot/launch.
- todo C3: one first-load error with an explicit Retry; status bar must not say
  Ready while the library failed.
- todo C4: one readiness source. The application returns the reason; the UI
  renders it and does not re-evaluate Wine prefix readiness.
- todo C5: Setup badge/notice opens the relevant settings tab; game settings
  names what is missing.

### Components

- todo C6: report installed/updated/removed distinctly.
- todo C7: confirm component removal; state that prefixes and saves remain.
- todo C8: distinguish UMU launcher, UMU-managed Proton, and Wine prefix
  readiness.
- todo C9: a slow operation disables only conflicting actions.

### Wine prefixes

- todo C10: own read-only occupancy scan. Find `wineserver`, read
  `WINEPREFIX`/`STEAM_COMPAT_DATA_PATH`, canonicalize `<prefix>` and
  `<prefix>/pfx`, optionally verify socket/lock. No new dependency.
- todo C11: delete only managed named prefixes with no linked game and no
  detected active use; recheck under the same lock.
- todo C12: confirmation shows the path and warns that registry, `drive_c`,
  and saves inside are permanently removed; never reassign games automatically.
- todo C13: do not hold the global profile lock during `remove_dir_all`.
  Rename to a tombstone under the lock, release, then delete.
- todo C14: exclude `.gamemanager-processes.toml` from profile size.
- todo C15: corrupt records and PID-namespace mismatches report the record path
  and a recovery step.

## Phase 4 — interface and structure

- todo D1: typed use-case methods in `api`; migrate CLI then UI; delete
  `Unexpected ... response` branches.
- todo D2: move scan state and task coordination out of `Desktop`.
- todo D3: `config` owns paths; `app` owns cover discovery/cache; UI stops
  composing business paths.
- todo D4: use already-compiled `walkdir` for directory size.
- todo D5: SHA-256 verification for UMU/NW.js downloads (`sha2` already in the
  tree).
- done D6: the legacy GPUI crates (`ui-kit`, `ui-theme`, `ui-components`) are
  removed on `feat/cpui`.
- obsolete D7/D8: the GPUI naming collision and import split disappeared with
  those crates.
- todo D9: one title derivation shared by scan and library.

## Quality gates

- todo E1: multi-process profile test: two processes, one exits, both exit.
- todo E2: live + stale records and lock serialization tests.
- todo E3: scan failure/retry and stale-result UI state tests.
- todo E4: Wayland startup smoke with app-drawn and system title bars after UI
  changes.
- todo E5: fmt, strict Clippy, workspace tests, and build before each commit.

## Docs and release

- todo F1: replace "unused profile" with "unlinked" in README and API docs.
- todo F2: document the occupancy scan, lock scope, and known limits.
- todo F3: update `wine-prefix-manager.md` as behavior lands.
- todo F4: release 0.11.2 via `scripts/release.sh`; pushing needs approval.
- todo F5: confirm CI stability at default test parallelism.

## Dependency policy

- Allowed: mature, heavily used crates such as `walkdir` and `sha2`;
  `icoextract_rs` is the user's own crate.
- Rejected: `winer`, `winetop-core`, Winc, Bottles Next, and new low-adoption
  projects. CPUI 0.1.4 is an explicit `feat/cpui` preview exception, pinned
  exactly; it is not a general dependency for `main`.
- Scope: direct dependencies and critical transitive dependencies (network,
  archives). Do not audit every CPUI transitive crate.
- Prefer removing duplicated logic before adding a dependency.

## Explicitly out of scope

- Moving `api` into `core` or adding `app-command`/`app-message` crates.
- Dynamic plugins or a versioned plugin protocol.
- Taking over Proton, or adding Proton downloads/rollback.
- Rewriting the UI or fixing one theme on `main`. The CPUI preview is tracked
  on `feat/cpui`; it must not merge or tag 0.12.0 before parity.
- Changing `library.toml`, game ID rules, or the keep-saves-on-remove policy.

## Decisions

- decision H1: busy dialog close blocks or continues in background.
- decision H2: prefix editing scope: create/delete/repair only, or environment
  configuration too.
- decision H3: when active use is detected, refuse only or also offer forced
  termination. Recommendation: refuse only.
- decision H4: release after phase 2 or after prefix management.

## Supervisor

- `oracle` session audits this file at each phase gate. It reports pass/block,
  missing IDs, acceptance evidence, and plan drift. It does not edit code.

## Gate A status

- A1: pending manual Wayland verification on the current HEAD. Provide the
  environment, isolated data root, screenshots of the failure card and editor,
  and before/after TOML plus save hash.
- A2: done (static copy plus focused workflow test).
- A3: done (10/10 default-parallel runs, `2025c52`).
- A4: pending explicit push approval.

## 0.12 CPUI preview (`feat/cpui`)

- pass 1: CPUI shell, snapshot, library list/search, launch, add/edit, launch
  recovery; typed paths; legacy GPUI crates removed; version 0.12.0. Not a
  release.
- pass 2: Bottles-style header, library cards, scan dialog, components/Python/
  profiles/maintenance/settings pages, file pickers, covers, drag-and-drop,
  remove, Wine prefix deletion; parity checks.
- pass 3: visual and Wayland validation, parity checks, docs/CI, then decide
  whether to merge. Pushing or tagging needs approval.
