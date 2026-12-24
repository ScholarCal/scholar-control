use super::{brand, layout::*, palette, shell::*};
use ratatui::{Frame, layout::Rect};
pub fn draw(f: &mut Frame, a: Rect, s: &Shell) {
    let a = panel(f, a, s, " F2 Menu ", Pane::Nav);
    brand::paint(f, Rect::new(a.x + 1, a.y + 1, 6, 3), s.theme, brand::STILL);
    line(
        f,
        Rect::new(a.x + 9, a.y, a.width - 9, a.height),
        2,
        "ScholarCal",
        s.theme.accent(),
    );
    let items = palette::menu(s);
    let capacity = (a.height - 10) as usize;
    let skip = (s.nav + 1)
        .saturating_sub(capacity)
        .min((items.len() - 2).saturating_sub(capacity));
    for (i, item) in items.iter().enumerate() {
        let y = if i >= items.len() - 2 {
            a.height - 1 - (items.len() - i) as u16
        } else if i >= skip && i < skip + capacity {
            6 + (i - skip) as u16
        } else {
            continue;
        };
        let active = i == s.nav && s.pane == Pane::Nav;
        line(
            f,
            a,
            y,
            format!(" {} {}", if active { ">" } else { " " }, item.label(s)),
            if active {
                s.theme.accent()
            } else {
                s.theme.base(true)
            },
        );
    }
}
