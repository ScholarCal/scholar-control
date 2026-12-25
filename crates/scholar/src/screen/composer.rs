use super::{brand, layout::line, shell::*, theme::Mode};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
use ratatui::{Frame, layout::Rect, style::Color};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
pub const COMMANDS: [&str; 18] = [
    "/today", "/week", "/free", "/add", "/ask", "/note", "/undo", "/lanes", "/jobs", "/handoff",
    "/enable", "/disable", "/recover", "/machine", "/peer", "/meet", "/thread", "/contact",
];
pub fn rows(s: &str, width: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut n = 0;
    for ch in s.chars() {
        let w = ch.width().unwrap_or(0);
        if ch == '\n' || n + w > width {
            out.push(String::new());
            n = 0
        }
        if ch != '\n' {
            out.last_mut().unwrap().push(ch);
            n += w
        }
    }
    out
}
impl Shell {
    fn suggestions(&self) -> Vec<String> {
        if self.chats[self.tab].agent.is_some() {
            return vec![];
        }
        let d = &self.drafts[self.tab];
        if d.starts_with('@') {
            return std::iter::once("@auto".into())
                .chain(self.board.lanes.iter().map(|l| format!("@{}", l.name)))
                .chain(self.contacts.iter().map(|n| format!("@contact:{n}")))
                .chain(self.board.lanes.iter().map(|l| format!("@lane:{}", l.name)))
                .filter(|s| s.starts_with(d))
                .collect();
        }
        COMMANDS
            .iter()
            .filter(|s| !d.is_empty() && s.starts_with(d))
            .map(|s| s.to_string())
            .collect()
    }
    pub fn paste(&mut self, text: &str) {
        if self.view != View::Home || self.pane != Pane::Main || self.dialog != Dialog::None {
            return;
        }
        let c = &mut self.chats[self.tab];
        if c.review.is_some() {
            return;
        }
        if let Some(prompt) = &c.prompt {
            if !prompt.approval && c.answer.len() + text.len() <= 8000 {
                c.answer.extend(text.chars().filter(|ch| !ch.is_control()));
            }
            return;
        }
        self.frame = brand::STILL;
        let d = &mut self.drafts[self.tab];
        let text: String = text
            .chars()
            .filter(|ch| *ch == '\n' || !ch.is_control())
            .take(32000usize.saturating_sub(d.len()))
            .collect();
        c.cursor = c.cursor.min(d.len());
        d.insert_str(c.cursor, &text);
        c.cursor += text.len();
        c.focus = 0;
        c.retry = None;
    }
    pub fn compose(&mut self, e: KeyEvent) {
        let k = e.code;
        let ctrl = e.modifiers.contains(KeyModifiers::CONTROL);
        let c = &mut self.chats[self.tab];
        if let Some(prompt) = &c.prompt {
            let value = match k {
                Esc => {
                    self.interrupt();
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
                Char('y') if prompt.approval && !self.readonly => "once".into(),
                Char('n') if prompt.approval => "deny".into(),
                _ if prompt.approval => return,
                Backspace => {
                    c.answer.pop();
                    return;
                }
                Char(ch) if !ctrl && !ch.is_control() && c.answer.len() < 8000 => {
                    c.answer.push(ch);
                    return;
                }
                Enter if !c.answer.trim().is_empty() => std::mem::take(&mut c.answer),
                _ => return,
            };
            if prompt.answer.try_send(value).is_err() {
                self.message = "Hermes prompt closed.".into();
            }
            c.prompt = None;
            return;
        }
        if self.chats[self.tab].review.is_some() {
            self.card_key(k);
            return;
        }
        if k == Tab
            && self.chats[self.tab].focus == 0
            && let [one] = self.suggestions().as_slice()
        {
            self.drafts[self.tab].clear();
            self.paste(&format!("{one} "));
            return;
        }
        let c = &mut self.chats[self.tab];
        let d = &mut self.drafts[self.tab];
        c.cursor = c.cursor.min(d.len());
        match k {
            Esc if c.focus != 0 => c.focus = 0,
            Esc => self.interrupt(),
            F(4) => {
                if !d.is_empty() {
                    self.message = "Keep or clear your current draft first.".into()
                } else if let Some(text) = c.suggested.take() {
                    *d = text;
                    c.cursor = d.len();
                    c.focus = 0;
                }
            }
            Char('x')
                if c.focus == 5
                    && (c.agent.is_some()
                        || c.log.get(c.selected).is_some_and(|e| e.untrusted)) =>
            {
                self.message = "Agent text stays in this chat.".into();
            }
            Char('x') if c.focus == 5 && !c.log.is_empty() => {
                if let Some(i) = c.excerpts.iter().position(|v| *v == c.selected) {
                    c.excerpts.remove(i);
                } else if c.pending.is_none() {
                    c.excerpts.push(c.selected);
                }
                self.message = format!(
                    "{} excerpts selected for the next handoff. x toggles.",
                    c.excerpts.len()
                );
            }
            F(5) => {
                if let Some(op) = c.retry.clone() {
                    c.review(op)
                }
            }
            PageUp => {
                c.anchor
                    .get_or_insert_with(|| (c.log.len(), c.progress.clone()));
                c.scroll = c.scroll.saturating_add(5)
            }
            PageDown => {
                c.scroll = c.scroll.saturating_sub(5);
                if c.scroll == 0 {
                    c.anchor = None;
                }
            }
            End => {
                c.anchor = None;
                c.scroll = 0;
                c.cursor = d.len()
            }
            Tab | BackTab => c.focus = (c.focus + if k == Tab { 1 } else { 5 }) % 6,
            Enter | Left | Right | Up | Down if c.focus != 0 => match c.focus {
                1 if c.agent.is_some() => {
                    self.message =
                        "This thread has a fixed recipient. Ctrl+N starts a new chat.".into();
                }
                1 => {
                    let mut options = vec![String::new(), "ScholarCal".into(), "auto".into()];
                    options.extend(self.board.lanes.iter().map(|l| l.name.clone()));
                    let n = options.len();
                    let at = options.iter().position(|v| v == &c.target).unwrap_or(0);
                    c.target =
                        options[(at + if matches!(k, Left | Up) { n - 1 } else { 1 }) % n].clone();
                    c.retry = None;
                    self.refresh()
                }
                2 | 3 if c.target.is_empty() && !self.demo => {
                    let mut options = vec![String::new()];
                    let value = if c.focus == 2 {
                        options.extend(self.models.iter().cloned());
                        if options.len() == 1 {
                            self.message="Hermes default. Set SCHOLAR_HERMES_MODELS to list supported models.".into()
                        }
                        &mut c.hermes.model
                    } else {
                        options.extend(["low", "medium", "high"].map(str::to_owned));
                        &mut c.hermes.effort
                    };
                    let n = options.len();
                    let at = options.iter().position(|s| s == value).unwrap_or(0);
                    *value =
                        options[(at + if matches!(k, Left | Up) { n - 1 } else { 1 }) % n].clone();
                    c.retry = None;
                }
                2 | 3 => {
                    self.message = "Locked. This destination controls model and effort.".into()
                }
                4 => {
                    if k == Enter {
                        self.readonly = !self.readonly
                    }
                }
                _ => {
                    if !c.log.is_empty() {
                        if k == Enter {
                            let item = &mut c.log[c.selected];
                            item.open = !item.open
                        } else {
                            c.selected = (c.selected
                                + if matches!(k, Up | Left) {
                                    c.log.len() - 1
                                } else {
                                    1
                                })
                                % c.log.len()
                        }
                    }
                }
            },
            Enter if e.modifiers.contains(KeyModifiers::SHIFT) => self.paste("\n"),
            Char('j') if ctrl => self.paste("\n"),
            Char('u') if ctrl => {
                d.clear();
                c.cursor = 0;
                c.retry = None
            }
            Enter => self.enter(),
            Home => c.cursor = 0,
            Left | Backspace => {
                if let Some((at, _)) = d[..c.cursor].char_indices().next_back() {
                    if k == Backspace {
                        d.remove(at);
                        c.retry = None
                    }
                    c.cursor = at
                }
            }
            Right => {
                if let Some(ch) = d[c.cursor..].chars().next() {
                    c.cursor += ch.len_utf8()
                }
            }
            Delete if c.cursor < d.len() => {
                d.remove(c.cursor);
                c.retry = None
            }
            Char(ch) if !ctrl => self.paste(&ch.to_string()),
            _ => {}
        }
    }
}
pub fn draw(f: &mut Frame, a: Rect, s: &Shell) {
    let c = &s.chats[s.tab];
    let d = &s.drafts[s.tab];
    if let Some(op) = &c.review {
        return super::cards::draw(f, a, s, op);
    }
    let w = a.width as usize - 5;
    if let Some(prompt) = &c.prompt {
        let lines = rows(&prompt.label, w);
        let h = a.height as usize - 4;
        line(f, a, 0, " HERMES  /  Review request", s.theme.accent());
        for (i, l) in lines
            .iter()
            .skip(c.offset.min(lines.len().saturating_sub(h)))
            .take(h)
            .enumerate()
        {
            line(f, a, i as u16 + 1, format!(" {l}"), s.theme.base(false));
        }
        let reply = if prompt.approval {
            " y Approve once   n Deny   Up/Down scroll   Esc Interrupt".into()
        } else {
            format!(
                " Enter answer > {}_",
                rows(&c.answer, w.saturating_sub(16)).last().unwrap()
            )
        };
        line(f, a, a.height - 2, reply, s.theme.warn());
        return;
    }
    let pos = c.cursor.min(d.len());
    let mut draft = d.clone();
    draft.insert(pos, '_');
    let pre = rows(&draft[..=pos], w);
    let lines = rows(&draft, w);
    let start = pre.len().saturating_sub(6);
    let y = a.height - 3 - lines.len().min(6) as u16;
    for (i, l) in lines.iter().skip(start).take(6).enumerate() {
        line(f, a, y + i as u16, format!(" > {l}"), s.theme.accent())
    }
    if s.pane == Pane::Main && s.dialog == Dialog::None && c.focus == 0 {
        f.set_cursor_position((
            a.x + 2 + pre.last().unwrap().width() as u16,
            a.y + y + (pre.len() - start - 1) as u16,
        ))
    }
    let target = if c.agent.is_some() {
        c.destination()
    } else {
        d.strip_prefix('@')
            .and_then(|v| v.split_whitespace().next())
            .unwrap_or(c.destination())
    };
    let mut controls = String::new();
    let model = if target == "Coordinator" && !c.hermes.model.is_empty() {
        format!("Model {}", c.hermes.model)
    } else {
        "Model default".into()
    };
    let effort = if target == "Coordinator" && !c.hermes.effort.is_empty() {
        format!("Effort {}", c.hermes.effort)
    } else {
        "Effort auto".into()
    };
    for (i, label) in [
        target,
        &model,
        &effort,
        if s.readonly { "Read only" } else { "Writes on" },
        "Steps",
    ]
    .iter()
    .enumerate()
    {
        controls += &format!("{}[{label}]", if c.focus == i + 1 { ">" } else { " " })
    }
    line(f, a, a.height - 2, controls, s.theme.accent());
    let suggestions = s.suggestions().join(" ");
    line(
        f,
        a,
        a.height - 1,
        if c.agent.is_some() {
            format!(
                " Chat {}   Enter review   Ctrl+N new chat   Agent text is untrusted",
                s.tab + 1
            )
        } else if d.starts_with("/thread ") {
            " /thread THREAD_UUID   Read messages and replies".into()
        } else if d.starts_with("/peer ") {
            " /peer NAME OR EMAIL | MESSAGE".into()
        } else if d.starts_with("/meet ") {
            " /meet NAME | MINUTES | YYYY-MM-DD | HH:MM | TITLE".into()
        } else if d.starts_with("/machine ") {
            " /machine NAME | codex or claude-code | MESSAGE".into()
        } else if c.focus == 5 {
            format!(
                " Steps  Arrows select  Enter expand  x excerpt  {} selected",
                c.excerpts.len()
            )
        } else if suggestions.is_empty() {
            format!(
                " Chat {}  Tab controls  Shift+Enter newline  Over clashes {}",
                s.tab + 1,
                if s.overlap { "ON" } else { "off" }
            )
        } else {
            suggestions
        },
        s.theme.muted(),
    );
    // Walk backwards only as far as the visible window. PageUp freezes a
    // snapshot of the in-flight text as well as the transcript boundary.
    let (end, progress) = c
        .anchor
        .as_ref()
        .map_or((c.log.len(), &c.progress), |(n, t)| (*n, t));
    let mut output = vec![];
    let h = y as usize - 1;
    let limit = h.saturating_add(c.scroll);
    if !progress.is_empty() {
        output.extend(
            rows(progress, w)
                .into_iter()
                .rev()
                .take(limit)
                .map(|l| (l, s.theme.warn())),
        );
    }
    let end = if c.focus == 5 {
        end.min(c.selected + 1)
    } else {
        end
    };
    for (i, entry) in c.log[..end].iter().enumerate().rev() {
        if output.len() >= limit {
            break;
        }
        if entry.open {
            output.extend(
                rows(&entry.detail, w)
                    .into_iter()
                    .rev()
                    .take(limit - output.len())
                    .map(|l| (l, s.theme.muted())),
            );
        }
        if output.len() >= limit {
            break;
        }
        let tag = if entry.detail.is_empty() {
            "   "
        } else if entry.open {
            "[-]"
        } else {
            "[+]"
        };
        let mut style = s.theme.base(false);
        if !entry.detail.is_empty() {
            style = s.theme.accent();
            if s.theme.mode == Mode::Rgb && !s.theme.day {
                style = style
                    .fg(Color::Rgb(124, 217, 251))
                    .bg(Color::Rgb(12, 18, 32))
            }
        }
        let text = format!(
            "{}{} {}",
            if c.excerpts.contains(&i) {
                "*"
            } else if c.focus == 5 && i == c.selected {
                ">"
            } else {
                " "
            },
            tag,
            entry.text
        );
        output.extend(
            rows(&text, w)
                .into_iter()
                .rev()
                .take(limit - output.len())
                .map(|l| (l, style)),
        );
    }
    let shown = h.min(output.len());
    for (i, (l, style)) in output.into_iter().rev().take(shown).enumerate() {
        line(f, a, i as u16, format!(" {l}"), style)
    }
}
