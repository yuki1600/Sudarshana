"""The desktop app's development builds (desktop/src-tauri/src/bridge.rs) send here the /api requests the Rust engine
doesn't answer yet, so the whole app can be tried on the desktop while the port goes on (PLATFORM_PLAN.md phase 1).
One JSON line in per request and one out, over this process's stdin and stdout: no network port, nothing another
program on the machine could reach. Release builds of the desktop app have no bridge and never run this.

In: {"id", "method", "path", "query", "body"}; out: {"id", "status", "body"}. Requests are answered in parallel."""
import json
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

from server import auth

auth.REQUIRED = False   # the desktop app's own child process: its profile is the only user, and /api/auth/* stays in the app

from fastapi.testclient import TestClient  # noqa: E402

from server.app import app  # noqa: E402

_local = threading.local()


def _client() -> TestClient:
    # one per worker thread: each runs its requests through the app in-process
    if not hasattr(_local, "client"):
        _local.client = TestClient(app, base_url="http://127.0.0.1")
    return _local.client


def main() -> None:
    out, write = sys.stdout.buffer, threading.Lock()
    sys.stdout = sys.stderr   # a stray print must not land in the answers

    def answer(line: bytes) -> None:
        try:
            req = json.loads(line)
            url = req["path"] + ("?" + req["query"] if req.get("query") else "")
            r = _client().request(req["method"], url, content=req.get("body", "").encode(),
                                  headers={"content-type": "application/json"})
            msg = {"id": req["id"], "status": r.status_code, "body": r.text}
        except Exception as e:   # a broken line or a crash in a route: the app shows an error, the bridge goes on
            msg = {"id": req.get("id") if isinstance(req, dict) else None, "status": 500, "body": json.dumps({"detail": str(e)})}
        with write:
            out.write(json.dumps(msg).encode() + b"\n")
            out.flush()

    with ThreadPoolExecutor(8) as pool:
        for line in sys.stdin.buffer:
            if line.strip():
                pool.submit(answer, line)


if __name__ == "__main__":
    main()
