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
        let hint = item.hint();
        let width = hint.len() as u16;
        let style = if active {
            s.theme.accent()
        } else {
            s.theme.base(true)
        };
        let label = Rect {
            width: a.width - width - 1,
            ..a
        };
        let keys = Rect {
            x: a.right() - width,
            width,
            ..a
        };
        line(
            f,
            label,
            y,
            format!("{}{}", if active { ">" } else { " " }, item.name(s)),
            style,
        );
        line(
            f,
            keys,
            y,
            hint,
            if active { style } else { s.theme.muted() },
        );
    }
}
