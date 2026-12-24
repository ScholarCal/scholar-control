use super::lanes::{Board, Check, clean};
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Brief {
    pub repo: String,
    pub branch: String,
    pub key: String,
    pub title: String,
    pub prompt: String,
    pub lane: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lanes: Vec<String>,
    #[serde(skip)]
    pub reviewed: Vec<(String, String, String)>,
}
impl Brief {
    pub fn new(lane: &str, text: &str, board: &Board, demo: bool) -> Check<Self> {
        let (repo, branch, prompt) = if let Some((target, body)) = text.split_once(" :: ") {
            let Some((repo, branch)) = target.split_once(' ') else {
                return Err("Use owner/repo branch :: instruction");
            };
            (repo, branch, body)
        } else if demo {
            ("demo/calendar", "review/sync", text)
        } else {
            return Err("Use @lane owner/repo branch :: instruction");
        };
        if !repo.contains('/')
            || [repo, branch].iter().any(|s| {
                s.is_empty()
                    || s.starts_with('-')
                    || s.contains("..")
                    || !s
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "/_.-".contains(c))
            })
            || prompt.trim().is_empty()
            || prompt.lines().any(|s| clean(s) != s)
            || text.contains("sc-")
        {
            return Err("Check target and brief. Remove credentials or controls.");
        }
        let reviewed: Vec<_> = board
            .lanes
            .iter()
            .filter(|l| (lane == "auto" || lane == l.name) && l.status() == "READY")
            .map(|l| (l.name.clone(), l.provider.clone(), l.host.clone()))
            .collect();
        if reviewed.is_empty() {
            return Err("No eligible worker. Refresh Lanes and check capacity.");
        }
        let b = Self {
            repo: repo.into(),
            branch: branch.into(),
            key: uuid::Uuid::new_v4().to_string(),
            title: prompt
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(72)
                .collect(),
            prompt: prompt.into(),
            lane: lane.into(),
            lanes: if lane == "auto" {
                reviewed.iter().map(|r| r.0.clone()).collect()
            } else {
                vec![]
            },
            reviewed,
        };
        if b.size() > 8000 {
            return Err("Brief exceeds 8,000 characters with runner headers.");
        }
        Ok(b)
    }
    fn size(&self) -> usize {
        format!(
            "Repository: {}\nBranch: {}\nJob-ID: {}\n{}",
            self.repo, self.branch, self.key, self.prompt
        )
        .chars()
        .count()
    }
    pub fn existing(job: &super::lanes::Task) -> Self {
        Self {
            repo: job.repo.clone(),
            branch: job.branch.clone(),
            key: job.key.clone(),
            title: job.title.clone(),
            prompt: String::new(),
            lane: job.lane.clone(),
            lanes: vec![],
            reviewed: vec![],
        }
    }
    pub fn preview(&self) -> String {
        if self.reviewed.is_empty() {
            return format!(
                "Following existing job {} {} / {}. No enqueue.",
                self.repo, self.branch, self.key
            );
        }
        format!(
            "Preview handoff  @{}  {:?}\n{}  {}  /  {}\nJob {} • {} chars with runner repo, branch and dispatch UUID\nOnly selected excerpts included. All other turns omitted. Runner may add continuation context and log to Calendar. Confirm approves both.\n--- Exact brief ---\n{}",
            self.lane,
            self.reviewed
                .iter()
                .map(|(name, provider, _)| (name, provider))
                .collect::<Vec<_>>(),
            self.repo,
            self.branch,
            self.title,
            self.key,
            self.size(),
            self.prompt
        )
    }
}
