# Wine prefix manager

This document is the staged design for a first-class Wine prefix manager. It
borrows the per-prefix configuration model from
[Bottles](https://docs.usebottles.com/bottles/preferences) without adopting its
file schema or integrating with an installed Bottles instance.

## Current behavior

- The default prefix is `runtimes/umu/wine`; named prefixes live in
  `wine-prefixes/<id>`.
- UMU owns Proton and the Steam Runtime, while each prefix owns its registry
  and `drive_c`.
- Prefix creation, repair, `winecfg`, and running a selected Windows program
  already run through UMU.
- There is no per-prefix configuration yet. Every launch currently inherits the
  host environment except for the keys that UMU and the sandbox explicitly set.

## Proposed model

Store configuration beside the library, not inside the prefix:

```text
$XDG_DATA_HOME/io.choco.gamemanager/wine-prefixes.toml
```

```toml
version = 1

[prefixes.default.environment]
DXVK_HUD = "0"

[prefixes.default]
unset_environment = ["WINEDEBUG"]
```

A named prefix keeps its directory under `wine-prefixes/<id>`. The reserved key
`default` maps to the existing default prefix, so existing games need no
migration. Missing configuration means today's behavior.

## Environment precedence

Highest priority wins:

1. Sandbox isolation keys: `HOME`, `XDG_*`, `TMPDIR`, DXVK/Proton log paths.
2. UMU engine keys: `WINEPREFIX`, `GAMEID`, `UMU_FOLDERS_PATH`, and pinned
   `PROTONPATH`/`PROTON_VERB`.
3. Per-prefix overrides from `wine-prefixes.toml`.
4. Optional future preset such as Gaming or Application.
5. Inherited host environment.

Users may unset inherited variables, but cannot override layers 1 and 2.
Protected keys are rejected when saving and filtered again when applying a
plan, because the file may be edited by hand. Values are literal: no shell
expansion or `$VAR` interpolation.

## Operations

- Game launch and Wine tools receive the resolved prefix environment.
- `wineboot` creation and repair receive no user environment, so initialization
  is deterministic.
- Environment changes are launch-time only; they never mutate the registry.
- Repair remains explicit. Saving an environment variable does not silently
  run `wineboot`.

## Staging

1. **Schema and validation.** Add `WinePrefixConfig`, protected-key validation,
   and an environment resolution plan with unit tests.
2. **Launch integration and editor.** Persist the file atomically, apply the
   plan to UMU launches and Wine tools, and add a simple key/value editor with
   protected-key warnings.
3. **DLL overrides and architecture.** Add structured overrides that render
   `WINEDLLOVERRIDES`, and set architecture only when creating a prefix.
4. **Shared presets.** Add optional templates below per-prefix settings.

## References

- [Wine environment variables](https://man.archlinux.org/man/wine.1.en)
- [wineboot](https://man.archlinux.org/man/wineboot.1.en)
- [winecfg](https://man.archlinux.org/man/winecfg.1.en)
- [UMU launcher environment](https://github.com/Open-Wine-Components/umu-launcher/blob/main/docs/umu.1.scd)
