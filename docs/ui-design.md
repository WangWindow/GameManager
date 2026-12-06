# UI design system

The desktop is built on CPUI. Its spacing, layout and component grammar follow a
reference study of [winc](https://github.com/DEEIX-AI/Winc) at commit
`5fac00c`. winc is GPL-3.0; only its layout ideas and proportions were studied.
No winc code is copied, and all widgets remain CPUI widgets.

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
- **Library:** 240×248 artwork cards, 136px cover, 12px grid gap, bottom-aligned
  action row. Play or Set up is the filled action; Edit/Log/Remove are 24px
  icon-only ghost buttons with tooltips.
- **Management:** page title and description, then grouped cards with rows and
  separators. Secondary actions are small outline or ghost buttons.
- **Settings:** label-and-control rows. A switch carries the accessible name
  even when its visible label is omitted; selects and steppers align at the
  right. A changed title-bar mode shows `Restart to apply` until the next start.
- **Destructive actions:** quiet in lists; the confirmation dialog carries the
  warning and explains what will be removed.

## Preferences

Theme and widget-style choices from the previous UI toolkit were removed. The
remaining preferences are launch logging, log level, scan defaults, library
sort, and the app-drawn title bar. Existing `library.toml` files containing the
removed `theme`, `style`, `view`, or `compact_grid` keys still load: those keys
are ignored.
