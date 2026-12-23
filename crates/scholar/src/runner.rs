use crate::screen::{
    handoff::Brief,
    hub::{Client, Hub},
    lanes::{Check, clean},
};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
const BAD: &str = "Cannot verify runner state. Check Jobs before retrying.";
pub struct Follow {
    root: PathBuf,
    mid: String,
    raw: Vec<u8>,
}
fn queue(root: &Path, b: &Brief) -> Check<Option<Value>> {
    let path = root.join("queue_state.json");
    if !path.try_exists().map_err(|_| BAD)? {
        return Ok(None);
    }
    let value: Value =
        serde_json::from_slice(&fs::read(path).map_err(|_| BAD)?).map_err(|_| BAD)?;
    let jobs = value["jobs"].as_array().ok_or(BAD)?;
    Ok(jobs
        .iter()
        .find(|j| j["repo"] == b.repo && j["key"] == b.key)
        .cloned())
}
impl Follow {
    #[cfg(test)]
    pub fn start(c: &Client, b: &Brief) -> Check<Self> {
        Self::enqueue(c, b, &std::sync::atomic::AtomicBool::new(false))
    }
    pub fn enqueue(c: &Client, b: &Brief, cancel: &std::sync::atomic::AtomicBool) -> Check<Self> {
        let root = PathBuf::from(c.cli(&["state-dir"])?);
        if !root.is_absolute() || root.is_symlink() {
            return Err(BAD);
        }
        if queue(&root, b)?.is_none() {
            let Hub::Ready(board) = c.probe()? else {
                return Err(BAD);
            };
            if !b.reviewed.iter().any(|(name, p, h)| {
                board.lanes.iter().any(|l| {
                    l.name == *name && l.host == *h && l.provider == *p && l.status() == "READY"
                })
            }) {
                return Err("Capacity changed. Review Lanes before retrying.");
            }
            let file = tempfile::NamedTempFile::new().map_err(|_| BAD)?;
            if file
                .path()
                .starts_with(std::env::current_dir().map_err(|_| BAD)?)
            {
                return Err(BAD);
            }
            serde_json::to_writer(file.as_file(), &[b]).map_err(|_| BAD)?;
            if cancel.load(std::sync::atomic::Ordering::Acquire) {
                return Err("Interrupted before enqueue.");
            }
            let result = c.cli(&[
                "runner",
                "enqueue",
                "--from-jobs",
                file.path().to_str().ok_or(BAD)?,
            ]);
            drop(file);
            if queue(&root, b)?.is_none() {
                result?;
                return Err(BAD);
            }
        }
        Ok(Self {
            root,
            mid: String::new(),
            raw: vec![],
        })
    }
    pub fn read(&mut self, b: &Brief) -> Check<(String, bool)> {
        let j = queue(&self.root, b)?.ok_or(BAD)?;
        let field = |v: &Value| {
            clean(&v.as_str().map(String::from).unwrap_or_else(|| {
                if v.is_null() {
                    String::new()
                } else {
                    v.to_string()
                }
            }))
        };
        let status = j["status"].as_str().ok_or(BAD)?;
        let active = matches!(status, "queued" | "queued_cont" | "dispatching" | "running");
        let mut text = format!(
            "Job {} @{} {} {} {}",
            b.key,
            field(&j["lane"]),
            field(&j["status"]),
            field(&j["wait_reason"]),
            field(&j["error"])
        );
        if self.root.join("STOP").exists() {
            text.push_str("\nStopped. Operator must resume runner run.")
        }
        for r in j["replies"].as_array().into_iter().flatten() {
            text += &format!(
                "\n{} {}  {}",
                field(&r["at"]),
                field(&r["status"]),
                field(&r["reply"])
            );
        }
        if active {
            text += "\nWaiting for reply"
        }
        if status == "running"
            && j["transport"] == "ssh"
            && let Some(mid) = j["mid"].as_str()
            && uuid::Uuid::parse_str(mid).is_ok_and(|id| id.to_string() == mid)
        {
            let path = self.root.join(format!("{mid}.log"));
            if let Ok(meta) = path.symlink_metadata()
                && meta.is_file()
            {
                if mid != self.mid || meta.len() < self.raw.len() as u64 {
                    self.raw.clear();
                    self.mid = mid.into()
                }
                let mut file = fs::File::open(path).map_err(|_| BAD)?;
                file.seek(SeekFrom::Start(self.raw.len() as u64))
                    .map_err(|_| BAD)?;
                file.take(1_048_576u64.saturating_sub(self.raw.len() as u64))
                    .read_to_end(&mut self.raw)
                    .map_err(|_| BAD)?;
                // Re-sanitize the accumulated bytes and withhold the trailing token across reads.
                let raw = String::from_utf8_lossy(&self.raw);
                if let Some(i) = raw.rfind(char::is_whitespace) {
                    text += &format!("\nPartial  {}", clean(&raw[..i]))
                }
            }
        }
        Ok((text, !active))
    }
}
