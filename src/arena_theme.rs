//! Neon Arena visual tokens and widget styles. No engine or I/O code.
use iced::{gradient, theme, Background, Border, Color, Font, Theme};
use iced::widget::{button, container, pick_list, rule, slider, text_input};

const fn rgb(r:u8,g:u8,b:u8)->Color {
    Color { r:r as f32/255.0, g:g as f32/255.0, b:b as f32/255.0, a:1.0 }
}
pub fn alpha(c:Color,a:f32)->Color { Color { a,..c } }
pub const BG:Color=rgb(8,15,36);
pub const PANEL:Color=rgb(16,32,61);
pub const PANEL_BOTTOM:Color=rgb(11,23,44);
pub const EDGE:Color=rgb(53,108,164);
pub const GRID:Color=rgb(14,27,49);
pub const GRID_LINE:Color=rgb(51,80,116);
pub const GRID_EDGE:Color=rgb(102,147,192);
pub const FIELD:Color=rgb(12,25,48);
pub const HOVER:Color=rgb(18,68,91);
pub const BADGE:Color=rgb(49,29,78);
pub const TEXT:Color=rgb(232,246,255);
pub const MUTED:Color=rgb(173,199,229);
pub const CYAN:Color=rgb(65,233,255);
pub const PINK:Color=rgb(255,126,236);
pub const VIOLET:Color=rgb(218,145,255);
pub const WIN:Color=rgb(121,255,198);
pub const AMBER:Color=rgb(255,202,104);
pub const BUTTON_TOP:Color=rgb(43,202,243);
pub const BUTTON_BOTTOM:Color=rgb(77,175,250);
pub const BUTTON_INK:Color=rgb(5,24,46);
pub const BUTTON_HOVER:Color=rgb(117,238,255);
pub const BUTTON_PRESSED:Color=rgb(61,175,235);
pub const DISABLED:Color=rgb(116,139,170);
pub const RADIUS:f32=12.0;

pub fn theme()->Theme {
    Theme::custom("Neon Arena",theme::Palette {
        background:BG,text:TEXT,primary:CYAN,success:WIN,warning:AMBER,danger:PINK,
    })
}
pub fn bold()->Font {
    Font { weight:iced::font::Weight::Bold,..Font::with_name("Fira Sans") }
}
pub fn side_color(side:caro_iced::board::Side)->Color {
    match side { caro_iced::board::Side::X=>CYAN,caro_iced::board::Side::O=>PINK }
}
fn border(color:Color,r:f32)->Border {
    Border { color,width:1.0,radius:r.into() }
}
pub fn depth_slider(theme:&Theme,status:slider::Status)->slider::Style {
    let mut style=slider::default(theme,status);
    style.rail.backgrounds=(CYAN.into(),EDGE.into());
    style.handle.background=match status {
        slider::Status::Active=>CYAN,
        slider::Status::Hovered=>BUTTON_HOVER,
        slider::Status::Dragged=>TEXT,
    }.into();
    style.handle.border_color=FIELD;
    style.handle.border_width=1.0;
    style.with_circular_handle(8.0)
}
fn fade(a:Color,b:Color)->Background {
    gradient::Linear::new(iced::Radians(0.0)).add_stop(0.0,a).add_stop(1.0,b).into()
}
pub fn backdrop(_: &Theme)->container::Style {
    // The application theme already clears the framebuffer to BG. Do not
    // rasterize a second full-window quad over the same opaque color.
    container::Style { text_color:Some(TEXT),..Default::default() }
}
pub fn panel(_: &Theme)->container::Style {
    container::Style {
        background:Some(PANEL.into()),text_color:Some(TEXT),
        // CPU Tiny-Skia quad shadows can paint beyond the dirty-region clip.
        // Use an opaque luminous edge; the board's cached stroke halos remain.
        border:Border { width:1.5,..border(GRID_EDGE,RADIUS) },..Default::default()
    }
}
// The opaque board and its cached margin strips supply the board surface.
// Do not paint the entire panel underneath them. Retain the perimeter.
pub fn board_panel(t: &Theme)->container::Style {
    container::Style { background:None,..panel(t) }
}
pub fn footer(_: &Theme)->container::Style {
    container::Style {
        background:Some(PANEL_BOTTOM.into()),border:border(EDGE,10.0),
        text_color:Some(MUTED),..Default::default()
    }
}
pub fn badge(_: &Theme)->container::Style {
    container::Style { background:Some(BADGE.into()),
        border:border(PINK,14.0),text_color:Some(PINK),..Default::default() }
}
pub fn history(_: &Theme)->container::Style {
    container::Style { background:Some(PANEL_BOTTOM.into()),
        border:border(EDGE,10.0),text_color:Some(TEXT),..Default::default() }
}
pub fn info(_: &Theme)->container::Style {
    container::Style { background:Some(rgb(10,65,99).into()),
        border:border(CYAN,20.0),text_color:Some(CYAN),..Default::default() }
}
pub fn accent(_: &Theme)->container::Style {
    container::Style { background:Some(gradient::Linear::new(iced::Radians(1.57))
        .add_stop(0.0,CYAN).add_stop(1.0,VIOLET).into()),..Default::default() }
}
pub fn divider(_: &Theme)->rule::Style {
    rule::Style { color:GRID_LINE,radius:0.0.into(),fill_mode:rule::FillMode::Full,snap:true }
}
pub fn primary(_: &Theme,status:button::Status)->button::Style {
    let (background,text_color,edge)=match status {
        button::Status::Active=>(fade(BUTTON_TOP,BUTTON_BOTTOM),BUTTON_INK,CYAN),
        button::Status::Hovered=>(BUTTON_HOVER.into(),BUTTON_INK,CYAN),
        button::Status::Pressed=>(BUTTON_PRESSED.into(),BUTTON_INK,CYAN),
        button::Status::Disabled=>(FIELD.into(),DISABLED,GRID_LINE),
    };
    button::Style { background:Some(background),text_color,border:border(edge,9.0),..Default::default() }
}
pub fn secondary(_: &Theme,status:button::Status)->button::Style {
    let (background,text_color,edge)=match status {
        button::Status::Active=>(PANEL_BOTTOM,TEXT,EDGE),
        button::Status::Hovered=>(rgb(28,57,93),CYAN,CYAN),
        button::Status::Pressed=>(rgb(20,45,75),CYAN,CYAN),
        button::Status::Disabled=>(FIELD,DISABLED,GRID_LINE),
    };
    button::Style { background:Some(background.into()),text_color,border:border(edge,9.0),..Default::default() }
}
pub fn select(_: &Theme,status:pick_list::Status)->pick_list::Style {
    pick_list::Style { text_color:TEXT,placeholder_color:MUTED,handle_color:CYAN,background:FIELD.into(),
        border:border(if matches!(status,pick_list::Status::Active){EDGE}else{CYAN},9.0) }
}
pub fn input(_: &Theme,status:text_input::Status)->text_input::Style {
    let edge=match status { text_input::Status::Focused{..}|text_input::Status::Hovered=>CYAN,_=>EDGE };
    text_input::Style { background:FIELD.into(),border:border(edge,9.0),icon:CYAN,
        placeholder:MUTED,value:if matches!(status,text_input::Status::Disabled){DISABLED}else{TEXT},
        selection:rgb(39,85,134) }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c:Color)->f32 {
        fn channel(v:f32)->f32 { if v<=0.04045 {v/12.92} else {((v+0.055)/1.055).powf(2.4)} }
        0.2126*channel(c.r)+0.7152*channel(c.g)+0.0722*channel(c.b)
    }
    fn contrast(a:Color,b:Color)->f32 {
        let (a,b)=(luminance(a),luminance(b));
        (a.max(b)+0.05)/(a.min(b)+0.05)
    }
    #[test]
    fn large_arena_surfaces_use_solid_opaque_fills() {
        let t=theme();
        assert_eq!(backdrop(&t).background,None);
        assert_eq!(backdrop(&t).border.width,0.0);
        assert_eq!(t.palette().background,BG);
        assert_eq!(panel(&t).background,Some(Background::Color(PANEL)));
        assert_eq!(BG.a,1.0);
        assert_eq!(PANEL.a,1.0);
        assert!(matches!(accent(&t).background,Some(Background::Gradient(_))));
        assert!(matches!(primary(&t,button::Status::Active).background,Some(Background::Gradient(_))));
    }
    #[test]
    fn board_panel_does_not_duplicate_opaque_canvas_fill() {
        let t=theme();
        let outer=board_panel(&t);
        assert_eq!(outer.background,None);
        assert_eq!(outer.border,panel(&t).border);
        assert_eq!(outer.text_color,panel(&t).text_color);
        assert_eq!(outer.shadow.color.a,0.0);
    }
    #[test]
    fn arena_quads_do_not_use_unclipped_shadows() {
        let t=theme();
        for style in [backdrop(&t),panel(&t),board_panel(&t),footer(&t),badge(&t),history(&t),info(&t),accent(&t)] {
            assert_eq!(style.shadow.color.a,0.0);
        }
        for state in [button::Status::Active,button::Status::Hovered,button::Status::Pressed,button::Status::Disabled] {
            assert_eq!(primary(&t,state).shadow.color.a,0.0);
            assert_eq!(secondary(&t,state).shadow.color.a,0.0);
        }
    }
    #[test]
    fn text_and_board_palette_contrast() {
        for c in [TEXT,MUTED,CYAN,PINK,WIN,AMBER,VIOLET] {
            assert!(contrast(c,PANEL)>=4.5,"low foreground contrast: {c:?}");
        }
        assert!(contrast(CYAN,GRID)>=4.5);
        assert!(contrast(PINK,GRID)>=4.5);
        assert!(contrast(PINK,BADGE)>=4.5);
        assert!(contrast(CYAN,HOVER)>=4.5);
        assert!(contrast(AMBER,PANEL_BOTTOM)>=4.5);
        for bg in [BUTTON_TOP,BUTTON_BOTTOM,BUTTON_HOVER,BUTTON_PRESSED] {
            assert!(contrast(BUTTON_INK,bg)>=4.5);
        }
    }
}
