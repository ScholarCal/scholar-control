use super::lanes::*;
pub fn sample() -> Board {
    let lane = |name: &str, provider: &str, host: &str, left, disabled| Lane {
        name: name.into(),
        provider: provider.into(),
        host: host.into(),
        device: false,
        disabled,
        reason: if disabled {
            "Reserved for review".into()
        } else {
            String::new()
        },
        blocked: "",
        running: usize::from(name == "codex-1"),
        max: if name == "codex-1" { 2 } else { 1 },
        waiting: usize::from(disabled),
        cap: 90.,
        left,
        age: Some(4),
    };
    Board {
        auto: 1,
        jobs: vec![Task {
            lane: "codex-1".into(),
            status: "running".into(),
            key: "R17".into(),
            repo: "demo/calendar".into(),
            branch: "review/sync".into(),
            title: "Review sync tests".into(),
            wait_reason: None,
            last_reply: None,
        }],
        stopped: false,
        lanes: vec![
            lane(
                "codex-1",
                "Codex",
                "studio",
                [Some(70.), Some(40.), None],
                false,
            ),
            lane("claude-2", "Claude", "desk", [None, None, Some(55.)], true),
            lane("gemini-a", "Gemini", "hub", [None, Some(10.), None], false),
        ],
    }
}
