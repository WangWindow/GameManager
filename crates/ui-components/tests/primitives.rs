use gamemanager_ui_components::Configure as _;
use gamemanager_ui_components::composition::{
    CodeBlock, Item, TextRole, aspect_ratio, scroll_area, text,
};
use gamemanager_ui_components::data::{TraceLine, TraceStatus, trace};
use gamemanager_ui_components::feedback::{ProgressState, progress};
use gamemanager_ui_components::palettes::{Color, Theme};
use gamemanager_ui_components::{AppButton, Card, ColorExt as _, Style, Tone, UiTheme, badge};
use gamemanager_ui_kit::backend::{IntoElement as _, ParentElement as _, Styled as _, px};

#[test]
fn determinate_progress_has_a_finite_percentage() {
    assert_eq!(ProgressState::Fraction(0.42).percent(), Some(42.0));
    assert_eq!(ProgressState::Fraction(1.2).percent(), Some(100.0));
    assert_eq!(ProgressState::Fraction(-0.1).percent(), Some(0.0));
    assert_eq!(ProgressState::Fraction(f32::NAN).percent(), None);
    assert_eq!(ProgressState::Fraction(f32::INFINITY).percent(), None);
    assert_eq!(ProgressState::Indeterminate.percent(), None);
}

#[test]
fn per_control_styles_do_not_modify_preset_tokens() {
    for style in [Style::Fluent, Style::ShadcnBase, Style::GitHub] {
        let theme = UiTheme::new(style, Theme::NeutralDark);
        let color_override = Color::rgb(0x375975).hsla();
        let mut base = badge(&theme, Tone::Info, "Default");
        let mut styled =
            badge(&theme, Tone::Info, "Override").configure(|widget| widget.bg(color_override));
        assert_ne!(base.style().background, styled.style().background);
        assert_eq!(theme.color, Theme::NeutralDark.palette());
    }
}

#[test]
fn public_compositions_accept_children_and_overrides() {
    let theme = UiTheme::new(Style::Fluent, Theme::NeutralLight);
    let _ = scroll_area("examples")
        .configure(|area| area.max_h(px(400.0)))
        .child(aspect_ratio(16.0 / 9.0).child(Card::new().child(
            Item::new("Download").trailing(progress(
                "fetch",
                "Fetch",
                ProgressState::Indeterminate,
            )),
        )))
        .child(text(&theme, TextRole::Title, "Components"))
        .child(CodeBlock::new("example", "Shell", "gamemanager --help").copyable(false))
        .child(
            trace().child(TraceLine::new("Download").status(TraceStatus::Running, "In progress")),
        )
        .child(
            AppButton::new("continue")
                .label("Continue")
                .height(px(38.0)),
        )
        .into_any_element();
}
