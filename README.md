# GameManager

A Wayland game launcher for Linux.

## Build and run

Requires Rust 1.100 or newer and a Wayland session for the desktop interface.
On Debian/Ubuntu, install the native build dependencies:

```sh
sudo apt install build-essential pkg-config libxkbcommon-dev
cargo run --release
```

In **Settings > General**, choose a **Control style** (Base, Fluent,
or GitHub) and a **Color theme** independently. Base with Neutral Dark
is the default. Neutral Light, Catppuccin Mocha and Latte, and GitHub Dark and
Light are also available. Earlier `light` and `dark` preferences map to their
Neutral variants; the old `system` preference maps to Neutral Dark.

## Entries and runners

| Runner | Input |
| --- | --- |
| Native | Linux executable or runnable script |
| NW.js | Package directory, `package.json`, or standalone HTML |
| UMU | Windows executable |
| External | Arbitrary regular file plus a custom command |

The entry field offers separate file and folder pickers because the Wayland
portal cannot combine those modes. A valid NW.js package is recognized from
its folder or `package.json`; selecting a standalone HTML file uses that file
as the entry.

You can also drag one or more game files or NW.js package folders from your
file manager onto the library. Supported entries are added without launching
them. The result reports duplicates and skipped paths. Use **Scan** for an
ordinary folder containing multiple games.

Choose External explicitly when the built-in runners do not cover a game.
Arguments are literal, one per line. `${game_path}` and `${game_name}` are
expanded once within each argument, without shell parsing. External appends the
input path if no `${game_path}` token is present. Configure a shell explicitly
if shell behavior is needed.

## Shared components and isolated data

NW.js has one shared installation with Install, Update, and Remove actions.
An update validates the replacement before switching installations, then
removes the old version. Failed publication restores the previous installation.

Install UMU and open **Settings > Components > UMU** to prepare the default
Wine prefix or create a named one. In Game Settings, select the Wine prefix
for an UMU game. Games without a selection keep using the original default.
From a ready prefix, open Wine Configuration or run a selected Windows
executable. Wine prefixes share UMU's Proton runtime, not their registries or C:
drives. Close programs using a prefix before repairing it; close games before
updating or removing a component. Removing UMU preserves the prefixes.

UMU installs its managed Python automatically. **Settings > Python** shows
its status and lets you install it separately. uv is used as the installer; it
is not exposed as a system command or a virtual environment manager.
The desktop shows progress next to the install or update button. Downloads
with a known total show byte progress; stages without a total use an
indeterminate indicator.

Data is stored under `$XDG_DATA_HOME/io.choco.gamemanager`, falling back to
`~/.local/share/io.choco.gamemanager`:

```text
library.toml         Game metadata and application preferences
profiles/<id>/       Per-game HOME, XDG, temporary, and NW.js data
runtimes/umu/wine    Original default Wine prefix
wine-prefixes/<id>/  Named Wine prefixes
runtimes/            Shared NW.js, UMU, Python, and Proton files
logs/                Application diagnostics and rotated logs
```

Diagnostics are written to `logs/gamemanager.log` inside the data directory.
Use **Settings > Maintenance** to change the level or open the log folder.
`GAMEMANAGER_LOG=error|warn|info|debug|trace` overrides the level for one run,
and `GAMEMANAGER_LOG_STDERR=1` mirrors to the terminal. Existing logs at the
old location are left untouched.

Game output is separate. Right-click a game and choose **Show launch log** to
find its `profiles/<id>/launch.log`. With **Record launch output** enabled,
the log appends the runner's stdout, stderr, and launch diagnostics for that
game. An early runner failure is reported immediately. While the desktop
stays open, it also reports later runner failures and when the UMU session
ends. A UMU handoff or clean exit does not confirm that Wine opened the game.

Removing a game removes only its library record, not its files or profile.
Game IDs are monotonic and are never reused. Open **Settings > Profiles** to
review associated and unused profiles, their paths, and their file sizes.
Sizes are sums of regular-file lengths, excluding symbolic links, rather
than allocated disk space. You can open existing profile folders. Only unused
profiles can be deleted, and deletion permanently removes their saves after
confirmation. Close the game before deleting a profile it previously used.

Windows games assigned to the same prefix share its registry and installed
Windows components; per-game HOME/XDG/temp data remains separate. Older
`profiles/<id>/wine` directories from previous releases are left untouched but
are no longer used by UMU launches.
Data-directory isolation is **not a security sandbox**: games and custom commands
can still access host files and save to explicit paths or their installation
directory.

## Existing installations

Reimport games through Add or Scan. There is no automatic 0.10.x
conversion. Old databases, profiles, and Bottles data are left untouched. Do
not discard old data until required saves have been transferred and verified.

## Command line

The CLI performs the same message API operations without a desktop session:

```sh
gamemanager --help
gamemanager add /games/Example/package.json
gamemanager add-external /games/custom.data custom-runner -- '${game_path}'
gamemanager list
gamemanager launch 1
gamemanager scan /games
gamemanager component install umu
gamemanager wine
gamemanager wine adventure
gamemanager add --prefix adventure /games/Adventure/Game.exe
gamemanager component install nwjs
gamemanager component update nwjs
```

The CLI scan prints a preview only. Use the desktop to select results for
import. The Scan dialog combines the folder picker with depth, preferred-entry,
and exclusion settings, then lists each discovered game with its alternative
runners before anything is imported.

Scan options are saved in **Settings > General > Scanning**. Depth uses a
bounded minus/value/plus control, and exclusions are individual regular
expressions matched against paths relative to the scan folder. Add or remove
one rule at a time; an invalid or duplicate rule is rejected before it can
reach the scanner. Changes made inside the Scan dialog apply to that scan and
can be saved as the new defaults.

An explicit cover takes priority over the NW.js package's `icon` or
`window.icon`, followed by common names such as `cover.png`, `icon.png`, and
`logo.webp` in the game root and usual asset folders. Discovery never
recurses. As a last resort for UMU games, GameManager extracts an embedded icon
from Windows executables up to 64 MiB without running them. Generated icons are
rebuildable under `cache/exe-icons/` in the application data directory.

[MIT License](LICENSE).
