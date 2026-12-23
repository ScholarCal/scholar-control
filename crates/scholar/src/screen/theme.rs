use ratatui::prelude::Stylize;
use ratatui::style::{Color, Style};
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Rgb,
    Braille,
    Ascii,
    Plain,
}
#[derive(Clone, Copy)]
pub struct Theme {
    pub mode: Mode,
    pub day: bool,
}
impl Theme {
    pub fn detect() -> Self {
        let mode = if std::env::var_os("NO_COLOR").is_some() {
            Mode::Plain
        } else if std::env::var("TERM").is_ok_and(|t| t == "dumb")
            || std::env::var("LC_ALL").is_ok_and(|s| s == "C")
        {
            Mode::Ascii
        } else if std::env::var("COLORTERM")
            .is_ok_and(|v| matches!(v.as_str(), "truecolor" | "24bit"))
            || std::env::var_os("WT_SESSION").is_some()
        {
            Mode::Rgb
        } else {
            Mode::Braille
        };
        Self { mode, day: false }
    }
    pub fn ascii(self) -> bool {
        matches!(self.mode, Mode::Plain | Mode::Ascii)
    }
    pub fn name(self) -> &'static str {
        if self.day { "Daylight" } else { "Midnight" }
    }
    fn color(self, i: usize) -> Color {
        use Color::*;
        match self.mode {
            Mode::Plain => Reset,
            Mode::Rgb => {
                let colors = if self.day {
                    [0xf7f9fc, 0xffffff, 0x182338, 0x485a73, 0x005b91, 0x854300]
                } else {
                    [0x0b1220, 0x121e32, 0xe6edf7, 0xa4b5cf, 0x78d9ff, 0xffd088]
                };
                let [_, r, g, b] = u32::to_be_bytes(colors[i]);
                Rgb(r, g, b)
            }
            _ if self.day => [White, White, Black, DarkGray, Blue, Red][i],
            _ => [Black, Black, White, Gray, Cyan, Yellow][i],
        }
    }
    pub fn base(self, panel: bool) -> Style {
        Style::default()
            .fg(self.color(2))
            .bg(self.color(panel as usize))
    }
    pub fn accent(self) -> Style {
        Style::default().fg(self.color(4)).bold()
    }
    pub fn muted(self) -> Style {
        Style::default().fg(self.color(3))
    }
    pub fn warn(self) -> Style {
        Style::default().fg(self.color(5))
    }
}
