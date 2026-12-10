# UI design system

The desktop is built on CPUI. Its spacing, layout and component grammar follow
reference studies of [Winc](https://github.com/DEEIX-AI/Winc) at commit
`5fac00c` and [Playnite](https://github.com/JosefNemec/Playnite) at commit
`4673c9e`. Winc uses `cpui-render` and `cpui-icons`, but draws its own controls.
Winc is GPL-3.0-or-later and Playnite is MIT; only layout and interaction
ideas were studied. GameManager uses native CPUI widgets.

## Principles

- **One chrome row.** The top bar is also the title bar. It starts with the
  Library/Manage switcher, then page actions, and — when the application draws
  its own chrome — the window buttons. There is no second title strip and no
  separate wordmark in the content.
- **Navigation follows the page.** Library search, sort and the view switcher
  share a second 40px row. Manage uses a sidebar and does not add another
  header row.
- **Grouped rows, not a card per item.** A settings or management group is one
  card. Rows inside it are separated by a divider; labels stay left and controls
  align to the right edge.
- **Quiet status.** A 26px status bar carries progress and counts. State colors
  (`success`, `warning`, `danger`) belong on badges and alerts, not on whole
  surfaces.
- **CPUI owns type and controls.** Font sizes, control heights, radii and
  colors come from the active CPUI theme so system text scaling keeps working.
  The design tokens below only decide spacing and structure.

## Layout tokens

Defined in `crates/ui/src/design.rs`:

| Token | Value | Use |
| --- | --- | --- |
| `WINDOW_MARGIN` | 12 | top bar, navigation row, status bar insets |
| `TOP_BAR_HEIGHT` | 40 | title bar and primary actions |
| `NAV_BAR_HEIGHT` | 40 | library search and sort |
| `STATUS_BAR_HEIGHT` | 26 | bottom status |
| `PAGE_PADDING` | 16 | page body |
| `SECTION_GAP` | 12 | cards and page sections |
| `ROW_GAP` | 8 | label to control, inline groups |
| `CONTROL_GAP` | 4 | compact buttons inside a row |

Group labels sit above their cards. Omit copy that repeats a label or
placeholder; keep warnings and information needed to make a decision visible.
A hover tooltip can carry a field's optional formatting hint or default.

## Control conventions

- **Use the same CPUI size for adjacent controls.** An icon button attached to
  an input uses the default control size (32 px in the default theme).
  Utility buttons in dense lists use the small size (24 px). Switches keep
  their native shape and center within the same row as other controls.
- **Use icons for routine utility actions.** Pick a path, open a folder or view
  a log without repeating a label on every row. Give each icon button a
  destination-specific tooltip and accessible name. Keep visible labels for
  actions that commit changes or have consequences the icon cannot explain.
- **Align before shrinking.** Center controls vertically with their row
  labels. Use minimum heights, not a fixed row height that can clip long
  labels or scaled text.

## Components

- **Top bar:** small segmented Library/Manage switcher; Add game and Scan are
  small buttons; Refresh is an icon-only ghost button with a tooltip; window
  controls are separated by a 1px rule and appear only with the app-drawn title
  bar.
- **Library, Cards:** the default view uses fixed 144 px-wide portrait cards
  with 3:4 artwork. Resizing the window changes the number of columns, not
  the card width. Hovering reveals Play or Set up plus Edit; double-click also
  launches. The leading tile is a single add action with a centered plus.
- **Library, List:** each game uses one row with a thumbnail, title, runner
  and visible actions. Both views share search and sort. Remove, the launch
  log and the profile folder shortcut live in **Game settings**.
- **Management:** a settings-style sidebar with search and icon navigation,
  a `Manage > Page` breadcrumb, then grouped cards with rows and separators.
  The search filters page names; it remains editable when no page matches.
- **Add game / Game settings:** a shared centered dialog with grouped
  label-and-control rows. The form body scrolls independently of Save and
  Cancel. Remove and the launch log live under Maintenance when editing an
  existing game.
- **Preferences:** a switch carries an accessible name even when its visible
  label is omitted; selects and steppers align at the right. A changed
  title-bar mode shows `Restart to apply` until the next start.
- **Localization:** interface text comes from CPUI's Fluent catalog in
  `crates/ui/locales/`. English is the source language and Simplified Chinese
  ships alongside it. The language row in Settings changes the running
  interface immediately; the default follows the desktop's preferred
  languages. The app-drawn title bar keeps its fixed window title.
- **Destructive actions:** quiet in lists; the confirmation dialog carries the
  warning and explains what will be removed.

## Preferences

Theme and widget-style choices from the previous UI toolkit were removed. The
remaining preferences are launch logging, log level, scan defaults, library
sort and view, the interface language, and the app-drawn title bar. The library
remembers the selected view. Older preferences without `library_view` default
to Cards and older documents without `language` follow the system language; the
removed `card_width`, `theme`, `style`, `view` and `compact_grid` keys are
ignored.
