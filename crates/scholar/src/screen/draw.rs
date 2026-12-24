use super::state::{Job, Page, State};
use chrono::Days;
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};
use scholar_core::Event;

fn row(event: &Event) -> String {
    format!(
        "{}-{}  {}",
        event.start.format("%R"),
        event.end.format("%R"),
        event.title
    )
}

fn browse(f: &mut Frame, area: Rect, s: &State, accent: Style) {
    let [week, agenda] = Layout::horizontal([Length(23), Min(1)]).areas(area);
    let days = (0..7)
        .map(|i| {
            let date = s.first + Days::new(i);
            let count = s
                .visible_events()
                .filter(|e| e.start.date_naive() == date)
                .count();
            let active = i as usize == s.day;
            let mark = if active { ">" } else { " " };
            Line::styled(
                format!("{mark} {}  {count:>3}", date.format("%a %b %d")),
                if active { accent } else { Style::default() },
            )
        })
        .collect::<Vec<_>>();
    f.render_widget(
        Paragraph::new(days).block(Block::bordered().title(" Week / events ")),
        week,
    );
    let capacity = agenda.height.saturating_sub(2) as usize;
    let skip = (s.selected + 1).saturating_sub(capacity);
    let mut rows = s
        .events()
        .enumerate()
        .skip(skip)
        .take(capacity)
        .map(|(i, e)| {
            if i == s.selected {
                Line::styled(format!("> {}", row(e)), accent)
            } else {
                Line::raw(format!("  {}", row(e)))
            }
        })
        .collect::<Vec<_>>();
    let count = s.events().count();
    let position = if count == 0 {
        rows.push(Line::raw(if s.picker.filtered() {
            " No visible events on this day."
        } else if s.window.events.is_empty() {
            " No events this week."
        } else {
            " No events on this day."
        }));
        String::new()
    } else {
        format!("  {}/{count}", s.selected + 1)
    };
    let title = format!(" Agenda / {}{position} ", s.date().format("%A"));
    f.render_widget(
        Paragraph::new(rows).block(Block::bordered().title(title)),
        agenda,
    );
}

#[cfg(test)]
pub fn view(f: &mut Frame, s: &State, demo: bool, color: bool) -> u16 {
    inside(f, s, demo, color, f.area())
}
pub fn inside(f: &mut Frame, s: &State, demo: bool, color: bool, area: Rect) -> u16 {
    let accent = if color {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };
    let [header, body, warnings, status, keys] =
        Layout::vertical([Length(1), Min(1), Length(1), Length(1), Length(1)]).areas(area);
    let mode = if demo { " [demo]" } else { "" };
    let range = format!(
        "{} - {}",
        s.first.format("%b %d"),
        (s.first + Days::new(6)).format("%b %d, %Y")
    );
    let mut heading = if let Some(count) = s.picker.count() {
        let local = if area.width >= 65 { "  Local time" } else { "" };
        Line::styled(format!(" {range}{local}   {count}"), accent)
    } else {
        Line::styled(
            format!(" ScholarCal{mode}    {range}    Local time"),
            accent,
        )
    };
    if s.picker.filtered() {
        heading.push_span(Span::styled(
            " (filtered)",
            Style::default().add_modifier(Modifier::DIM),
        ));
    }
    f.render_widget(heading, header);
    let mut warning = String::new();
    if s.window.truncated {
        warning.push_str(" Event list cut short.");
    }
    if s.window.connected_partial {
        warning.push_str(" A connected calendar is missing.");
    }
    f.render_widget(Line::raw(warning), warnings);
    f.render_widget(Line::raw(format!(" {}", s.notice)), status);
    let mut text = String::new();
    let help = match &s.page {
        Page::Browse => {
            browse(f, body, s, accent);
            " Left/Right day  Up/Down event  Enter open  c calendars  a add  r refresh"
        }
        Page::Detail => {
            if let Some(e) = s.events().nth(s.selected) {
                text = format!(
                    "Event details\n\n{}\n\nStart  {}\nEnd    {}\n{} minutes\n\nID  {}",
                    e.title,
                    e.start.format("%F %R %:z"),
                    e.end.format("%F %R %:z"),
                    e.duration_minutes(),
                    e.id
                );
            }
            " Up/Down scroll   Esc back   q quit"
        }
        Page::Edit(form) => {
            text = format!("Add event on {}\n\n", s.date());
            for (i, label) in [
                "Title",
                "Time (14:00 or 2pm)",
                "Minutes (default 60)",
                "Location (optional)",
            ]
            .iter()
            .enumerate()
            {
                let (mark, cursor) = if form.focus == i {
                    (">", "_")
                } else {
                    (" ", "")
                };
                let value = &form.fields[i];
                let tail = value
                    .char_indices()
                    .rev()
                    .nth(23)
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let prefix = if tail > 0 { "..." } else { "" };
                text.push_str(&format!(
                    "{mark} {label:<22} {prefix}{}{cursor}\n",
                    &value[tail..]
                ));
            }
            f.render_widget(Line::raw(format!(" {}", form.error)), status);
            " Tab/Shift-Tab field   Backspace erase   Enter review   Esc cancel"
        }
        Page::Confirm | Page::Conflict(_) => {
            if let Job::Book(request, _) = &s.job {
                text = format!("Book this event?\n\n{request}");
            }
            if let Page::Conflict(events) = &s.page {
                text.push_str("\n\nTime conflict:");
                for e in events {
                    text.push_str(&format!("\n{}  {}", e.start.format("%F"), row(e)));
                }
                " Book over the conflict?   y yes   n/Esc cancel   Up/Down scroll"
            } else {
                " y book   n/Esc cancel   Up/Down scroll"
            }
        }
        Page::Loading => {
            text = match s.job {
                Job::Load(_) => "Loading week...",
                Job::Book(..) => "Booking... Quitting may leave the booking in progress.",
            }
            .into();
            " q quit"
        }
        Page::Failed(e) => {
            text = format!("{e}\n\nPress r to retry.");
            if matches!(s.job, Job::Book(..)) {
                text.push_str("\nCheck your calendar before starting another booking.");
                " r retry same booking   Esc back   q quit"
            } else {
                text.push_str("\nFor access problems, quit and run scholar login.");
                " r retry   q quit"
            }
        }
        Page::Quit => return 0,
    };
    f.render_widget(Line::styled(help, accent), keys);
    if text.is_empty() {
        return 0;
    }
    let paragraph = Paragraph::new(text)
        .wrap(Wrap { trim: false })
        .block(Block::bordered());
    let limit = paragraph
        .line_count(body.width)
        .saturating_sub(body.height.into());
    let scroll = s.scroll.min(u16::try_from(limit).unwrap_or(u16::MAX));
    f.render_widget(paragraph.scroll((scroll, 0)), body);
    scroll
}
