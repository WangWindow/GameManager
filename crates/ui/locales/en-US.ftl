# Application shell

view-library = Library
view-manage = Manage

sort-title = Title
sort-recent = Recent
sort-runner = Runner

section-switcher = Section
action-add-game = Add game
action-scan = Scan
action-refresh = Refresh
search-games = Search games
label-sort = Sort
library-view = Library view
view-cards = Cards
view-list = List

status-ready = Ready
status-games = { $count ->
    [one] { $count } game
   *[other] { $count } games
}
busy-loading-library = Loading library…
busy-importing-dropped = Importing dropped items…
status-saved = Saved
status-removed = Removed from library
status-log-cleared = Diagnostic log cleared
status-preferences-saved = Preferences saved
status-profiles-loaded = Profiles loaded
status-profile-deleted = Deleted profile { $id }
status-component-updated = Component updated
status-wine-prefix-deleted = Deleted Wine prefix { $id }
status-wine-tool-started = Wine tool started; startup not confirmed
status-games-imported = { $count ->
    [one] Imported { $count } game
   *[other] Imported { $count } games
}
status-scan-finished = Scan finished
status-unexpected-response = Unexpected application response
status-failed = Could not complete: { $error }
status-game-missing = That game is no longer in the library.
status-could-not-start = Could not start { $title }
feedback-could-not-start = Couldn't start { $title }
busy-starting-game = Starting { $title }…
busy-saving = Saving…
busy-saving-preferences = Saving preferences…
busy-removing = Removing…
busy-reading-profiles = Reading profiles…
toast-open-launch-log-failed = Could not open the launch log
toast-no-launch-log = No launch log has been recorded for this game.

runner-native = Native
runner-nwjs = NW.js
runner-umu = UMU
runner-external = External

window-minimize = Minimize
window-restore = Restore
window-maximize = Maximize
window-close = Close

# Library

library-loading = Loading library…
library-loading-description = Reading your games.
library-refresh-failed = Could not refresh library
action-retry = Retry
library-empty = No games found. Add a game or adjust your search.
badge-setup-needed = Setup needed
action-set-up-game = Set up { $title }
action-play-game = Play { $title }
action-edit-game = Edit { $title }

# Add game / Game settings

editor-add-title = Add game
editor-settings-title = Game settings
editor-entry-missing = The recorded entry no longer exists: { $path }
section-identity = Identity
field-title = Title
field-title-placeholder = Display name
field-entry = Entry
desc-entry = Executable, script, HTML, or folder.
placeholder-entry-path = /path/to/game
action-choose-entry = Choose game entry
field-working-directory = Working directory
desc-working-directory = Blank uses the entry's folder.
placeholder-optional = Optional
action-choose-working-directory = Choose working directory
field-cover = Cover
desc-cover = Optional image, or a Windows EXE for its icon.
placeholder-cover = Optional image or .exe
action-choose-cover = Choose a cover image or Windows EXE
filter-images-and-icons = Images and Windows icons
section-launch = Launch
field-runner = Runner
desc-runner = Inferred from the entry until you change it.
field-wine-prefix = Wine prefix
desc-wine-prefix = Defaults to the managed prefix.
prefix-default = Default
field-external-command = External command
desc-external-command = Bare names resolve through PATH.
placeholder-external-command = /usr/bin/program
action-choose-external-command = Choose external command
field-arguments = Arguments
desc-arguments = One literal argument per line.
placeholder-arguments = --fullscreen
section-storage = Storage
field-profile = Profile
desc-profile-exists = Saves and configuration created by the game.
desc-profile-missing = Created when the game first starts.
action-open-profile-folder = Open profile folder
section-maintenance = Maintenance
action-open-launch-log = Open launch log
action-remove-from-library = Remove from library
tooltip-remove-from-library = Remove the library entry; files stay.
action-cancel = Cancel
action-save = Save
toast-open-profile-failed = Could not open the profile folder

# Scan

scan-validation-bounds = Scan depth must be 0–16 and exclusions at most 64.
scan-title = Scan a folder
placeholder-scan-path = /path/to/games
action-browse = Browse…
label-depth = Depth
placeholder-exclusions = Exclusion regular expressions, one per line
scan-scanning = Scanning folder…
scan-selected = { $count } selected
action-import-count = Import { $count }
badge-already-imported = Already imported
action-close = Close
dialog-choose-games-folder = Choose a games folder
busy-importing-selected = Importing selected games…

# Confirmation dialogs and launch feedback

action-dismiss = Dismiss
action-locate-entry = Locate entry…
remove-component-title = Remove { $component }?
remove-component-description = Shared runtime files are removed. Games, profiles, saves, and Wine prefixes stay. Close games that use this component first.
action-remove-component = Remove component
remove-game-title = Remove { $title }?
remove-game-description = The library entry is removed. Game files, profiles, and saves stay.
action-remove = Remove
remove-prefix-title = Delete Wine prefix { $id }?
remove-prefix-description = Path: { $directory }. This permanently removes the prefix registry, drive_c, and saves inside it. GameManager checks processes it started; a process started elsewhere or with a cleared environment may still be using it.
fallback-prefix-directory = the managed Wine prefix directory
action-delete-prefix = Delete prefix
remove-profile-title = Delete unlinked profile?
remove-profile-description = Path: { $path }. This permanently removes the profile folder and every save inside it.
action-delete-profile = Delete profile

# Management

manage-search-placeholder = Search settings
manage-no-matches = No matching management pages.
manage-breadcrumb = Manage
manage-components-label = Components
manage-components-description = Runners, Wine prefixes, and launch tools.
manage-python-label = Python
manage-python-description = Managed interpreter and virtual environment for Python games.
manage-profiles-label = Profiles
manage-profiles-description = Saves and configuration kept after a game is removed.
manage-maintenance-label = Maintenance
manage-maintenance-description = Data folders, the diagnostic log, and cleanup.
manage-settings-label = Settings
manage-settings-description = Library, launching, scanning, and window preferences.

section-shared-components = Shared components
badge-installed = Installed · { $version }
action-update = Update
action-repair = Repair
badge-not-installed = Not installed
action-install = Install
section-wine-prefixes = Wine prefixes
label-default-prefix = Default prefix
badge-ready = Ready
badge-not-ready = Not ready
action-create = Create
action-winecfg = Winecfg
aria-configure-prefix = Configure this prefix with Winecfg
action-run = Run…
aria-run-in-prefix = Run a program in this prefix
action-delete = Delete
label-new-prefix = New prefix
placeholder-prefix-name = lowercase-name
aria-new-prefix-name = New Wine prefix name
error-prefix-exists = A prefix with this name already exists.
dialog-choose-windows-program = Choose a Windows program
busy-starting-wine-tool = Starting Wine tool…
busy-installing-component = Installing component…
busy-updating-component = Updating component…
busy-preparing-default-prefix = Preparing default Wine prefix…
busy-preparing-prefix = Preparing Wine prefix…
busy-starting-wine-configuration = Starting Wine configuration…
busy-removing-component = Removing component…
busy-deleting-wine-prefix = Deleting Wine prefix…

section-runtime = Runtime
label-managed-python = Managed Python
python-version = Python { $version } · uv { $uv }
action-install-python = Install Python
busy-installing-python = Installing Python…

section-stored-profiles = Stored profiles
aria-reload-profiles = Reload profiles
profiles-empty = No profiles yet.
profile-unlinked = Unlinked profile
badge-linked = Linked
badge-unlinked = Unlinked
badge-folder-unavailable = Folder unavailable
aria-delete-profile = Delete profile
size-unavailable = Size unavailable
busy-deleting-profile = Deleting profile…

section-data-storage = Storage
label-data-directory = Data directory
aria-open-data-folder = Open data folder
section-diagnostics = Diagnostics
label-diagnostic-log = Diagnostic log
aria-open-log = Open log
action-clear-log = Clear log
busy-clearing-log = Clearing log…
toast-open-folder-failed = Could not open the folder
status-open-failed = Could not open { $path }

# Settings

section-settings-launch = Launch
label-record-launch-output = Record launch output
desc-record-launch-output = Save runner output and launch diagnostics in the game profile.
label-log-level = Log level
desc-log-level = Verbosity of the diagnostic log.
level-error = Error
level-warning = Warning
level-info = Info
level-debug = Debug
level-trace = Trace
section-scanning = Scanning
label-default-depth = Default depth
desc-default-depth = Starting depth for new scans; the scan dialog can override it.
aria-decrease-depth = Decrease default depth
aria-increase-depth = Increase default depth
section-window = Window
desc-title-bar-app = Drawn by the application.
desc-title-bar-restart = Restart GameManager to apply the new title bar.
label-title-bar = Title bar
badge-restart-to-apply = Restart to apply
badge-app-drawn = App-drawn
badge-system = System
aria-draw-title-bar = Draw the title bar
section-interface = Interface
label-language = Language
desc-language = Language of the GameManager interface.
language-system = System
language-english = English
language-chinese = 简体中文

# Launch reporting

launch-process-started = Process started for { $title }; window not confirmed
launch-handed-off = { $launcher } started for { $title }; game startup not confirmed
launch-exited-startup = { $title } exited during startup ({ $status })
launch-unconfirmed = Process started for { $title }; startup could not be confirmed
launcher-umu = UMU
launcher-generic = Launcher
actor-native = The game
actor-nwjs = NW.js
actor-umu = UMU
actor-external = The custom command
progress-downloading-percent = Downloading { $artifact }: { $percent }%
progress-downloading = Downloading { $artifact }
feedback-launch-failed = Launch process failed
feedback-launch-failed-message = { $title }: { $actor } exited with { $status }.
status-umu-session-ended = UMU session ended for { $title }
feedback-launch-unclear = Launch status unclear
feedback-launch-unclear-message = Could not determine the launch exit status for { $title }: { $error }
jobs-unexpected-snapshot = Unexpected snapshot response
