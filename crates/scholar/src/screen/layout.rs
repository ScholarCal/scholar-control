use super::{brand, draw, inspector, shell::*, sidebar, theme::*};
use ratatui::prelude::Stylize;
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    text::Line,
    widgets::{Block, BorderType, Clear, Paragraph},
};
pub fn line(f: &mut Frame, a: Rect, y: u16, text: impl Into<String>, style: Style) {
    if y < a.height {
        f.render_widget(
            Line::styled(text.into(), style),
            Rect::new(a.x, a.y + y, a.width, 1),
        )
    }
}
pub fn panel(f: &mut Frame, a: Rect, s: &Shell, title: &str, pane: Pane) -> Rect {
    f.render_widget(Clear, a);
    let active = s.pane == pane;
    let block = Block::bordered()
        .title(if active {
            format!(">{title}")
        } else {
            title.into()
        })
        .border_type(if s.theme.ascii() {
            BorderType::Plain
        } else {
            BorderType::Rounded
        })
        .style(s.theme.base(pane != Pane::Main))
        .border_style(if active {
            s.theme.accent()
        } else {
            s.theme.muted()
        });
    let inner = block.inner(a);
    f.render_widget(block, a);
    if s.theme.ascii() {
        for x in a.left()..a.right() {
            for y in [a.top(), a.bottom() - 1] {
                let c = &mut f.buffer_mut()[(x, y)];
                if c.symbol() == "─" {
                    c.set_char('-');
                } else if "┌┐└┘".contains(c.symbol()) {
                    c.set_char('+');
                }
            }
        }
        for y in inner.top()..inner.bottom() {
            for x in [a.left(), a.right() - 1] {
                f.buffer_mut()[(x, y)].set_char('|');
            }
        }
    }
    inner
}
fn home(f: &mut Frame, a: Rect, s: &Shell) {
    let large = a.width >= 78 && a.height >= 32;
    let n = if large { 36 } else { 20 };
    let top = (a.height - if large { 29 } else { 16 }) / 2;
    let x = if large {
        (a.width - n) / 2
    } else {
        (a.width - 56) / 2
    };
    if s.drafts[s.tab].is_empty() {
        brand::paint(f, Rect::new(a.x + x, a.y + top, n, n / 2), s.theme, s.frame)
    }
    let left = if large { (a.width - 32) / 2 } else { x + 23 };
    let text = Rect::new(
        a.x + left,
        a.y + top + if large { 19 } else { 2 },
        a.width - left,
        7,
    );
    line(f, text, 0, "ScholarCal", s.theme.accent());
    line(
        f,
        text,
        1,
        "What would you like to plan?",
        s.theme.base(false).bold(),
    );
    line(f, text, 3, "[ Check lanes ]   Enter", s.theme.accent());
    line(
        f,
        text,
        4,
        "Calendar and commands   Ctrl+K",
        s.theme.muted(),
    );
    let y = a.height - 4;
    line(
        f,
        a,
        y - 1,
        format!(
            "   Local draft  /  Chat {}  /  {}",
            s.tab + 1,
            if s.readonly { "Read only" } else { "Writes on" }
        ),
        s.theme.muted(),
    );
    inspector::input(f, a, y, &s.drafts[s.tab], s);
}
pub fn draw(f: &mut Frame, s: &mut Shell) {
    let a = f.area();
    if a.width < 80 || a.height < 24 {
        f.render_widget(Paragraph::new("Resize to 80x24 or larger. q Quit"), a);
        return;
    }
    let wide = a.width >= 132;
    let center = if wide {
        Rect::new(28, 0, a.width - 70, a.height)
    } else {
        a
    };
    let title = format!(
        " {:?} {}  F2 Menu   Ctrl+K Search   F3 Lanes / Today ",
        s.view,
        if s.demo { "[demo]" } else { "" }
    );
    let inner = panel(f, center, s, &title, Pane::Main);
    let body = Rect {
        height: inner.height - 2,
        ..inner
    };
    let mut footer = " F2 Menu    Ctrl+K Search    F3 Lanes    F1 Help    Ctrl+C Quit";
    match s.view {
        View::Home => {
            let c = &s.chats[s.tab];
            if c.log.is_empty()
                && c.review.is_none()
                && s.drafts[s.tab].is_empty()
                && c.focus == 0
                && c.target.is_empty()
                && !s.overlap
            {
                home(f, body, s);
                line(
                    f,
                    body,
                    body.height - 1,
                    format!(
                        " [Coordinator] [Model default] [Effort auto] [{}]  Tab controls",
                        if s.readonly { "Read only" } else { "Writes on" }
                    ),
                    s.theme.muted(),
                )
            } else {
                super::composer::draw(f, body, s);
                footer = " Enter review  Esc interrupt  F5 Retry  Ctrl+K Search  Ctrl+C Quit"
            }
        }
        View::Calendar => {
            s.calendar.scroll =
                draw::inside(f, &s.calendar, s.demo, s.theme.mode != Mode::Plain, body);
        }
        View::Lanes => {
            inspector::lanes(f, body, s);
            footer = " Up/Down select    Enter action    Ctrl+G Settings    q Quit"
        }
        View::Settings => {
            line(
                f,
                body,
                2,
                format!(
                    "  Enter   {}  (toggle)",
                    if s.readonly { "Read only" } else { "Writes on" }
                ),
                s.theme.accent(),
            );
            line(
                f,
                body,
                4,
                format!("  t       Theme  {}", s.theme.name()),
                s.theme.muted(),
            );
            line(
                f,
                body,
                5,
                format!(
                    "  o       Schedule over clashes [{}]",
                    if s.overlap { "ON" } else { "off" }
                ),
                s.theme.warn(),
            );
            line(f, body, 6, "  Esc     Home", s.theme.muted());
            line(
                f,
                body,
                8,
                "  Coordinator uses your Hermes agent and its tools.",
                s.theme.warn(),
            );
            line(
                f,
                body,
                9,
                "  Enable writes to send live Coordinator messages.",
                s.theme.muted(),
            );
        }
        View::Inbox => {
            footer = " Up/Down select   Enter open or reconnect   r refresh   Esc back";
            super::inbox::draw(f, body, s);
        }
    }
    line(f, inner, inner.height - 2, &s.message, s.theme.warn());
    line(f, inner, inner.height - 1, footer, s.theme.muted());
    if wide || s.pane == Pane::Nav {
        sidebar::draw(f, Rect::new(0, 0, 28, a.height), s)
    }
    if wide || s.pane == Pane::Side {
        inspector::draw(f, Rect::new(a.width - 42, 0, 42, a.height), s)
    }
    if s.dialog == Dialog::Calendars {
        super::picker::draw(f, center, s);
    } else if matches!(s.dialog, Dialog::Help | Dialog::Jump) {
        super::shortcuts::draw(f, a, s);
    } else if s.dialog != Dialog::None {
        inspector::dialog(
            f,
            Rect::new(center.x + 2, 3, center.width - 4, center.height - 6),
            s,
        )
    }
}
