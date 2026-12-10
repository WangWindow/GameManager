# GameManager

A Linux game launcher.

> The desktop is rebuilt on CPUI with Add/Edit, Scan, launch, drag-and-drop,
> Components, Python, Profiles, Maintenance, covers, and an app-drawn title
> bar. The current source offers compact cards and a list view; switch
> between them next to the library's sort control. The interface follows the
> desktop language by default and switches between English and Simplified
> Chinese in **Manage > Settings**. Per-prefix environment settings are not
> restored yet.

## Install

Download from the
[latest release](https://github.com/WangWindow/GameManager/releases/latest),
extract it, and run `./gamemanager` in a Wayland session.

To build from source on Debian or Ubuntu, use Rust 1.100+:

```sh
sudo apt install build-essential pkg-config libfontconfig-dev libxkbcommon-dev
cargo run --release --locked
```

## Add and launch games

Use **Add game** to choose a native executable or script, an NW.js package,
a Windows executable, or an External command. **Scan** finds games in a folder;
drag supported files or NW.js package folders onto the library to import them.

| Runner | Input |
| --- | --- |
| Native | Linux executable or script |
| NW.js | Package folder, `package.json`, or standalone HTML |
| UMU | Windows executable |
| External | File opened by a custom command |

Install NW.js or UMU in **Manage > Components**. For Windows games, use the
default Wine prefix or create a named prefix and select it in **Edit game**.
For command-line usage without a desktop session, run `gamemanager --help`.

## Saves and logs

Data lives in `$XDG_DATA_HOME/io.choco.gamemanager` (default:
`~/.local/share/io.choco.gamemanager`) in a SQLite `library.db`. Profiles use
UUID directory names. A 0.12 `library.toml` is imported once and kept as
`library.toml.migrated`. Removing a game leaves its files and profile in place.
**Manage > Profiles** can permanently delete unlinked profiles after
confirmation. Profile isolation is not a security sandbox.

Application logs are in `logs/gamemanager.log`. A game's separate log is at
`profiles/<uuid>/launch.log`; **Edit game > Open launch log** and the launch
failure card open it.

Upgrading from 0.12.0? Close running games, then start GameManager once. It
imports `library.toml` into `library.db`, renames profile directories to UUIDs,
and keeps `library.toml.migrated`. Upgrading from 0.10.x or older still requires
reimporting with **Add** or **Scan**; old data is not migrated or deleted.

[Architecture](docs/architecture.md) · [UI design](docs/ui-design.md) · [MIT License](LICENSE)
