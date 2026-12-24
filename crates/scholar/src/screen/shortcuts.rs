use super::{
    layout::{line, panel},
    palette::Action,
    shell::*,
    state::Page,
};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
use ratatui::{Frame, layout::Rect};

// A prefix plus an ordinary digit survives terminals that drop Ctrl+digit.
const CONTROL: &[(char, Action)] = &[
    ('n', Action::New),
    ('k', Action::Search),
    ('o', Action::Calendar),
    ('l', Action::Lanes),
    ('e', Action::Inbox),
    ('g', Action::Settings),
    ('t', Action::Theme),
    ('p', Action::Jump),
];

impl Action {
    pub fn hint(self) -> String {
        if let Some((key, _)) = CONTROL.iter().find(|(_, a)| *a == self) {
            return format!("Ctrl+{}", key.to_ascii_uppercase());
        }
        match self {
            Self::Tab(i @ 0..=8) => format!("Ctrl+P {}", i + 1),
            Self::Tab(_) => "Ctrl+K".into(),
            Self::Help => "F1 / ?".into(),
            Self::ChooseCalendars => "c in Calendar".into(),
            Self::Menu => "F2".into(),
            Self::Inspector => "F3".into(),
            Self::Cycle => "F6".into(),
            Self::Quit => "Ctrl+C".into(),
            Self::Newline => "Shift+Enter".into(),
            _ => String::new(),
        }
    }
}

impl Shell {
    pub(super) fn shortcut(&self, event: KeyEvent) -> Option<Action> {
        // Do not dismiss a confirmation, search or text prompt by navigating.
        if !matches!(self.dialog, Dialog::None | Dialog::Help | Dialog::Jump) {
            return None;
        }
        if let Char(ch) = event.code
            && event.modifiers.contains(KeyModifiers::CONTROL)
        {
            return CONTROL
                .iter()
                .find_map(|(key, a)| ch.eq_ignore_ascii_case(key).then_some(*a));
        }
        if self.dialog != Dialog::None {
            return None;
        }
        let chat = &self.chats[self.tab];
        let typing = self.pane == Pane::Main
            && match self.view {
                View::Home => chat.focus == 0 && chat.review.is_none(),
                View::Calendar => matches!(self.calendar.page, Page::Edit(_)),
                _ => false,
            };
        match event.code {
            F(1) => Some(Action::Help),
            F(2) => Some(Action::Menu),
            F(3) => Some(Action::Inspector),
            F(6) => Some(Action::Cycle),
            Char('?') if !typing => Some(Action::Help),
            Char('c')
                if self.view == View::Calendar
                    && self.pane == Pane::Main
                    && !typing
                    && event.modifiers.is_empty() =>
            {
                Some(Action::ChooseCalendars)
            }
            Char(digit @ '1'..='9') if !typing && event.modifiers.is_empty() => {
                let i = digit as usize - '1' as usize;
                (i < self.chats.len()).then_some(Action::Tab(i))
            }
            _ => None,
        }
    }
}

pub(super) fn draw(f: &mut Frame, area: Rect, s: &Shell) {
    let jump = s.dialog == Dialog::Jump;
    let (width, height) = if jump { (48, 6) } else { (70, 22) };
    let box_area = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let a = panel(
        f,
        box_area,
        s,
        if jump {
            " Go to chat "
        } else {
            " Keyboard shortcuts "
        },
        Pane::Main,
    );
    if jump {
        line(
            f,
            a,
            1,
            format!("  Press 1-{} to open a chat.", s.chats.len().min(9)),
            s.theme.accent(),
        );
        line(
            f,
            a,
            2,
            "  Ctrl+K search all chats    Esc cancel",
            s.theme.muted(),
        );
        return;
    }
    for (row, (left, right)) in [
        ("NAVIGATION", "WORKSPACE"),
        ("Ctrl+N   New chat", "F2       Menu"),
        ("Ctrl+K   Search", "F3       Lanes / Today"),
        ("Ctrl+O   Calendar", "F6       Cycle panes"),
        ("Ctrl+L   Lanes", "F1 / ?   Shortcuts"),
        ("Ctrl+E   Jobs / Inbox", "F5       Review chat retry"),
        ("Ctrl+G   Settings", "Esc      Back / interrupt"),
        ("Ctrl+T   Switch theme", "Ctrl+C   Quit"),
        ("Ctrl+P   Then 1-9 for chat", "q        Quit outside input"),
        ("", ""),
        ("CHAT", "CALENDAR AND LANES"),
        ("Enter       Send / review", "Arrows   Select day or item"),
        ("Shift+Enter New line", "Enter    Details / action"),
        ("Ctrl+J      New line", "r        Refresh"),
        ("Ctrl+U      Clear draft", "a        Add event"),
        ("Tab / Shift+Tab   Controls", "e        Draft a lane job"),
        ("PgUp / PgDn       Scroll", "y        Confirm review"),
        ("End         Follow output", "n / Esc  Cancel review"),
        ("", "c        Choose calendars"),
    ]
    .into_iter()
    .enumerate()
    {
        let style = if row == 0 || row == 10 {
            s.theme.accent()
        } else {
            s.theme.base(false)
        };
        line(f, a, row as u16, format!("  {left:<33}{right}"), style);
    }
    line(
        f,
        a,
        19,
        "  ? and 1-9 stay literal while typing.    Esc to close",
        s.theme.muted(),
    );
}
