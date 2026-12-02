//! Development builds only (`cfg(debug_assertions)`): the /api requests the engine doesn't answer yet go to the web app's
//! Python, run as a child process (webos/server/bridge.py) and spoken to over its stdin and stdout, so the whole app can
//! be tried on the desktop while the port goes on. No network port is opened. A release build has no bridge at all, so it
//! can never carry or run the Python.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};

type Pending = Arc<Mutex<HashMap<u64, Sender<(u16, String)>>>>;

struct Bridge {
    stdin: Mutex<ChildStdin>,
    pending: Pending,
    next: AtomicU64,
    _child: Mutex<Child>,
}

/// The web app's folder, beside this crate's.
fn webos() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("webos")
}

fn start() -> Option<Bridge> {
    let dir = webos();
    let python = if cfg!(windows) { dir.join(".venv").join("Scripts").join("python.exe") } else { dir.join(".venv").join("bin").join("python") };
    let mut child = Command::new(&python)
        .args(["-m", "server.bridge"])
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| eprintln!("bridge: could not start {}: {e} (run webos/start.sh once to make the venv)", python.display()))
        .ok()?;
    let stdout = child.stdout.take()?;
    let stdin = child.stdin.take()?;
    let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
    let waiting = pending.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            let id = v["id"].as_u64().unwrap_or(u64::MAX);
            let answer = (v["status"].as_u64().unwrap_or(500) as u16, v["body"].as_str().unwrap_or("").to_string());
            if let Some(tx) = waiting.lock().unwrap_or_else(|e| e.into_inner()).remove(&id) {
                let _ = tx.send(answer);
            }
        }
    });
    Some(Bridge { stdin: Mutex::new(stdin), pending, next: AtomicU64::new(1), _child: Mutex::new(child) })
}

static BRIDGE: OnceLock<Option<Bridge>> = OnceLock::new();

/// The Python's answer to a request, or None when the bridge can't be started.
pub fn ask(method: &str, path: &str, query: &str, body: &[u8]) -> Option<(u16, String)> {
    let b = BRIDGE.get_or_init(start).as_ref()?;
    let id = b.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = channel();
    b.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(id, tx);
    let line = json!({"id": id, "method": method, "path": path, "query": query, "body": String::from_utf8_lossy(body)}).to_string();
    {
        let mut w = b.stdin.lock().unwrap_or_else(|e| e.into_inner());
        if writeln!(w, "{line}").and_then(|_| w.flush()).is_err() {
            return Some((503, json!({"detail": "The development bridge to the Python has stopped."}).to_string()));
        }
    }
    // the slowest searches take a minute or two
    rx.recv_timeout(Duration::from_secs(600)).ok()
}
