use super::{composer::rows, layout::line, shell::*, workers::*};
use crossterm::event::KeyCode::*;
use ratatui::{Frame, layout::Rect};
impl Shell {
    pub fn card_key(&mut self, k: crossterm::event::KeyCode) {
        let c = &mut self.chats[self.tab];
        let mut op = c.review.clone().unwrap();
        match k {
            Esc | Char('n' | 'e') => {
                c.review = None;
                return;
            }
            Up | PageUp => {
                c.offset = c.offset.saturating_sub(1);
                return;
            }
            Down | PageDown => {
                c.offset = c.offset.saturating_add(1);
                return;
            }
            _ => {}
        }
        if let Op::Book(r, p) = &mut op {
            let n = p.clashes.len();
            if matches!(k, Tab | BackTab) {
                c.choice = (c.choice + if k == Tab { 1 } else { n }) % (n + 1);
                c.offset = c.choice * 2;
                return;
            }
            if k == Char('r') {
                c.review = None;
                let d = r.draft();
                let minutes = (r.interval().1 - r.interval().0).num_minutes() as u32;
                self.drafts[self.tab] = format!("/free {minutes}m");
                self.submit(Op::Free(minutes), false);
                self.drafts[self.tab] = d;
                self.chats[self.tab].cursor = 16;
                return;
            }
            if matches!(k, Enter | Char('y')) && c.choice < n {
                let e = &p.clashes[c.choice].0;
                if !p.accepted.contains(e) {
                    p.accepted.push(e.clone())
                }
                c.choice += 1;
                c.offset = c.choice.saturating_sub(2) * 2;
                c.review = Some(op);
                return;
            }
            if self.overlap {
                p.accepted = p.clashes.iter().map(|v| v.0.clone()).collect()
            }
            if !p.ready() {
                self.message = "Confirm each clash or reschedule.".into();
                return;
            }
        }
        if k == Char('y') {
            self.submit(op, false)
        }
    }
}
pub fn draw(f: &mut Frame, a: Rect, s: &Shell, op: &Op) {
    let c = &s.chats[s.tab];
    let mut action = "y Confirm   e Edit   Esc Cancel   Up/Down scroll";
    let text = match op {
        Op::Book(r, p) => {
            let (start, end) = r.interval();
            let mut text = format!(
                "Personal  /  {} min  /  Local\n{r}\nCoverage  Events + connected{}\n",
                (end - start).num_minutes(),
                coverage(p.truncated, p.partial)
            );
            for (i, (e, src)) in p.clashes.iter().enumerate() {
                text += &format!(
                    "\n{} Clash {} / {}  {}  {} - {}  {}\n  [{}]  [r Reschedule]",
                    if i == c.choice { ">" } else { " " },
                    i + 1,
                    p.clashes.len(),
                    src,
                    e.start.format("%F %R %:z"),
                    e.end.format("%F %R %:z"),
                    e.title,
                    if s.overlap {
                        "Preapproved"
                    } else if p.accepted.contains(e) {
                        "Confirmed"
                    } else {
                        "Enter Confirm"
                    }
                );
            }
            if !p.clashes.is_empty() || p.force {
                text += &format!(
                    "\n{} of {} confirmed. Force covers concurrent overlaps too.",
                    if s.overlap {
                        p.clashes.len()
                    } else {
                        p.accepted.len()
                    },
                    p.clashes.len()
                )
            }
            if c.choice < p.clashes.len() {
                action = "Enter Confirm clash   r Reschedule   Tab Next   Esc Edit"
            }
            text
        }
        Op::Ask(a) => format!(
            "ScholarCal may apply this request immediately\n{}",
            a.message()
        ),
        Op::Note(a) => format!("Save note\n{}", a.message()),
        Op::Undo(w) => {
            format!("Undo workflow {w}?\nCancel its created events within seven days of creation.")
        }
        Op::Message(m) => format!(
            "Send to {}\n{}",
            m.recipient.label(),
            serde_json::to_string_pretty(&m.payload()).unwrap()
        ),
        Op::Meeting(m) => format!(
            "Request meeting with {}\n{}",
            m.contact,
            serde_json::to_string_pretty(m).unwrap()
        ),
        Op::Lane(b) => b.preview(),
        _ => "Retry read?".into(),
    };
    let permission = if s.readonly { "Read only" } else { "Writes on" };
    let heading = match op {
        Op::Message(_) => format!(" REVIEW  Agent message  /  {permission}"),
        Op::Meeting(_) => format!(" REVIEW  Meeting request  /  {permission}"),
        _ => format!(
            " REVIEW  {}  /  {permission}  /  Over clashes {}",
            if matches!(op, Op::Lane(_)) {
                "Runner"
            } else {
                "ScholarCal"
            },
            if s.overlap { "ON" } else { "off" }
        ),
    };
    line(f, a, 0, heading, s.theme.accent());
    let lines = rows(&text, a.width as usize - 3);
    let height = a.height as usize - 3;
    let skip = c.offset.min(lines.len().saturating_sub(height));
    for (i, l) in lines.iter().skip(skip).take(height).enumerate() {
        line(
            f,
            a,
            i as u16 + 2,
            format!(" {l}"),
            if l.starts_with('>') {
                s.theme.accent()
            } else {
                s.theme.base(false)
            },
        )
    }
    line(f, a, a.height - 1, action, s.theme.warn())
}
