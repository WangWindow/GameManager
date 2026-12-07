# UI design system

The desktop is built on CPUI. Its spacing, layout and component grammar follow
reference studies of [winc](https://github.com/DEEIX-AI/Winc) at commit
`5fac00c` and [Playnite](https://github.com/JosefNemec/Playnite) at commit
`4673c9e`. winc is GPL-3.0 and Playnite is MIT; only layout and interaction
ideas were studied. No source is copied, and all widgets remain CPUI widgets.

## Principles

- **One chrome row.** The top bar is also the title bar. It starts with the
  Library/Manage switcher, then page actions, and — when the application draws
  its own chrome — the window buttons. There is no second title strip and no
  separate wordmark in the content.
- **One navigation row.** Library search and sort, or the management tabs, sit
  in a second 40px row. Page bodies start below it.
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
| `NAV_BAR_HEIGHT` | 40 | search/sort or management tabs |
| `STATUS_BAR_HEIGHT` | 26 | bottom status |
| `PAGE_PADDING` | 16 | page body |
| `SECTION_GAP` | 12 | cards and page sections |
| `ROW_GAP` | 8 | label to control, inline groups |
| `CONTROL_GAP` | 4 | compact buttons inside a row |

Page headers use `heading` plus one `text_sm().muted()` description. Group
labels are `text_sm().muted()` and sit above a card, not inside it.

## Components

- **Top bar:** small segmented Library/Manage switcher; Add game and Scan are
  small buttons; Refresh is an icon-only ghost button with a tooltip; window
  controls are separated by a 1px rule and appear only with the app-drawn title
  bar.
- **Library:** Playnite-inspired portrait cards with a 3:4 cover, the runner
  badge over the cover, and the game name centered beneath it. Hover darkens
  the cover and reveals Play or Set up plus Edit; double-click also launches.
  Remove and the launch log live in **Edit game**, together with the profile
  folder shortcut. A slider below the grid adjusts the card width from 128 to
  256 px in 32 px steps; the track has no filled progress or tick marks and
  shows only the current size. The same slider appears in
  **Manage > Settings > Library**. The grid gap is 12px and the final add tile
  follows the same card metrics.
- **Management:** a settings-style sidebar with search and icon navigation,
  a `Manage > Page` breadcrumb, then grouped cards with rows and separators.
  Secondary actions are small outline or ghost buttons.
- **Game settings:** a centered dialog with breadcrumb, grouped cards, and
  label-and-control rows. Remove and the launch log live under Maintenance in
  that dialog. A switch carries the accessible name
  even when its visible label is omitted; selects and steppers align at the
  right. A changed title-bar mode shows `Restart to apply` until the next start.
- **Destructive actions:** quiet in lists; the confirmation dialog carries the
  warning and explains what will be removed.

## Preferences

Theme and widget-style choices from the previous UI toolkit were removed. The
remaining preferences are launch logging, log level, scan defaults, library
sort and card width, and the app-drawn title bar. Existing `library.toml` files
containing the removed `theme`, `style`, `view`, or `compact_grid` keys still
load via the one-time database import: those keys are ignored.
