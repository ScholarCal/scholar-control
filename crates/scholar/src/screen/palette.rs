use super::shell::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Newline,
    Command(&'static str),
    New,
    Search,
    Calendar,
    Lanes,
    Inbox,
    Theme,
    Settings,
    Menu,
    Inspector,
    Refresh,
    Quit,
    Lane(usize),
    Tab(usize),
    Cycle,
}
impl Action {
    pub fn label(self, s: &Shell) -> String {
        match self {
            Self::Newline => "Insert newline".into(),
            Self::Command(cmd) => cmd.into(),
            Self::New => "New chat     Ctrl+N".into(),
            Self::Search => "Search       Ctrl+K".into(),
            Self::Calendar => "Calendar".into(),
            Self::Lanes => "Lanes".into(),
            Self::Inbox => {
                let n: usize = s.chats.iter().map(|c| c.unread).sum();
                if n == 0 {
                    "Jobs / Inbox".into()
                } else {
                    format!("Jobs / Inbox ({n})")
                }
            }
            Self::Theme => format!("Theme   {}", s.theme.name()),
            Self::Settings => format!(
                "Settings  {}",
                if s.readonly { "Read only" } else { "Writes on" }
            ),
            Self::Menu => "Menu  F2".into(),
            Self::Inspector => "Lanes / Today  F3".into(),
            Self::Refresh => "Refresh lanes".into(),
            Self::Quit => "Quit  Ctrl+C".into(),
            Self::Cycle => "Cycle focus  F6".into(),
            Self::Lane(i) => format!("Lane  {}", s.board.lanes[i].name),
            Self::Tab(i) => format!("Chat {}  {}", i + 1, s.drafts[i]),
        }
    }
}
pub fn menu(s: &Shell) -> Vec<Action> {
    use Action::*;
    let mut items = vec![New, Search, Calendar, Lanes, Inbox];
    items.extend((0..s.drafts.len()).rev().map(Action::Tab));
    items.extend([Theme, Settings]);
    items
}
pub fn results(s: &Shell) -> Vec<Action> {
    use Action::*;
    let mut items = menu(s);
    items.retain(|a| *a != Search);
    items.push(Newline);
    items.extend(super::composer::COMMANDS.into_iter().map(Command));
    items.extend([Menu, Inspector, Cycle, Refresh, Quit]);
    items.extend((0..s.board.lanes.len()).map(Lane));
    items.retain(|a| a.label(s).to_lowercase().contains(&s.input.to_lowercase())||matches!(a,Tab(i) if s.chats[*i].log.iter().any(|e|e.text.to_lowercase().contains(&s.input.to_lowercase()))));
    items
}
