use super::lanes::*;
use std::{
    fs,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Install,
    Init,
}
impl Step {
    pub fn command(self) -> &'static str {
        match self {
            Self::Install => "npm i -g scholar-coordination",
            Self::Init => "scholar-coordination init",
        }
    }
}
#[derive(Debug)]
pub enum Hub {
    Missing(Step, String),
    Ready(Board),
}
#[derive(Debug, Clone)]
pub enum Request {
    Read,
    Setup(Step),
    Toggle(Box<Lane>, String),
}

const CLI: &str = "scholar-coordination";
const FAILED: &str = "Runner not reachable. Check installation, access or runner lock.";
const DAMAGED: &str = "Unreadable or incomplete state. Inspect the hub before retrying.";
pub(crate) struct Client {
    cwd: PathBuf,
    scripts: Option<PathBuf>,
    #[cfg(test)]
    path: Option<PathBuf>,
}
impl Client {
    pub(crate) fn here() -> Check<Self> {
        let hub = std::env::var_os("SCHOLAR_HUB_PATH").map(PathBuf::from);
        let scripts = std::env::var_os("SCHOLAR_RUNNER_DIR").map(PathBuf::from);
        let home =
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        Self::configured(hub, scripts, home)
    }
    fn configured(
        hub: Option<PathBuf>,
        scripts: Option<PathBuf>,
        home: Option<PathBuf>,
    ) -> Check<Self> {
        let conventional = home.map(|p| p.join("HermesWork"));
        let default_hub = conventional
            .as_ref()
            .map(|p| p.join("ops/sc-hub-scholarcal"));
        let cwd = hub
            .or_else(|| default_hub.clone().filter(|p| p.is_dir()))
            .map_or_else(|| std::env::current_dir().map_err(|_| DAMAGED), Ok)?;
        let scripts = scripts.or_else(|| {
            if default_hub.as_ref() == Some(&cwd) {
                conventional
                    .map(|p| p.join("lane-coordinator/skills/scholar-coordination/scripts"))
                    .filter(|p| p.join("runner.ts").is_file())
            } else {
                None
            }
        });
        if !cwd.is_absolute()
            || !cwd.is_dir()
            || scripts.as_ref().is_some_and(|p| {
                !p.is_absolute()
                    || !p.join("runner.ts").is_file()
                    || !p.join("state_dir.ts").is_file()
            })
        {
            return Err("Runner not reachable. Check SCHOLAR_HUB_PATH and SCHOLAR_RUNNER_DIR.");
        }
        Ok(Self {
            cwd,
            scripts,
            #[cfg(test)]
            path: None,
        })
    }
    fn call(&self, program: &str, args: &[&str]) -> Check<Option<String>> {
        // Use npm's Node entry points directly. Windows .cmd shims would
        // pass operator-supplied reasons through a command interpreter.
        #[cfg(windows)]
        let mut cmd = if matches!(program, CLI | "npm") && self.scripts.is_none() {
            let path = std::env::var_os("PATH").ok_or(FAILED)?;
            let entry = if program == CLI {
                "node_modules/scholar-coordination/dist/scripts/cli.js"
            } else {
                "node_modules/npm/bin/npm-cli.js"
            };
            let Some(script) = std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|dir| dir.join(entry))
                .find(|p| p.is_file())
            else {
                return Ok(None);
            };
            let mut node = Command::new("node");
            node.arg(script);
            node
        } else {
            Command::new(program)
        };
        #[cfg(not(windows))]
        let mut cmd = Command::new(program);
        if let Some(dir) = &self.scripts
            && program == CLI
        {
            cmd = self.source_command(dir, args)?;
        } else {
            cmd.args(args);
        }
        #[cfg(test)]
        if let Some(path) = &self.path {
            cmd.env("PATH", path);
        }
        let mut child = match cmd
            .current_dir(&self.cwd)
            .env_remove("SCHOLARCAL_API_KEY")
            .env_remove("API_SERVER_KEY")
            .env_remove("LANE_REPO")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(FAILED),
        };
        let pipe = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        thread::spawn(move || {
            let mut s = String::new();
            let _ = tx.send(pipe.take(8 * 1024 * 1024).read_to_string(&mut s).map(|_| s));
        });
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|_| FAILED)? {
                if !status.success() {
                    return Err(FAILED);
                }
                return rx
                    .recv_timeout(Duration::from_secs(1))
                    .map_err(|_| FAILED)?
                    .map(|s| Some(s.trim().into()))
                    .map_err(|_| FAILED);
            }
            if start.elapsed() > Duration::from_secs(if program == "npm" { 120 } else { 10 }) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Timed out. Refresh before retrying.");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    fn source_command(&self, dir: &std::path::Path, args: &[&str]) -> Check<Command> {
        let mut cmd = Command::new("node");
        match args {
            ["state-dir"] => {
                cmd.arg(dir.join("state_dir.ts")).arg(&self.cwd);
            }
            [
                "runner",
                operation @ ("status" | "lane" | "enqueue"),
                rest @ ..,
            ] => {
                cmd.arg(dir.join("runner.ts"))
                    .arg("--repo")
                    .arg(&self.cwd)
                    .arg(operation)
                    .args(rest);
            }
            _ => return Err(FAILED),
        }
        Ok(cmd)
    }
    pub(crate) fn cli(&self, args: &[&str]) -> Check<String> {
        self.call(CLI, args)?.ok_or(FAILED)
    }
    pub(crate) fn probe(&self) -> Check<Hub> {
        let node = "Not set up. Install Node.js 22.18 or newer on this hub.";
        let version = self.call("node", &["--version"])?.ok_or(node)?;
        let mut parts = version
            .trim_start_matches('v')
            .split('.')
            .map(|v| v.parse::<u32>().unwrap_or(0));
        if (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) < (22, 18) {
            return Err(node);
        }
        let missing = |step| Ok(Hub::Missing(step, clean(&self.cwd.to_string_lossy())));
        if self.scripts.is_none() && self.call(CLI, &["--version"])?.is_none() {
            self.call("npm", &["--version"])?
                .ok_or("Not set up. npm is required for installation.")?;
            return missing(Step::Install);
        }
        let state = self.cli(&["state-dir"])?;
        let root = PathBuf::from(state.strip_prefix("missing ").unwrap_or(&state));
        if !root.is_absolute() {
            return Err(DAMAGED);
        }
        let routing = root.join("routing.json");
        if !routing.try_exists().map_err(|_| DAMAGED)? {
            if root.is_symlink() || routing.is_symlink() {
                return Err(DAMAGED);
            }
            if root.try_exists().map_err(|_| DAMAGED)?
                && fs::read_dir(&root).map_err(|_| DAMAGED)?.next().is_some()
            {
                return Err(DAMAGED);
            }
            if self.scripts.is_some() {
                return Err("Runner not reachable. Initialize the configured hub first.");
            }
            return missing(Step::Init);
        }
        let now = || chrono::Utc::now().timestamp_millis() as f64 / 1000.;
        match self.cli(&["runner", "status", "--json"]) {
            Ok(json) if json.starts_with(['{', '[']) => {
                return parse(&json, None, now()).map(Hub::Ready);
            }
            Err(e) if e != FAILED => return Err(e),
            _ => {
                self.cli(&["runner", "status"])?;
            }
        }
        let data = fs::read_to_string(routing).map_err(|_| DAMAGED)?;
        let queue = match fs::read_to_string(root.join("queue_state.json")) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => r#"{"jobs":[]}"#.into(),
            Err(_) => return Err(DAMAGED),
        };
        parse(
            &data,
            Some((&queue, root.join("STOP").try_exists().map_err(|_| DAMAGED)?)),
            now(),
        )
        .map(Hub::Ready)
    }
    fn run(&self, request: Request) -> Check<Hub> {
        match &request {
            Request::Read => return self.probe(),
            Request::Setup(step) => {
                if !matches!(self.probe()?,Hub::Missing(current,_) if current==*step) {
                    return Err("Setup changed. Refresh first.");
                }
                match step {
                    Step::Install => {
                        self.call("npm", &["i", "-g", CLI])?.ok_or(FAILED)?;
                    }
                    Step::Init => {
                        self.cli(&["init"])?;
                    }
                }
                self.cli(&["--version"])?;
            }
            Request::Toggle(lane, reason) => {
                let Hub::Ready(board) = self.probe()? else {
                    return Err(DAMAGED);
                };
                if reason.trim().is_empty()
                    || clean(reason) != *reason
                    || !board.lanes.iter().any(|l| {
                        l.name == lane.name
                            && l.disabled == lane.disabled
                            && l.running == lane.running
                            && l.reason == lane.reason
                    })
                {
                    return Err("Review changed or invalid. Refresh first.");
                }
                if lane.disabled {
                    self.cli(&["runner", "lane", "enable", &lane.name])?;
                } else {
                    self.cli(&["runner", "lane", "disable", &lane.name, reason])?;
                }
            }
        }
        let result = self.probe()?;
        if let Request::Setup(step) = &request
            && matches!(result,Hub::Missing(current,_) if current==*step)
        {
            return Err(FAILED);
        }
        Ok(result)
    }
}
pub fn execute(request: Request) -> Check<Hub> {
    Client::here()?.run(request)
}
pub fn setup() -> Check<()> {
    let mut hub = execute(Request::Read)?;
    loop {
        match hub {
            Hub::Ready(board) => {
                println!(
                    "Verified runner status. {} lanes configured. {}",
                    board.lanes.len(),
                    if board.stopped {
                        "Loop stopped."
                    } else {
                        "Dispatch loop not started by setup."
                    }
                );
                return Ok(());
            }
            Hub::Missing(step, cwd) => {
                eprintln!(
                    "Not set up in {cwd}\n{}\n{}",
                    step.command(),
                    if step == Step::Install {
                        "Global install. Project initialization needs separate approval."
                    } else {
                        "Initialize this checkout only."
                    }
                );
                if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
                    return Err("Interactive consent required.");
                }
                eprint!("Proceed? [y/N] ");
                io::stderr().flush().map_err(|_| FAILED)?;
                let mut line = String::new();
                io::stdin().read_line(&mut line).map_err(|_| FAILED)?;
                if !matches!(line.trim(), "y" | "yes" | "Y") {
                    return Ok(());
                }
                hub = execute(Request::Setup(step))?;
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn isolated_install_init_and_toggles() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().canonicalize().unwrap();
        let client = Client {
            cwd: dir.clone(),
            scripts: None,
            path: Some(dir.clone()),
        };
        let script = |name: &str, body: &str| {
            let path = dir.join(name);
            fs::write(&path,format!("#!/bin/sh\nset -eu\ntest -z \"${{SCHOLARCAL_API_KEY+x}}\"\necho \"$PWD $0 $*\" >> calls\n{body}\n")).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap()
        };
        assert!(client.probe().unwrap_err().contains("Node"));
        script("node", "echo v22.18.0");
        script(
            "npm",
            "if [ \"$1\" = --version ]; then echo 11; else exit 1; fi",
        );
        assert!(matches!(client.probe(), Ok(Hub::Missing(Step::Install, _))));
        assert!(client.run(Request::Setup(Step::Install)).is_err());
        script(
            "npm",
            "if [ \"$1\" = --version ]; then echo 11; else /bin/mv stub scholar-coordination; fi",
        );
        script(
            "stub",
            r#"
case "$*" in
 --version) echo 1 ;;
 state-dir) if test -f state/routing.json; then echo "$PWD/state"; else echo "missing $PWD/state"; fi ;;
 init) /bin/mkdir state; echo '{"lanes":{"x":{"provider":"Codex","host":"desk","usage_cap":90,"max_in_flight":1,"transport":"ssh"}}}' > state/routing.json ;;
 "runner status --json") exit 1 ;;
 "runner status") echo ok ;;
 "runner enqueue --from-jobs "*) test "$#" = 4; echo "$4" > payload_path; /bin/cp "$4" payload; /usr/bin/printf '{"jobs":%s}' "$(/bin/cat payload)" > state/queue_state.json ;;
 "runner lane disable x pause now") test "$#" = 5; test "$5" = "pause now" ;;
 "runner lane enable x") test "$#" = 4 ;;
 *) exit 1 ;;
esac"#,
        );
        assert!(matches!(
            client.run(Request::Setup(Step::Install)),
            Ok(Hub::Missing(Step::Init, _))
        ));
        assert!(!dir.join("state").exists());
        let Hub::Ready(mut board) = client.run(Request::Setup(Step::Init)).unwrap() else {
            panic!()
        };
        assert!(client.run(Request::Setup(Step::Init)).is_err());
        let queue = dir.join("state/queue_state.json");
        let sample = |used: u32| {
            fs::write(&queue,serde_json::json!({"jobs":[],"limits":{"x":{"at":chrono::Utc::now().timestamp(),"usedPercent":used}}}).to_string()).unwrap()
        };
        sample(30);
        let Hub::Ready(ready) = client.probe().unwrap() else {
            panic!()
        };
        let brief = crate::screen::handoff::Brief::new("x", "Review sync", &ready, true).unwrap();
        sample(90);
        assert!(crate::runner::Follow::start(&client, &brief).is_err());
        assert!(!dir.join("payload").exists());
        sample(30);
        crate::runner::Follow::start(&client, &brief).unwrap();
        assert!(
            !std::path::Path::new(fs::read_to_string(dir.join("payload_path")).unwrap().trim())
                .exists()
        );
        let mut payload: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("payload")).unwrap()).unwrap();
        assert_eq!(payload[0]["prompt"], "Review sync");
        payload[0]["status"] = "done".into();
        payload[0]["replies"] = serde_json::json!([{"status":"done","reply":"Finished"}]);
        fs::write(&queue, serde_json::json!({"jobs":payload}).to_string()).unwrap();
        let mut follow = crate::runner::Follow::start(&client, &brief).unwrap();
        let (text, done) = follow.read(&brief).unwrap();
        assert!(done && text.contains("Finished"));
        assert_eq!(
            fs::read_to_string(dir.join("calls"))
                .unwrap()
                .matches("runner enqueue")
                .count(),
            1
        );
        sample(30);
        let mut lane = board.lanes.remove(0);
        client
            .run(Request::Toggle(Box::new(lane.clone()), "pause now".into()))
            .unwrap();
        let path = dir.join("state/routing.json");
        let data = fs::read_to_string(&path)
            .unwrap()
            .replace("\"provider\"", "\"disabled\":true,\"provider\"");
        fs::write(&path, &data).unwrap();
        lane.disabled = true;
        client
            .run(Request::Toggle(Box::new(lane), "private reason".into()))
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), data);
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        assert!(calls.lines().all(|l| l.starts_with(dir.to_str().unwrap())));
        assert!(calls.contains("npm i -g scholar-coordination"));
        assert!(calls.contains("runner lane enable x"));
        assert!(!calls.contains("private reason") && !calls.contains("runner run"));
        fs::write(&path, "{").unwrap();
        assert!(client.probe().is_err());
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    #[test]
    fn configured_source_hub_uses_project_for_each_command() {
        let home = tempfile::tempdir().unwrap();
        let work = home.path().join("HermesWork");
        let repo = work.join("ops/sc-hub-scholarcal");
        let dir = work.join("lane-coordinator/skills/scholar-coordination/scripts");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&dir).unwrap();
        for file in ["runner.ts", "state_dir.ts"] {
            fs::write(dir.join(file), "").unwrap();
        }
        let c = Client::configured(None, None, Some(home.path().into())).unwrap();
        assert_eq!(c.scripts, Some(dir.clone()));
        let cmd = c
            .source_command(&dir, &["runner", "status", "--json"])
            .unwrap();
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                dir.join("runner.ts").as_os_str(),
                "--repo".as_ref(),
                repo.as_os_str(),
                "status".as_ref(),
                "--json".as_ref()
            ]
        );
        let cmd = c.source_command(&dir, &["state-dir"]).unwrap();
        assert_eq!(cmd.get_args().last(), Some(repo.as_os_str()));
        assert!(c.source_command(&dir, &["runner", "run"]).is_err());
        assert!(Client::configured(Some("relative".into()), None, None).is_err());
    }
}
