//! Control styles: shape, spacing, and type independent of palette.

/// The design language used to lay out and render components.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    ShadcnBase,
    Fluent,
    GitHub,
}

/// Corner radii in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    pub small: f32,
    pub control: f32,
    pub card: f32,
    pub dialog: f32,
    pub pill: f32,
}

/// Layout spacing in logical pixels. The ramp stays on a 4px grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub xxs: f32,
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
}

impl Spacing {
    pub const DEFAULT: Self = Self {
        xxs: 4.0,
        xs: 8.0,
        sm: 12.0,
        md: 16.0,
        lg: 24.0,
        xl: 32.0,
        xxl: 48.0,
    };
}

/// The type ramp. Caption is the smallest size used anywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    /// 12-13px captions and hints.
    pub caption: f32,
    /// 13-14px supporting labels.
    pub label: f32,
    /// 14px body copy and control labels.
    pub body: f32,
    /// 16-18px card titles.
    pub subtitle: f32,
    /// 20-24px page titles.
    pub title: f32,
    /// 26-28px hero titles.
    pub display: f32,
}

/// Track and thumb geometry for a switch. The thumb travels between the
/// inset edges, so a wider or taller style changes the whole control's
/// silhouette without touching its color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchMetrics {
    pub width: f32,
    pub height: f32,
    pub thumb: f32,
    pub inset: f32,
}

/// Where a settings group draws its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupHeader {
    /// A title above the bordered group.
    Above,
    /// A filled strip inside the top of the group.
    Inset,
}

/// Numeric tokens selected by the active control style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesignTokens {
    pub radius: Radius,
    pub space: Spacing,
    pub text: TypeScale,
    pub control_height: f32,
    /// Corner radius of a filled or outlined button. Fluent uses a tighter
    /// radius than its fields so the action reads as a distinct control.
    pub button_radius: f32,
    /// Inner padding of a card that does not override it.
    pub card_padding: f32,
    /// Vertical padding of a settings row.
    pub row_padding_y: f32,
    pub switch: SwitchMetrics,
    pub group_header: GroupHeader,
    pub card_shadow: bool,
}

impl DesignTokens {
    #[must_use]
    pub const fn for_style(style: Style) -> Self {
        match style {
            Style::Fluent => Self {
                radius: Radius {
                    small: 4.0,
                    control: 6.0,
                    card: 10.0,
                    dialog: 12.0,
                    pill: 999.0,
                },
                space: Spacing::DEFAULT,
                text: TypeScale {
                    caption: 12.0,
                    label: 13.0,
                    body: 14.0,
                    subtitle: 16.0,
                    title: 20.0,
                    display: 26.0,
                },
                control_height: 32.0,
                button_radius: 4.0,
                card_padding: 20.0,
                row_padding_y: 12.0,
                switch: SwitchMetrics {
                    width: 32.0,
                    height: 18.0,
                    thumb: 14.0,
                    inset: 2.0,
                },
                group_header: GroupHeader::Above,
                card_shadow: false,
            },
            Style::ShadcnBase => Self {
                radius: Radius {
                    small: 4.0,
                    control: 8.0,
                    card: 12.0,
                    dialog: 16.0,
                    pill: 999.0,
                },
                space: Spacing::DEFAULT,
                text: TypeScale {
                    caption: 12.0,
                    label: 13.0,
                    body: 14.0,
                    subtitle: 18.0,
                    title: 24.0,
                    display: 28.0,
                },
                control_height: 36.0,
                button_radius: 8.0,
                card_padding: 24.0,
                row_padding_y: 16.0,
                switch: SwitchMetrics {
                    width: 36.0,
                    height: 20.0,
                    thumb: 16.0,
                    inset: 2.0,
                },
                group_header: GroupHeader::Above,
                card_shadow: true,
            },
            Style::GitHub => Self {
                radius: Radius {
                    small: 3.0,
                    control: 6.0,
                    card: 6.0,
                    dialog: 12.0,
                    pill: 999.0,
                },
                space: Spacing::DEFAULT,
                text: TypeScale {
                    caption: 12.0,
                    label: 14.0,
                    body: 14.0,
                    subtitle: 16.0,
                    title: 20.0,
                    display: 24.0,
                },
                control_height: 32.0,
                button_radius: 6.0,
                card_padding: 16.0,
                row_padding_y: 10.0,
                switch: SwitchMetrics {
                    width: 28.0,
                    height: 16.0,
                    thumb: 12.0,
                    inset: 2.0,
                },
                group_header: GroupHeader::Inset,
                card_shadow: false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_change_more_than_color() {
        let fluent = DesignTokens::for_style(Style::Fluent);
        let shadcn = DesignTokens::for_style(Style::ShadcnBase);
        let github = DesignTokens::for_style(Style::GitHub);
        assert_ne!(fluent.radius.control, shadcn.radius.control);
        assert_ne!(fluent.radius.card, shadcn.radius.card);
        assert_ne!(fluent.control_height, shadcn.control_height);
        assert_ne!(fluent.card_shadow, shadcn.card_shadow);
        assert!(shadcn.text.subtitle > fluent.text.subtitle);
        assert_ne!(github.radius.card, fluent.radius.card);
    }

    #[test]
    fn presets_change_control_treatment_and_density() {
        let fluent = DesignTokens::for_style(Style::Fluent);
        let shadcn = DesignTokens::for_style(Style::ShadcnBase);
        let github = DesignTokens::for_style(Style::GitHub);

        assert_ne!(fluent.switch, shadcn.switch);
        assert_ne!(shadcn.switch, github.switch);
        assert_ne!(fluent.button_radius, shadcn.button_radius);
        assert_ne!(fluent.button_radius, github.button_radius);
        assert_ne!(fluent.card_padding, shadcn.card_padding);
        assert_ne!(fluent.card_padding, github.card_padding);
        assert_ne!(fluent.row_padding_y, shadcn.row_padding_y);
        assert_ne!(fluent.row_padding_y, github.row_padding_y);
        assert_eq!(fluent.group_header, GroupHeader::Above);
        assert_eq!(shadcn.group_header, GroupHeader::Above);
        assert_eq!(github.group_header, GroupHeader::Inset);
    }
}
