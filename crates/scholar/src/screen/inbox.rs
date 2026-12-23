use super::shell::*;
pub fn entries(s: &Shell) -> Vec<String> {
    s.chats
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(i, c)| {
            let latest = c.log.last()?;
            Some(format!(
                "Chat {}  {} unread  {}\n{}",
                i + 1,
                c.unread,
                c.progress,
                latest.text
            ))
        })
        .chain(s.activity.iter().rev().cloned())
        .collect()
}
