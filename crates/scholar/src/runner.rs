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
    let mut matching = jobs
        .iter()
        .filter(|j| j["repo"] == b.repo && j["key"] == b.key);
    let first = matching.next();
    if matching.next().is_some() {
        return Err("Ambiguous job key. Review the queue before retrying.");
    }
    Ok(first.cloned())
}
impl Follow {
    #[cfg(all(test, unix))]
    pub fn start(c: &Client, b: &Brief) -> Check<Self> {
        Self::enqueue(c, b, &std::sync::atomic::AtomicBool::new(false))
    }
    pub fn enqueue(c: &Client, b: &Brief, cancel: &std::sync::atomic::AtomicBool) -> Check<Self> {
        let root = PathBuf::from(c.cli(&["state-dir"])?);
        if !root.is_absolute() || root.is_symlink() {
            return Err(BAD);
        }
        if queue(&root, b)?.is_none() {
            if b.reviewed.is_empty() {
                return Err("Job no longer exists. Refresh Jobs to reconnect.");
            }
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
                // Rotation can replace a log with a longer file between polls.
                // Compare an overlap before appending at the prior offset.
                let offset = self.raw.len().saturating_sub(256);
                let mut tail = [0; 256];
                let overlap = &self.raw[offset..];
                file.seek(SeekFrom::Start(offset as u64)).map_err(|_| BAD)?;
                if file.read_exact(&mut tail[..overlap.len()]).is_err()
                    || &tail[..overlap.len()] != overlap
                {
                    self.raw.clear();
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reconnect_tracks_rotation_continuation_and_terminal_receipts() {
        let dir = tempfile::tempdir().unwrap();
        let mut f = Follow {
            root: dir.path().into(),
            mid: String::new(),
            raw: Vec::new(),
        };
        let task = serde_json::from_value(
            json!({"repo":"demo/test","key":"A","lane":"a","status":"running"}),
        )
        .unwrap();
        let b = Brief::existing(&task);
        assert!(b.reviewed.is_empty());
        let state = dir.path().join("queue_state.json");
        let write = |jobs: Value| fs::write(&state, json!({"jobs":jobs}).to_string()).unwrap();
        let first = uuid::Uuid::new_v4();
        let second = uuid::Uuid::new_v4();
        let mut job = json!({"repo":b.repo,"key":b.key,"lane":"a","status":"running","mid":first,"transport":"ssh"});
        let log = |mid: uuid::Uuid, body: &str| {
            fs::write(dir.path().join(format!("{mid}.log")), body).unwrap()
        };
        write(json!([job]));
        log(first, "old ");
        assert!(f.read(&b).unwrap().0.contains("old"));
        log(first, "newer ");
        let text = f.read(&b).unwrap().0;
        assert!(text.contains("newer") && !text.contains("old"));
        job["mid"] = json!(second);
        job["replies"] = json!([{"status":"continue","reply":"first receipt"}]);
        write(json!([job]));
        log(second, "\x1b[31mcontinued ");
        let (text, done) = f.read(&b).unwrap();
        assert!(
            !done
                && text.contains("first receipt")
                && text.contains("continued")
                && !text.contains('\x1b')
        );
        job["status"] = json!("done");
        job["replies"]
            .as_array_mut()
            .unwrap()
            .push(json!({"status":"done","reply":"final receipt"}));
        write(json!([job]));
        let (text, done) = f.read(&b).unwrap();
        assert!(done && text.contains("final receipt") && !text.contains("Partial"));
        write(json!([job, job]));
        assert!(f.read(&b).is_err());
        fs::write(&state, "{").unwrap();
        assert!(f.read(&b).is_err());
    }
}
