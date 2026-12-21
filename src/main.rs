#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod arena_theme;
mod locale;
mod provider;
mod ui_board;
mod utc_date;

use app::Game;
use caro_iced::board;
use iced::{Font, Size};

fn main() -> iced::Result {
    iced::application(Game::load, Game::update, Game::view)
        .title("CARO")
        .theme(Game::theme)
        .subscription(Game::subscription)
        .default_font(Font::with_name("Fira Sans"))
        .window(iced::window::Settings {
            size: Size::new(1200.0, 840.0),
            min_size: Some(Size::new(900.0, 620.0)),
            ..Default::default()
        })
        .centered()
        .run()
}
