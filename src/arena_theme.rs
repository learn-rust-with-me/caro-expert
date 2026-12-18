//! CARO palettes and widget styles.
use iced::widget::{button, container, pick_list, rule, scrollable, slider, text_input};
use iced::{Background, Border, Color, Font, Theme, gradient, theme};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}
pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}
pub const BG: Color = rgb(13, 18, 27);
pub const PANEL: Color = rgb(22, 30, 43);
pub const PANEL_BOTTOM: Color = rgb(17, 24, 36);
pub const EDGE: Color = rgb(53, 68, 89);
pub const GRID: Color = rgb(16, 23, 35);
pub const GRID_LINE: Color = rgb(41, 54, 73);
pub const GRID_EDGE: Color = rgb(73, 93, 120);
pub const FIELD: Color = rgb(16, 23, 34);
pub const HOVER: Color = rgb(29, 59, 68);
pub const TEXT: Color = rgb(237, 243, 251);
pub const MUTED: Color = rgb(161, 179, 202);
pub const CYAN: Color = rgb(102, 234, 220);
pub const PINK: Color = rgb(230, 164, 249);
pub const VIOLET: Color = rgb(187, 160, 251);
pub const WIN: Color = rgb(121, 255, 198);
pub const AMBER: Color = rgb(255, 202, 104);
pub const BUTTON_TOP: Color = rgb(111, 234, 222);
pub const BUTTON_BOTTOM: Color = rgb(98, 211, 215);
pub const BUTTON_INK: Color = rgb(10, 32, 40);
pub const BUTTON_HOVER: Color = rgb(152, 246, 233);
pub const BUTTON_PRESSED: Color = rgb(86, 201, 199);
pub const DISABLED: Color = rgb(111, 132, 158);
pub const RADIUS: f32 = 12.0;

pub const PAPER: Color = rgb(238, 240, 230);
pub const CARD: Color = rgb(249, 249, 242);
pub const INK: Color = rgb(26, 43, 33);
pub const OLIVE: Color = rgb(67, 83, 72);
pub const WOOD: Color = rgb(222, 179, 113);
pub const WOOD_LINE: Color = rgb(108, 69, 35);
pub fn stone_color(side: caro_iced::board::Side) -> Color {
    match side {
        caro_iced::board::Side::X => Color::BLACK,
        caro_iced::board::Side::O => Color::WHITE,
    }
}
pub const LAST_STONE_DOT: Color = rgb(224, 36, 36);
pub const RED: Color = rgb(145, 35, 22);
pub const GOLD: Color = rgb(253, 222, 153);
pub const GREEN: Color = rgb(31, 106, 68);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Appearance {
    #[default]
    Neon,
    Classic,
}
impl Appearance {
    pub const ALL: [Self; 2] = [Self::Neon, Self::Classic];

    pub fn theme(self) -> Theme {
        match self {
            Self::Neon => theme(),
            Self::Classic => Theme::custom(
                "Cổ điển",
                theme::Palette {
                    background: PAPER,
                    text: INK,
                    primary: INK,
                    success: GREEN,
                    warning: RED,
                    danger: RED,
                },
            ),
        }
    }
}
impl std::fmt::Display for Appearance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Neon => "Neon Arena",
            Self::Classic => "Cổ điển",
        })
    }
}

fn classic(theme: &Theme) -> bool {
    theme.palette().background == PAPER
}

pub fn theme() -> Theme {
    Theme::custom(
        "Neon Arena",
        theme::Palette {
            background: BG,
            text: TEXT,
            primary: CYAN,
            success: WIN,
            warning: AMBER,
            danger: PINK,
        },
    )
}
pub fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::with_name("Fira Sans")
    }
}
pub fn side_color(side: caro_iced::board::Side) -> Color {
    match side {
        caro_iced::board::Side::X => CYAN,
        caro_iced::board::Side::O => PINK,
    }
}
fn border(color: Color, r: f32) -> Border {
    Border {
        color,
        width: 1.0,
        radius: r.into(),
    }
}
pub fn depth_slider(theme: &Theme, status: slider::Status) -> slider::Style {
    if classic(theme) {
        let mut style = slider::default(theme, status).with_circular_handle(8.0);
        style.rail.backgrounds = (INK.into(), rgb(198, 204, 190).into());
        style.handle.background = match status {
            slider::Status::Active => CARD,
            slider::Status::Hovered => GOLD,
            slider::Status::Dragged => INK,
        }
        .into();
        style.handle.border_color = INK;
        style.handle.border_width = 2.0;
        return style;
    }
    let mut style = slider::default(theme, status);
    style.rail.backgrounds = (CYAN.into(), EDGE.into());
    style.handle.background = match status {
        slider::Status::Active => CYAN,
        slider::Status::Hovered => BUTTON_HOVER,
        slider::Status::Dragged => TEXT,
    }
    .into();
    style.handle.border_color = FIELD;
    style.handle.border_width = 1.0;
    style.with_circular_handle(8.0)
}
fn fade(a: Color, b: Color) -> Background {
    gradient::Linear::new(iced::Radians(0.0))
        .add_stop(0.0, a)
        .add_stop(1.0, b)
        .into()
}
pub fn backdrop(t: &Theme) -> container::Style {
    // The application theme already clears the framebuffer to BG. Do not
    // rasterize a second full-window quad over the same opaque color.
    container::Style {
        text_color: Some(t.palette().text),
        ..Default::default()
    }
}
pub fn panel(t: &Theme) -> container::Style {
    if classic(t) {
        return container::Style {
            background: Some(CARD.into()),
            border: border(INK, 0.0),
            text_color: Some(INK),
            ..Default::default()
        };
    }
    container::Style {
        background: Some(PANEL.into()),
        text_color: Some(TEXT),
        border: border(EDGE, RADIUS),
        ..Default::default()
    }
}
// The opaque board and its cached margin strips supply the board surface.
// Do not paint the entire panel underneath them. Retain the perimeter.
pub fn board_panel(t: &Theme) -> container::Style {
    container::Style {
        background: None,
        ..panel(t)
    }
}
pub fn history(t: &Theme) -> container::Style {
    if classic(t) {
        return panel(t);
    }
    container::Style {
        background: Some(PANEL_BOTTOM.into()),
        border: border(EDGE, 10.0),
        text_color: Some(TEXT),
        ..Default::default()
    }
}
pub fn history_entry(t: &Theme, status: button::Status, selected: bool) -> button::Style {
    if !selected {
        let mut style = secondary(t, status);
        if status == button::Status::Active {
            style.background = None;
            style.border.width = 0.0;
        }
        return style;
    }
    let (background, edge, text_color) = if classic(t) {
        (GOLD, RED, INK)
    } else {
        (rgb(50, 41, 32), rgb(143, 114, 67), TEXT)
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: border(edge, if classic(t) { 0.0 } else { 7.0 }),
        ..Default::default()
    }
}

pub fn tab(t: &Theme, status: button::Status, selected: bool) -> button::Style {
    if !selected {
        return secondary(t, status);
    }
    let (background, text_color, edge, radius) = if classic(t) {
        (INK, CARD, INK, 0.0)
    } else {
        (rgb(30, 57, 64), CYAN, rgb(62, 109, 112), 7.0)
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: border(edge, radius),
        ..Default::default()
    }
}

pub fn scrollbar(t: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(t, status);
    style.vertical_rail.background = None;
    style.vertical_rail.scroller.background = if classic(t) { OLIVE } else { GRID_EDGE }.into();
    style
}
pub fn accent(t: &Theme) -> container::Style {
    if classic(t) {
        return container::Style {
            background: Some(INK.into()),
            ..Default::default()
        };
    }
    container::Style {
        background: Some(
            gradient::Linear::new(iced::Radians(1.57))
                .add_stop(0.0, CYAN)
                .add_stop(1.0, VIOLET)
                .into(),
        ),
        ..Default::default()
    }
}
pub fn divider(t: &Theme) -> rule::Style {
    rule::Style {
        color: if classic(t) { OLIVE } else { GRID_LINE },
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}
pub fn primary(t: &Theme, status: button::Status) -> button::Style {
    if classic(t) {
        let bg = match status {
            button::Status::Active => INK,
            button::Status::Hovered => OLIVE,
            button::Status::Pressed => GREEN,
            button::Status::Disabled => return secondary(t, status),
        };
        return button::Style {
            background: Some(bg.into()),
            text_color: CARD,
            border: border(INK, 0.0),
            ..Default::default()
        };
    }
    let (background, text_color, edge) = match status {
        button::Status::Active => (fade(BUTTON_TOP, BUTTON_BOTTOM), BUTTON_INK, CYAN),
        button::Status::Hovered => (BUTTON_HOVER.into(), BUTTON_INK, CYAN),
        button::Status::Pressed => (BUTTON_PRESSED.into(), BUTTON_INK, CYAN),
        button::Status::Disabled => (FIELD.into(), DISABLED, GRID_LINE),
    };
    button::Style {
        background: Some(background),
        text_color,
        border: border(edge, 9.0),
        ..Default::default()
    }
}
pub fn secondary(t: &Theme, status: button::Status) -> button::Style {
    if classic(t) {
        let (bg, fg, edge) = match status {
            button::Status::Active => (CARD, INK, INK),
            button::Status::Hovered => (GOLD, INK, INK),
            button::Status::Pressed => (INK, CARD, INK),
            button::Status::Disabled => (PAPER, rgb(115, 124, 111), rgb(177, 183, 170)),
        };
        return button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: border(edge, 0.0),
            ..Default::default()
        };
    }
    let (background, text_color, edge) = match status {
        button::Status::Active => (PANEL_BOTTOM, TEXT, EDGE),
        button::Status::Hovered => (rgb(36, 54, 72), CYAN, CYAN),
        button::Status::Pressed => (rgb(30, 46, 63), CYAN, CYAN),
        button::Status::Disabled => (FIELD, DISABLED, GRID_LINE),
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: border(edge, 9.0),
        ..Default::default()
    }
}
pub fn select(t: &Theme, status: pick_list::Status) -> pick_list::Style {
    if classic(t) {
        return pick_list::Style {
            text_color: INK,
            placeholder_color: OLIVE,
            handle_color: INK,
            background: CARD.into(),
            border: border(INK, 0.0),
        };
    }
    pick_list::Style {
        text_color: TEXT,
        placeholder_color: MUTED,
        handle_color: CYAN,
        background: FIELD.into(),
        border: border(
            if matches!(status, pick_list::Status::Active) {
                EDGE
            } else {
                CYAN
            },
            9.0,
        ),
    }
}
pub fn input(t: &Theme, status: text_input::Status) -> text_input::Style {
    if classic(t) {
        let mut edge = border(INK, 0.0);
        if matches!(status, text_input::Status::Focused { .. }) {
            edge.width = 2.0;
        }
        return text_input::Style {
            background: CARD.into(),
            border: edge,
            icon: INK,
            placeholder: OLIVE,
            value: INK,
            selection: GOLD,
        };
    }
    let edge = match status {
        text_input::Status::Focused { .. } | text_input::Status::Hovered => CYAN,
        _ => EDGE,
    };
    text_input::Style {
        background: FIELD.into(),
        border: border(edge, 9.0),
        icon: CYAN,
        placeholder: MUTED,
        value: if matches!(status, text_input::Status::Disabled) {
            DISABLED
        } else {
            TEXT
        },
        selection: rgb(39, 85, 134),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: Color) -> f32 {
        fn channel(v: f32) -> f32 {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }
    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn large_arena_surfaces_use_solid_opaque_fills() {
        let t = theme();
        assert_eq!(backdrop(&t).background, None);
        assert_eq!(backdrop(&t).border.width, 0.0);
        assert_eq!(t.palette().background, BG);
        assert_eq!(panel(&t).background, Some(Background::Color(PANEL)));
        assert_eq!(BG.a, 1.0);
        assert_eq!(PANEL.a, 1.0);
        assert!(matches!(
            accent(&t).background,
            Some(Background::Gradient(_))
        ));
        assert!(matches!(
            primary(&t, button::Status::Active).background,
            Some(Background::Gradient(_))
        ));
    }
    #[test]
    fn board_panel_does_not_duplicate_opaque_canvas_fill() {
        let t = theme();
        let outer = board_panel(&t);
        assert_eq!(outer.background, None);
        assert_eq!(outer.border, panel(&t).border);
        assert_eq!(outer.text_color, panel(&t).text_color);
        assert_eq!(outer.shadow.color.a, 0.0);
    }
    #[test]
    fn arena_quads_do_not_use_unclipped_shadows() {
        let t = theme();
        for style in [
            backdrop(&t),
            panel(&t),
            board_panel(&t),
            history(&t),
            accent(&t),
        ] {
            assert_eq!(style.shadow.color.a, 0.0);
        }
        for state in [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ] {
            assert_eq!(primary(&t, state).shadow.color.a, 0.0);
            assert_eq!(secondary(&t, state).shadow.color.a, 0.0);
            assert_eq!(tab(&t, state, true).shadow.color.a, 0.0);
            assert_eq!(history_entry(&t, state, true).shadow.color.a, 0.0);
        }
    }
    #[test]
    fn text_and_board_palette_contrast() {
        for c in [TEXT, MUTED, CYAN, PINK, WIN, AMBER, VIOLET] {
            assert!(contrast(c, PANEL) >= 4.5, "low foreground contrast: {c:?}");
        }
        assert!(contrast(CYAN, GRID) >= 4.5);
        assert!(contrast(PINK, GRID) >= 4.5);
        assert!(contrast(CYAN, HOVER) >= 4.5);
        assert!(contrast(AMBER, PANEL_BOTTOM) >= 4.5);
        for bg in [BUTTON_TOP, BUTTON_BOTTOM, BUTTON_HOVER, BUTTON_PRESSED] {
            assert!(contrast(BUTTON_INK, bg) >= 4.5);
        }
    }
}
