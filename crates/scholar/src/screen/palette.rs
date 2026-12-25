use super::shell::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Newline,
    Command(&'static str),
    New,
    Search,
    Help,
    Jump,
    Calendar,
    Lanes,
    Inbox,
    Machines,
    Contacts,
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
        format!("{}  {}", self.name(s), self.hint())
    }
    pub fn name(self, s: &Shell) -> String {
        match self {
            Self::Newline => "Insert newline".into(),
            Self::Command(cmd) => cmd.into(),
            Self::New => "New chat".into(),
            Self::Search => "Search".into(),
            Self::Jump => "Go to chat".into(),
            Self::Help => "Keyboard shortcuts".into(),
            Self::Calendar => "Calendar".into(),
            Self::Lanes => "Lanes".into(),
            Self::Machines => "Machines".into(),
            Self::Contacts => "Contacts / A2A".into(),
            Self::Inbox => {
                let n: usize = s.chats.iter().map(|c| c.unread).sum();
                if n == 0 {
                    "Jobs / Inbox".into()
                } else {
                    format!("Jobs / Inbox ({n})")
                }
            }
            Self::Theme => format!("Theme  {}", s.theme.name()),
            Self::Settings => format!(
                "Settings {}",
                if s.readonly { "Read only" } else { "Writes on" }
            ),
            Self::Menu => "Menu".into(),
            Self::Inspector => "Lanes / Today".into(),
            Self::Refresh => "Refresh lanes".into(),
            Self::Quit => "Quit".into(),
            Self::Cycle => "Cycle focus".into(),
            Self::Lane(i) => format!("Lane  {}", s.board.lanes[i].name),
            Self::Tab(i) => {
                let n = s.chats[i].unread;
                let count = if n == 0 {
                    String::new()
                } else {
                    format!(" ({n})")
                };
                format!(
                    "Chat {}{count}  {}",
                    i + 1,
                    if s.chats[i].agent.is_some() {
                        s.chats[i].destination()
                    } else {
                        s.drafts[i].lines().next().unwrap_or_default()
                    }
                )
            }
        }
    }
}
pub fn menu(s: &Shell) -> Vec<Action> {
    use Action::*;
    let mut items = vec![New, Search, Calendar, Lanes, Inbox, Machines, Contacts];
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
    items.extend([Menu, Inspector, Cycle, Jump, Help, Refresh, Quit]);
    items.extend((0..s.board.lanes.len()).map(Lane));
    items.retain(|a| a.label(s).to_lowercase().contains(&s.input.to_lowercase())||matches!(a,Tab(i) if s.chats[*i].log.iter().any(|e|e.text.to_lowercase().contains(&s.input.to_lowercase()))));
    items
}
