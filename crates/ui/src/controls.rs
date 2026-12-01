//! Application-specific composition helpers over `gamemanager-ui-kit`.

use std::path::Path;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::component::input::InputState;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _,
};

use gamemanager_api::{GameSummary, LibrarySort, RunnerKind};

use gamemanager_ui_components::composition::scroll_area;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{AppButton, PathField, RevealKind, Tone, badge, info_callout};

use super::shell::Desktop;

pub(super) const PAGE_MAX_WIDTH: f32 = 1160.0;
pub(super) const PAGE_PADDING: f32 = 28.0;

pub(super) fn page_scroll(id: &'static str, content: impl IntoElement) -> AnyElement {
    scroll_area(id)
        .flex_1()
        .w_full()
        .child(
            gpui::div()
                .v_flex()
                .w_full()
                .max_w(gpui::px(PAGE_MAX_WIDTH))
                .mx_auto()
                .px(gpui::px(PAGE_PADDING))
                .py(gpui::px(24.0))
                .gap(gpui::px(22.0))
                .child(content),
        )
        .into_any_element()
}

pub(super) fn error_banner(message: String, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let entity = view.clone();
    gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(gpui::px(8.0))
        .child(
            gpui::div()
                .flex_1()
                .min_w_0()
                .child(info_callout(theme, Tone::Danger, message)),
        )
        .child(
            AppButton::new("dismiss-error")
                .icon(IconName::X)
                .small()
                .tooltip("Dismiss")
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| {
                        this.error = None;
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

pub(super) fn runner_icon(kind: RunnerKind) -> IconName {
    match kind {
        RunnerKind::Native => IconName::Cpu,
        RunnerKind::Nwjs => IconName::AppWindow,
        RunnerKind::Umu => IconName::Wine,
        RunnerKind::External => IconName::SquareTerminal,
    }
}

pub(super) fn runner_tone(kind: RunnerKind) -> Tone {
    match kind {
        RunnerKind::Native => Tone::Neutral,
        RunnerKind::Nwjs => Tone::Info,
        RunnerKind::Umu => Tone::Accent,
        RunnerKind::External => Tone::Warning,
    }
}

pub(super) fn runner_badge(theme: &UiTheme, kind: RunnerKind) -> AnyElement {
    badge(theme, runner_tone(kind), kind.label()).into_any_element()
}

pub(super) fn wine_prefix_name(id: Option<&str>) -> String {
    match id {
        Some(id) => id.to_owned(),
        None => "Default".into(),
    }
}

pub(super) fn wine_prefix_ready(app: &Desktop, id: Option<&str>) -> bool {
    match id {
        None => app.wine.ready,
        Some(id) => app
            .wine_list
            .iter()
            .any(|prefix| prefix.id == id && prefix.ready),
    }
}

/// A game can launch only when its runner-specific setup is complete.
pub(super) fn game_ready(app: &Desktop, game: &GameSummary) -> bool {
    !game.needs_setup
        && (game.runner != RunnerKind::Umu || wine_prefix_ready(app, game.wine_prefix.as_deref()))
}

pub(super) fn blocked_reason(app: &Desktop, game: &GameSummary) -> Option<String> {
    if game_ready(app, game) {
        return None;
    }
    match game.runner {
        RunnerKind::Umu if !wine_prefix_ready(app, game.wine_prefix.as_deref()) => Some(format!(
            "Wine prefix “{}” isn’t ready. Prepare it in Components first.",
            wine_prefix_name(game.wine_prefix.as_deref())
        )),
        RunnerKind::Umu => Some("UMU setup isn’t complete yet. Check Components.".into()),
        _ => Some("This game still needs setup. Check Components.".into()),
    }
}

pub(super) fn sort_label(sort: LibrarySort) -> &'static str {
    match sort {
        LibrarySort::Title => "Title",
        LibrarySort::Added => "Recently added",
        LibrarySort::Runner => "Runner",
    }
}

/// A labelled read-only path field with reveal.
pub(super) fn path_field(
    theme: &UiTheme,
    state: &Entity<InputState>,
    label: &str,
    path: &Path,
    reveal: RevealKind,
) -> AnyElement {
    let field = match reveal {
        RevealKind::Directory => PathField::new(state).aria_label(label).reveal(path),
        RevealKind::File => PathField::new(state).aria_label(label).reveal_file(path),
    };
    gpui::div()
        .v_flex()
        .w_full()
        .gap(gpui::px(5.0))
        .child(
            gpui::div()
                .text_size(gpui::px(theme.text.caption))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.color.text_secondary.hsla())
                .child(label.to_owned()),
        )
        .child(field)
        .into_any_element()
}
