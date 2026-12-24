use super::{lanes::*, layout::*, shell::*};
use ratatui::{
    Frame,
    layout::Rect,
    text::Line,
    widgets::{Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

fn bars(left: [Option<f64>; 3]) -> Vec<String> {
    ["5h", "Weekly", "Overall"]
        .into_iter()
        .zip(left)
        .filter_map(|(label, value)| {
            let v = value?;
            let n = (v / 10.).floor() as usize;
            Some(format!(
                "{label} [{}{}] {v}% LEFT",
                "#".repeat(n),
                ".".repeat(10 - n)
            ))
        })
        .collect()
}
fn age_label(age: u64) -> String {
    let (value, unit) = match age {
        0..60 => (age, "s"),
        60..3600 => (age / 60, "m"),
        3600..86400 => (age / 3600, "h"),
        _ => (age / 86400, "d"),
    };
    format!("{value}{unit} ago")
}
fn host(l: &Lane, names: &std::collections::HashMap<String, String>) -> String {
    if !l.device {
        return l.host.clone();
    }
    names
        .get(&l.host)
        .filter(|name| !name.trim().is_empty() && !name.contains(&l.host))
        .cloned()
        .unwrap_or_else(|| format!("device {}...", l.host.chars().take(4).collect::<String>()))
}
fn rows(s: &Shell, compact: bool) -> Vec<Line<'static>> {
    let mut lines = vec![];
    if let Some(error) = s.error {
        lines.push(Line::styled(format!("STALE  {error}"), s.theme.warn()))
    }
    if s.busy {
        lines.push(Line::raw("Checking hub..."))
    }
    if let Some((_, _)) = &s.setup {
        lines.push(Line::raw("Not set up. Set up coordination"))
    } else if s.board.lanes.is_empty() && !s.busy && s.error.is_none() {
        lines.push(Line::raw("No lanes configured."))
    }
    if s.board.stopped {
        lines.push(Line::styled("Loop stopped", s.theme.warn()))
    }
    if !compact && s.error.is_none() && s.setup.is_none() && !s.board.lanes.is_empty() {
        lines.push(Line::raw(summary(&s.board)))
    }
    lines
}
fn summary(board: &Board) -> String {
    let count = |status| board.lanes.iter().filter(|l| l.status() == status).count();
    format!(
        "{} ready   {} disabled   {} capped   {} auto waiting",
        count("READY"),
        count("DISABLED"),
        count("CAPPED"),
        board.auto
    )
}
fn card(s: &Shell, i: usize, l: &Lane, narrow: bool) -> Vec<Line<'static>> {
    let selected = i == s.selected && !narrow;
    let mut lines = vec![Line::styled(
        format!(
            "{}{}  /  {}  /  {}",
            if selected { "> " } else { "" },
            l.name,
            l.provider,
            host(l, &s.device_names)
        ),
        if selected || narrow {
            s.theme.accent()
        } else {
            s.theme.base(false)
        },
    )];
    let status = if s.error.is_some() && !l.disabled {
        "STALE"
    } else {
        l.status()
    };
    lines.push(Line::styled(
        format!(
            "{}  {}/{} running  {} waiting",
            status, l.running, l.max, l.waiting
        ),
        if status == "READY" {
            s.theme.muted()
        } else {
            s.theme.warn()
        },
    ));
    if l.disabled && !l.blocked.is_empty() {
        lines.push(Line::styled(l.blocked, s.theme.warn()))
    }
    if l.disabled || !l.reason.is_empty() {
        lines.push(Line::raw(format!("Reason  {}", l.reason)))
    }
    let bars = bars(l.left);
    if narrow {
        lines.extend(bars.into_iter().map(Line::raw))
    } else if !bars.is_empty() {
        lines.push(Line::raw(bars.join("  ")))
    }
    let age = l.age.map_or("unavailable".into(), age_label);
    lines.push(Line::styled(
        format!("Sample {age}  ·  >{}% LEFT", 100. - l.cap)
            .replace('·', if s.theme.ascii() { "/" } else { "·" }),
        s.theme.muted(),
    ));
    lines.push(Line::raw(""));
    lines
}
pub fn lanes(f: &mut Frame, a: Rect, s: &Shell) {
    let area = Rect::new(a.x + 2, a.y + 1, a.width - 4, a.height - 3);
    let mut lines = rows(s, false);
    let mut start = 0;
    let available = area.height as usize;
    for (i, l) in s.board.lanes.iter().enumerate() {
        lines.extend(card(s, i, l, false));
        if i == s.selected {
            let height = Paragraph::new(lines.clone())
                .wrap(Wrap { trim: false })
                .line_count(area.width);
            start = height.saturating_sub(available);
        }
        if i > s.selected && lines.len() > available + start {
            break;
        }
    }
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((start as u16, 0)),
        area,
    );
    let label = if s.error.is_some() {
        "Retry"
    } else if s.setup.is_some() {
        "Set up coordination"
    } else if let Some(l) = s.board.lanes.get(s.selected) {
        if l.disabled { "Enable" } else { "Disable" }
    } else {
        "Refresh"
    };
    line(
        f,
        a,
        a.height - 1,
        format!(
            "  [ {label} ]   {}   r Refresh   Esc Back",
            if s.readonly { "Read only" } else { "Writes on" }
        ),
        s.theme.accent(),
    );
}
pub fn draw(f: &mut Frame, a: Rect, s: &mut Shell) {
    let a = panel(f, a, s, " F3 Lanes / Today ", Pane::Side);
    let height = a.height - 6;
    let mut lines = rows(s, true);
    for (i, l) in s.board.lanes.iter().enumerate() {
        lines.extend(card(s, i, l, true));
    }
    lines.push(Line::raw(format!(
        "{} auto waiting  /  Enter All lanes",
        s.board.auto
    )));
    let area = Rect::new(a.x + 1, a.y + 1, a.width - 2, height);
    let p = Paragraph::new(lines).wrap(Wrap { trim: false });
    s.side = s
        .side
        .min(p.line_count(area.width).saturating_sub(height as usize));
    f.render_widget(p.scroll((s.side as u16, 0)), area);
    let mut title = String::from(" TODAY");
    if s.calendar.picker.filtered() {
        title += " (filtered)"
    }
    if s.calendar.window.truncated {
        title += "  truncated"
    }
    if s.calendar.window.connected_partial {
        title += "  partial"
    }
    line(f, a, height + 1, title, s.theme.accent());
    let now = chrono::Local::now();
    let mut y = height + 2;
    for e in s
        .calendar
        .visible_events()
        .filter(|e| e.start.date_naive() <= now.date_naive() && e.end > now)
        .take(3)
    {
        line(
            f,
            a,
            y,
            format!(" {}  {}", e.start.format("%R"), e.title),
            s.theme.base(true),
        );
        y += 1;
    }
    if y == height + 2 {
        line(
            f,
            a,
            y,
            match s.calendar.page {
                super::Page::Loading => " Loading...",
                super::Page::Failed(scholar_core::Error::Disconnected) => {
                    " No key. Open Calendar to connect."
                }
                super::Page::Failed(_) => " Open Calendar to retry",
                _ if s.calendar.picker.filtered() => " No upcoming visible events",
                _ => " No upcoming events",
            },
            s.theme.muted(),
        )
    }
}
pub fn dialog(f: &mut Frame, a: Rect, s: &mut Shell) {
    let title = match s.dialog {
        Dialog::Search => " Search ",
        Dialog::Reason => " Reason ",
        _ => " Confirm ",
    };
    let a = panel(f, a, s, title, Pane::Main);
    let mut lines = vec![];
    if s.dialog == Dialog::Search {
        let items = super::palette::results(s);
        if items.is_empty() {
            line(f, a, 3, "  No matches", s.theme.muted())
        }
        let n = a.height as usize - 4;
        for (i, item) in items
            .iter()
            .enumerate()
            .skip((s.result + 1).saturating_sub(n))
            .take(n)
        {
            line(
                f,
                a,
                3 + i as u16 - (s.result + 1).saturating_sub(n) as u16,
                format!(
                    " {} {}",
                    if i == s.result { ">" } else { " " },
                    item.label(s)
                ),
                if i == s.result {
                    s.theme.accent()
                } else {
                    s.theme.muted()
                },
            );
        }
    } else {
        use super::hub::*;
        match &s.review {
            Some(Request::Toggle(l, _)) => {
                lines.push(format!(
                    "{} {}  /  {} running",
                    if l.disabled { "Enable" } else { "Disable" },
                    l.name,
                    l.running
                ));
                lines.push(if l.disabled {
                    format!(
                        "Prior reason: {}. Broken workers stay broken. New reason stays local.",
                        l.reason
                    )
                } else {
                    "Active jobs continue. Pinned work waits.".into()
                });
                if s.dialog == Dialog::Confirm {
                    lines.push(format!("Reason: {}", s.input))
                }
            }
            Some(Request::Setup(step)) => {
                if let Some((_, cwd)) = &s.setup {
                    lines.push(format!("Checkout: {cwd}"))
                }
                lines.push(
                    if *step == Step::Install {
                        "Global install. Init needs separate consent."
                    } else {
                        "Initialize this project."
                    }
                    .into(),
                );
                lines.push(step.command().into());
            }
            _ => {}
        }
        let p = Paragraph::new(lines.join("\n")).wrap(Wrap { trim: false });
        let area = Rect::new(a.x + 1, a.y + 1, a.width - 2, a.height - 4);
        let max = p
            .line_count(area.width)
            .saturating_sub(area.height as usize);
        s.scroll = s.scroll.min(max as u16);
        if max > 0 {
            line(f, a, a.height - 3, " Up/Down scroll", s.theme.muted())
        }
        f.render_widget(p.scroll((s.scroll, 0)), area);
    }
    if s.dialog == Dialog::Confirm {
        line(
            f,
            a,
            a.height - 2,
            " y Confirm    n Cancel    Writes on",
            s.theme.accent(),
        )
    } else {
        input(
            f,
            a,
            if s.dialog == Dialog::Reason {
                a.height - 2
            } else {
                1
            },
            &s.input,
            s,
        )
    }
}
pub fn input(f: &mut Frame, a: Rect, y: u16, text: &str, s: &Shell) {
    let mut tail = "";
    for (i, _) in text.char_indices().rev() {
        if text[i..].width() > a.width as usize - 5 {
            break;
        }
        tail = &text[i..];
    }
    line(f, a, y, format!(" > {tail}_"), s.theme.accent());
    if s.pane == Pane::Main || s.dialog != Dialog::None {
        f.set_cursor_position((a.x + 3 + tail.width() as u16, a.y + y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn show_only_known_windows_and_human_ages() {
        let rows = bars([None, Some(72.), None]);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].starts_with("Weekly"));
        assert!(bars([None, None, Some(25.)])[0].starts_with("Overall"));
        assert_eq!(bars([Some(52.), Some(10.), None]).len(), 2);
        assert_eq!(
            [25, 259, 7203, 174530].map(age_label),
            ["25s ago", "4m ago", "2h ago", "2d ago"]
        );
    }
    #[test]
    fn device_hosts_use_names_or_short_ids() {
        let mut lane = super::super::demo_lanes::sample().lanes.remove(0);
        lane.device = true;
        lane.host = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            host(&lane, &Default::default()),
            format!("device {}...", &lane.host[..4])
        );
        assert_eq!(
            host(&lane, &[(lane.host.clone(), "Studio".into())].into()),
            "Studio"
        );
    }
}
