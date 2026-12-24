//! Only the display reads this filter. Scheduling always gets the original window.
use super::{
    calendar_prefs,
    layout::{line, panel},
    shell::{Dialog, Pane, Shell},
    state::Page,
    theme::Mode,
    workers::Work,
};
use crossterm::event::KeyCode::{self, *};
use ratatui::{Frame, layout::Rect, style::Color};
use scholar_core::{CalendarInfo, CalendarList, DemoCalendar, Event, Result};
use std::{collections::BTreeSet, path::PathBuf};

pub(super) enum Update {
    List(Result<CalendarList>),
    Availability(String, bool, Result<()>),
}

#[derive(Default)]
pub(super) struct Picker {
    items: Vec<CalendarInfo>,
    hidden: BTreeSet<String>,
    path: Option<PathBuf>,
    cursor: usize,
    confirm: bool,
    saving: bool,
    message: String,
}

impl Picker {
    pub(super) fn demo() -> Self {
        Self {
            items: DemoCalendar::calendars(),
            ..Self::default()
        }
    }

    pub(super) fn update(&mut self, update: Update) {
        match update {
            Update::List(Ok(list)) => {
                self.install(list.calendars, calendar_prefs::path(&list.account).ok())
            }
            Update::List(Err(e)) => {
                self.confirm = false;
                self.message = format!("Calendars unavailable. {e} Close and press r to retry.");
            }
            Update::Availability(id, value, result) => {
                self.saving = false;
                match result {
                    Ok(()) => {
                        if let Some(item) = self.items.iter_mut().find(|c| c.id == id) {
                            item.affects_availability = Some(value);
                        }
                        self.message = "ScholarCal availability updated.".into();
                    }
                    Err(e) => self.message = format!("Availability unconfirmed. {e}"),
                }
            }
        }
    }

    fn install(&mut self, items: Vec<CalendarInfo>, path: Option<PathBuf>) {
        self.confirm = false;
        self.message.clear();
        self.items = items;
        self.cursor = self.cursor.min(self.items.len().saturating_sub(1));
        if self.path != path {
            self.hidden.clear();
            self.path = path;
            match self.path.as_deref().map(calendar_prefs::load) {
                Some(Ok(ids)) => self.hidden = ids,
                _ => {
                    self.message =
                        "Could not load saved visibility. Changes may be temporary.".into()
                }
            }
        }
        // The only previously visible calendar may have been removed.
        if self.visible_count() == 0
            && let Some(item) = self.items.first()
        {
            self.hidden.remove(&item.id);
        }
        if self.items.is_empty() {
            self.message = "No calendars returned. Close and press r to refresh.".into();
        } else if self.path.is_none() {
            self.message = "No config directory. Visibility changes are temporary.".into();
        }
    }

    pub(super) fn visible(&self, event: &Event) -> bool {
        event.calendar_id.as_ref().is_none_or(|id| {
            !self.hidden.contains(id) || !self.items.iter().any(|item| item.id == *id)
        })
    }

    fn visible_count(&self) -> usize {
        self.items
            .iter()
            .filter(|c| !self.hidden.contains(&c.id))
            .count()
    }

    pub(super) fn filtered(&self) -> bool {
        self.visible_count() < self.items.len()
    }

    pub(super) fn count(&self) -> Option<String> {
        (!self.items.is_empty())
            .then(|| format!("Calendars {}/{}", self.visible_count(), self.items.len()))
    }

    fn change(&mut self, key: KeyCode, demo: bool) {
        let id = &self.items[self.cursor].id;
        match key {
            Char('a') => self.hidden.clear(),
            Char('n') => {
                self.hidden = self
                    .items
                    .iter()
                    .filter(|c| c.id != *id)
                    .map(|c| c.id.clone())
                    .collect()
            }
            Char(' ') => {
                if !self.hidden.remove(id) {
                    if self.visible_count() <= 1 {
                        self.message = "Keep at least one calendar visible.".into();
                        return;
                    }
                    self.hidden.insert(id.clone());
                }
            }
            _ => return,
        }
        if !demo
            && !matches!(
                self.path
                    .as_deref()
                    .map(|path| calendar_prefs::save(path, &self.hidden)),
                Some(Ok(()))
            )
        {
            self.message = "Could not save. Visibility changed for this session only.".into();
        }
    }
}

impl Shell {
    pub(super) fn picker_key(&mut self, key: KeyCode) {
        let picker = &mut self.calendar.picker;
        if picker.confirm {
            if matches!(key, Esc | Char('n' | 'N')) {
                picker.confirm = false;
            } else if matches!(key, Char('y' | 'Y')) {
                picker.confirm = false;
                let item = &picker.items[picker.cursor];
                if let Some(affects) = item.affects_availability
                    && !self.readonly
                    && !self.demo
                {
                    picker.saving = self.send.as_ref().is_some_and(|tx| {
                        tx.try_send(Work::Availability(item.id.clone(), !affects))
                            .is_ok()
                    });
                    if !picker.saving {
                        picker.message = "Worker busy. Try again.".into();
                    }
                }
            }
            return;
        }
        if matches!(key, Esc | Enter) {
            self.dialog = Dialog::None;
            return;
        }
        if picker.items.is_empty() {
            return;
        }
        picker.message.clear();
        match key {
            Up | BackTab => picker.cursor = picker.cursor.saturating_sub(1),
            Down | Tab => picker.cursor = (picker.cursor + 1).min(picker.items.len() - 1),
            Char(' ' | 'a' | 'n') => {
                picker.change(key, self.demo);
                self.calendar.selected = 0;
                if matches!(self.calendar.page, Page::Detail) {
                    self.calendar.page = Page::Browse;
                }
            }
            Char('v')
                if !picker.saving
                    && !self.demo
                    && picker.items[picker.cursor].affects_availability.is_some() =>
            {
                if self.readonly {
                    picker.message = "Read only. Enable writes in Settings (Ctrl+G) first.".into();
                } else {
                    picker.confirm = true;
                }
            }
            _ => {}
        }
    }
}

pub(super) fn draw(f: &mut Frame, screen: Rect, s: &Shell) {
    let p = &s.calendar.picker;
    let width = (screen.width - 8).clamp(72, 84);
    let height = (p.items.len().clamp(4, 24) as u16 + 9).min(screen.height - 4);
    let dialog = Rect::new(
        screen.x + screen.width / 2 - width / 2,
        (screen.height - height) / 2,
        width,
        height,
    );
    let a = panel(f, dialog, s, " Choose calendars ", Pane::Main);
    let theme = s.theme;
    let rows = (a.height - 7) as usize;
    let start = (p.cursor + 1).saturating_sub(rows);
    let availability = p.items.iter().any(|c| c.affects_availability.is_some());
    let column = |left, width| Rect::new(a.x + left, a.y, width, a.height);
    let right = a.width - 22;
    let color = if availability { right } else { a.width - 1 } - 10;
    let role = color - 10;
    let title = p.count().unwrap_or_default();
    line(
        f,
        a,
        0,
        format!("  {title}    Checkboxes only change what you see here."),
        theme.muted(),
    );
    line(f, a, 2, "       Calendar", theme.muted());
    line(f, column(role, 9), 2, "Role", theme.muted());
    line(f, column(color, 9), 2, "Color", theme.muted());
    if availability {
        line(f, column(right, 21), 2, "Availability", theme.muted());
    }
    for (i, item) in p.items.iter().enumerate().skip(start).take(rows) {
        let y = 3 + (i - start) as u16;
        let (mark, style) = if i == p.cursor {
            (">", theme.accent())
        } else {
            (" ", theme.base(false))
        };
        let check = if p.hidden.contains(&item.id) {
            ' '
        } else {
            'x'
        };
        line(
            f,
            column(0, role - 1),
            y,
            format!(" {mark} [{check}] {}", item.name),
            style,
        );
        line(
            f,
            column(role, 9),
            y,
            item.role.as_deref().unwrap_or_default(),
            style,
        );
        if let Some(hex) = &item.color {
            let mut swatch = theme.muted();
            if theme.mode == Mode::Rgb
                && let Ok(rgb) = hex.parse::<Color>()
            {
                swatch = swatch.fg(rgb);
            }
            line(f, column(color, 9), y, hex, swatch);
        }
        if let Some(affects) = item.affects_availability {
            line(
                f,
                column(right, 21),
                y,
                if affects {
                    "affects availability"
                } else {
                    "agent"
                },
                style,
            );
        }
    }
    let y = a.height - 3;
    if p.confirm {
        let item = &p.items[p.cursor];
        let action = if item.affects_availability == Some(true) {
            "Stop blocking"
        } else {
            "Block"
        };
        line(
            f,
            a,
            y,
            format!("  {action} your time in ScholarCal for {}?", item.name),
            theme.warn(),
        );
        line(
            f,
            a,
            y + 1,
            "  y Confirm availability change    n/Esc Cancel",
            theme.accent(),
        );
        return;
    }
    if p.saving {
        line(f, a, y, "  Updating availability...", theme.muted());
    } else if !p.message.is_empty() {
        line(f, a, y, format!("  {}", p.message), theme.warn());
    } else if p.items.is_empty() {
        let message = match &s.calendar.page {
            Page::Failed(e) => e.to_string(),
            _ => "Loading calendars...".into(),
        };
        line(f, a, y, format!("  {message}"), theme.muted());
    } else {
        let hint = if p.items[p.cursor].affects_availability.is_some() {
            "    v Change availability"
        } else {
            ""
        };
        line(
            f,
            a,
            y,
            format!(
                "  Up/Down select    {}/{}{hint}",
                p.cursor + 1,
                p.items.len()
            ),
            theme.muted(),
        );
    }
    line(
        f,
        a,
        y + 1,
        "  Space toggle    a All    n Only current    Enter/Esc Close",
        theme.accent(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::theme::Theme;
    use ratatui::{Terminal, backend::TestBackend};
    use std::sync::mpsc;

    #[test]
    fn restart_keeps_ids_and_shows_new_calendars() {
        let dir = tempfile::tempdir().unwrap();
        let path = Some(dir.path().join("visibility.json"));
        let mut items = DemoCalendar::calendars();
        let new = items.pop().unwrap();
        let mut picker = Picker::default();
        picker.install(items.clone(), path.clone());
        picker.change(Char(' '), false);
        drop(picker);

        let mut restored = Picker::default();
        items.reverse();
        items[1].name = "Renamed".into();
        items.push(new);
        restored.install(items.clone(), path.clone());
        assert_eq!(restored.visible_count(), 2);
        assert!(restored.hidden.contains("personal"));
        restored.install(vec![items.remove(1)], path);
        assert_eq!(restored.visible_count(), 1);
    }

    #[test]
    fn scrolls_to_last_calendar_and_limits_availability_to_supplied_flags() {
        let mut s = Shell::new(
            true,
            Theme {
                mode: Mode::Plain,
                day: false,
            },
            chrono::Local::now().date_naive(),
            false,
        );
        s.dialog = Dialog::Calendars;
        s.demo = false;
        let items = (0..40)
            .map(|i| CalendarInfo {
                id: format!("connected-{i}"),
                name: format!("Calendar {i}"),
                role: None,
                color: None,
                affects_availability: match i {
                    38 => Some(true),
                    39 => Some(false),
                    _ => None,
                },
            })
            .collect();
        let dir = tempfile::tempdir().unwrap();
        s.calendar
            .picker
            .install(items, Some(dir.path().join("calendars.json")));
        let (tx, rx) = mpsc::sync_channel(1);
        s.send = Some(tx);
        for _ in 0..42 {
            s.picker_key(Down);
        }
        s.picker_key(Char('n'));
        assert!(rx.try_recv().is_err());
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| draw(f, f.area(), &s)).unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("> [x] Calendar 39"));
        assert!(text.contains("40/40"));
        assert_eq!(text.matches("affects availability").count(), 1);
        assert_eq!(text.matches("agent").count(), 1);
    }

    #[test]
    fn availability_requires_server_flag_writes_and_confirmation() {
        let mut s = Shell::new(
            true,
            Theme {
                mode: Mode::Plain,
                day: false,
            },
            chrono::Local::now().date_naive(),
            false,
        );
        let (tx, rx) = mpsc::sync_channel(1);
        s.send = Some(tx);
        s.demo = false;
        s.picker_key(Char('v'));
        assert!(!s.calendar.picker.confirm);
        s.calendar.picker.items[0].affects_availability = Some(true);
        s.picker_key(Char('v'));
        assert!(!s.calendar.picker.confirm);
        s.readonly = false;
        s.picker_key(Char('v'));
        assert!(s.calendar.picker.confirm);
        s.picker_key(Esc);
        assert!(rx.try_recv().is_err());
        s.picker_key(Char('v'));
        s.picker_key(Char('y'));
        let Work::Availability(id, value) = rx.try_recv().unwrap() else {
            panic!("wrong operation")
        };
        assert_eq!(id, "personal");
        assert!(!value);
        assert_eq!(s.calendar.picker.items[0].affects_availability, Some(true));
        s.calendar.picker.update(Update::Availability(
            id.clone(),
            value,
            Err(scholar_core::Error::WriteDenied),
        ));
        assert_eq!(s.calendar.picker.items[0].affects_availability, Some(true));
        s.calendar
            .picker
            .update(Update::Availability(id, value, Ok(())));
        assert_eq!(s.calendar.picker.items[0].affects_availability, Some(false));
        assert!(!s.calendar.picker.filtered());
    }
}
