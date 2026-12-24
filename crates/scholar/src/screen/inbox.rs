use super::{handoff::Brief, layout::line, shell::*};
use ratatui::{Frame, layout::Rect};

pub enum Selection {
    Chat(usize),
    Job(Brief),
}
fn conversations(s: &Shell) -> impl Iterator<Item = usize> + '_ {
    (0..s.chats.len())
        .rev()
        .filter(|&i| !s.chats[i].log.is_empty())
}
pub fn count(s: &Shell) -> usize {
    s.board.jobs.len() + conversations(s).count() + s.activity.len()
}
pub fn selected(s: &Shell) -> Option<Selection> {
    if let Some(job) = s.board.jobs.iter().rev().nth(s.inbox) {
        return Some(Selection::Job(Brief::existing(job)));
    }
    selection_for_chat(s, s.inbox)
}
pub fn draw(f: &mut Frame, a: Rect, s: &mut Shell) {
    let n = count(s);
    s.inbox = s.inbox.min(n.saturating_sub(1));
    let state = if let Some(error) = s.error {
        error
    } else if s.setup.is_some() {
        "Runner not set up"
    } else if s.busy {
        "Checking hub..."
    } else if s.board.stopped {
        "Loop stopped"
    } else {
        "Session activity"
    };
    line(
        f,
        a,
        1,
        format!("  {} jobs    {state}", s.board.jobs.len()),
        s.theme.accent(),
    );
    if n == 0 {
        line(f, a, 3, "  No changes this session.", s.theme.muted());
        return;
    }
    let visible = (a.height.saturating_sub(3) / 2) as usize;
    let offset = (s.inbox + 1).saturating_sub(visible);
    for (row, i) in (offset..n).take(visible).enumerate() {
        let (header, detail) = if let Some(j) = s.board.jobs.iter().rev().nth(i) {
            let detail = j
                .wait_reason
                .as_ref()
                .or(j.last_reply.as_ref())
                .unwrap_or(&j.key);
            (
                format!("{} @{}  {}  {}", j.status, j.lane, j.repo, j.title),
                format!("{}  {detail}", j.branch),
            )
        } else if let Some(Selection::Chat(index)) = selection_for_chat(s, i) {
            let c = &s.chats[index];
            (
                format!("Chat {}  {} unread  {}", index + 1, c.unread, c.progress),
                c.log.last().unwrap().text.clone(),
            )
        } else {
            (s.activity[n - 1 - i].clone(), String::new())
        };
        let selected = i == s.inbox;
        let y = 3 + row as u16 * 2;
        line(
            f,
            a,
            y,
            format!(" {} {header}", if selected { ">" } else { " " }),
            if selected {
                s.theme.accent()
            } else {
                s.theme.base(false)
            },
        );
        line(f, a, y + 1, format!("   {detail}"), s.theme.muted());
    }
}
fn selection_for_chat(s: &Shell, i: usize) -> Option<Selection> {
    conversations(s)
        .nth(i.checked_sub(s.board.jobs.len())?)
        .map(Selection::Chat)
}
