use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub name: String,
    pub provider: String,
    pub host: String,
    pub device: bool,
    pub disabled: bool,
    pub reason: String,
    pub blocked: &'static str,
    pub running: usize,
    pub max: usize,
    pub waiting: usize,
    pub cap: f64,
    pub left: [Option<f64>; 3],
    pub age: Option<u64>,
}

impl Lane {
    pub fn status(&self) -> &'static str {
        if self.disabled {
            "DISABLED"
        } else if !self.blocked.is_empty() {
            self.blocked
        } else if self.running >= self.max {
            "FULL"
        } else if self.age.is_none() || self.left.iter().all(Option::is_none) {
            "UNKNOWN"
        } else if self.age > Some(60) {
            "STALE"
        } else if self.left.iter().flatten().any(|v| *v <= 100. - self.cap) {
            "CAPPED"
        } else {
            "READY"
        }
    }
}
#[derive(Default, Debug, Clone)]
pub struct Board {
    pub lanes: Vec<Lane>,
    pub auto: usize,
    pub jobs: Vec<Task>,
    pub stopped: bool,
}

#[derive(Deserialize)]
struct Routing {
    lanes: BTreeMap<String, Config>,
    #[serde(default)]
    roles: BTreeMap<String, serde_json::Value>,
}
#[derive(Deserialize)]
struct Config {
    provider: String,
    transport: String,
    host: Option<String>,
    device_id: Option<String>,
    runtime: Option<String>,
    role: Option<String>,
    max_in_flight: usize,
    usage_cap: f64,
    #[serde(default)]
    disabled: bool,
    disabled_reason: Option<String>,
    reachable: Option<bool>,
}
#[derive(Deserialize, Default)]
struct Queue {
    jobs: Vec<Task>,
    #[serde(default)]
    broken: BTreeMap<String, serde::de::IgnoredAny>,
    #[serde(default)]
    limits: BTreeMap<String, Sample>,
}
#[derive(Deserialize, Clone, Debug)]
pub struct Task {
    pub lane: String,
    pub status: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub title: String,
    pub wait_reason: Option<String>,
    pub last_reply: Option<String>,
}
#[derive(Deserialize)]
struct Sample {
    at: f64,
    #[serde(rename = "usedPercent")]
    used: Option<f64>,
    #[serde(default)]
    applicable: Vec<String>,
    five_hour_left: Option<f64>,
    weekly_left: Option<f64>,
    overall_left: Option<f64>,
    error: Option<String>,
}
impl Sample {
    fn readings(&self, now: f64) -> Option<([Option<f64>; 3], u64)> {
        let age = now - self.at;
        if self.error.is_some()
            || age < 0.
            || self.at <= 0.
            || self.used.is_some_and(|v| !(0.0..=100.).contains(&v))
        {
            return None;
        }
        let values = [
            self.five_hour_left,
            self.weekly_left,
            self.overall_left.or_else(|| self.used.map(|v| 100. - v)),
        ];
        for window in &self.applicable {
            match window.as_str() {
                "5h" => values[0],
                "weekly" => values[1],
                "overall" => values[2],
                _ => None,
            }?;
        }
        if values.iter().flatten().any(|v| !(0.0..=100.).contains(v))
            || values.iter().all(Option::is_none)
        {
            return None;
        }
        Some((values, age.ceil() as u64))
    }
}
#[derive(Deserialize)]
struct Status {
    version: u32,
    #[serde(flatten)]
    routing: Routing,
    #[serde(flatten)]
    queue: Queue,
    stopped: bool,
}

pub type Check<T> = Result<T, &'static str>;
const BAD: &str = "Invalid hub data. Check routing and queue state.";
pub fn parse(data: &str, legacy: Option<(&str, bool)>, now: f64) -> Check<Board> {
    let (routing, queue, stopped) = if let Some((jobs, stop)) = legacy {
        (
            serde_json::from_str(data).map_err(|_| BAD)?,
            serde_json::from_str(jobs).map_err(|_| BAD)?,
            stop,
        )
    } else {
        let s: Status = serde_json::from_str(data).map_err(|_| BAD)?;
        if s.version != 1 {
            return Err("Unsupported runner status version");
        }
        (s.routing, s.queue, s.stopped)
    };
    let mut board = Board {
        stopped,
        ..Default::default()
    };
    let coordinator = routing
        .roles
        .get("coordinator")
        .and_then(|v| v.as_str())
        .unwrap_or("claude");
    for (name, c) in routing.lanes {
        if clean(&name) != name
            || name.is_empty()
            || name.starts_with('-')
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            || c.max_in_flight == 0
            || !(0.0..=100.).contains(&c.usage_cap)
        {
            return Err(BAD);
        }
        let host = match c.transport.as_str() {
            "ssh" => c.host,
            "scholarcal" if c.runtime.is_some_and(|v| !v.is_empty()) => c.device_id,
            _ => None,
        }
        .unwrap_or_default();
        let blocked = if queue.broken.contains_key(&name) {
            "BROKEN"
        } else if name == coordinator || c.role.as_deref() == Some("coordinator") {
            "COORDINATOR"
        } else if host.is_empty() || c.provider.is_empty() {
            "UNCONFIGURED"
        } else if c.reachable == Some(false) {
            "UNREACHABLE"
        } else {
            ""
        };
        let sample = queue.limits.get(&name).and_then(|s| s.readings(now));
        board.lanes.push(Lane {
            provider: clean(&c.provider),
            host: clean(&host),
            device: c.transport == "scholarcal",
            name,
            disabled: c.disabled,
            reason: clean(&c.disabled_reason.unwrap_or_default()),
            blocked,
            running: 0,
            max: c.max_in_flight,
            waiting: 0,
            cap: c.usage_cap,
            left: sample.map(|s| s.0).unwrap_or_default(),
            age: sample.map(|s| s.1),
        });
    }
    for mut job in queue.jobs {
        let waiting = matches!(job.status.as_str(), "queued" | "queued_cont");
        if job.lane == "auto" && waiting {
            board.auto += 1
        } else if let Ok(i) = board.lanes.binary_search_by(|l| l.name.cmp(&job.lane)) {
            let lane = &mut board.lanes[i];
            if waiting {
                lane.waiting += 1
            } else if matches!(job.status.as_str(), "running" | "dispatching") {
                lane.running += 1
            }
        }
        // Only complete, unaltered identities can be used for reconnect.
        if !job.repo.is_empty()
            && !job.key.is_empty()
            && clean(&job.repo) == job.repo
            && clean(&job.key) == job.key
        {
            job.lane = clean(&job.lane);
            job.status = clean(&job.status);
            job.branch = clean(&job.branch);
            job.title = clean(&job.title);
            job.wait_reason = job.wait_reason.map(|t| clean(&t));
            job.last_reply = job.last_reply.map(|t| clean(&t));
            board.jobs.push(job);
        }
    }
    Ok(board)
}

pub fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.next() {
                Some('[') => {
                    chars.by_ref().find(|v| ('@'..='~').contains(v));
                }
                Some(']') => {
                    chars.by_ref().find(|v| matches!(v, '\x07' | '\x1b'));
                }
                _ => {}
            }
        } else if !c.is_control() {
            out.push(c)
        }
    }
    for name in ["SCHOLARCAL_API_KEY", "API_SERVER_KEY"] {
        if let Ok(key) = std::env::var(name)
            && !key.is_empty()
        {
            out = out.replace(&key, "[redacted]")
        }
    }
    out
}
