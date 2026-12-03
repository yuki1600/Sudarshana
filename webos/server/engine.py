"""The Rust engine (../engine: the module sudarshana_engine, which start.sh builds). It answers the /api routes it has taken
over from the Python (PLATFORM_PLAN.md section 8), with the same answers, before the Python routes see them; the desktop
app answers every request with the same engine, so a route ported here is a route both platforms share.

A request the engine can't answer yet (a setting whose calculation isn't ported, say) comes back None and the Python
route answers it as before. SUDARSHANA_ENGINE=off leaves every request to the Python (the parity checks use it).
Without the module the Python answers everything, as before the engine existed."""
import gzip
import hashlib
import json
import os
import threading
from collections import OrderedDict

from fastapi import HTTPException
from starlette.concurrency import run_in_threadpool

from core_logic import ephemeris as E
from . import settings as SET

try:
    import sudarshana_engine as ENGINE
except ImportError:
    ENGINE = None

DATA = os.path.normpath(os.path.join(os.path.dirname(__file__), "..", "data"))
DATABASES = os.path.normpath(os.path.join(os.path.dirname(__file__), "..", "databases"))


def _zone_dirs() -> list:
    """Where zoneinfo looks, in its order: its path (data/zoneinfo, server/__init__.py), then the tzdata package."""
    import zoneinfo
    dirs = [d for d in zoneinfo.TZPATH if os.path.isdir(d)]
    try:
        import tzdata
        dirs.append(os.path.join(os.path.dirname(tzdata.__file__), "zoneinfo"))
    except ImportError:
        pass
    return dirs


if ENGINE is not None:
    ENGINE.init(E.DEFAULT_EPHE_PATH, E.JPL_EPHE_PATH, E.KERNEL_PATH, DATA, DATABASES, _zone_dirs())
    # this server's defaults, the same as data/settings_schema.json's in the app; the tests pin their own before the app loads
    ENGINE.set_defaults(json.dumps({o["key"]: o["default"] for o in SET.OPTIONS}))
ON = ENGINE is not None and os.environ.get("SUDARSHANA_ENGINE", "on").lower() != "off"


async def _send_json(send, status: int, body: bytes, gzipped: bool = False) -> None:
    headers = [(b"content-type", b"application/json"), (b"content-length", str(len(body)).encode())]
    if gzipped:   # the gzip middleware passes an answer that has its encoding on as it is
        headers += [(b"content-encoding", b"gzip"), (b"vary", b"Accept-Encoding")]
    await send({"type": "http.response.start", "status": status, "headers": headers})
    await send({"type": "http.response.body", "body": body})


# An answer this big (a Research tab database, the Rodden list) is gzipped once and kept, as the Python routes keep theirs:
# the engine gives back the same bytes each time, and the gzip middleware would compress megabytes for every request
# (level 9, on the event loop: 0.6 s for Finance's 10 MB).
KEEP_GZIPPED = 1 << 20
_GZIPPED: OrderedDict = OrderedDict()
_GZIPPED_LOCK = threading.Lock()


def _gzipped(body: bytes) -> bytes:
    """``body`` gzipped, kept by its digest (the last 8)."""
    key = hashlib.blake2b(body, digest_size=16).digest()
    with _GZIPPED_LOCK:
        if key in _GZIPPED:
            _GZIPPED.move_to_end(key)
            return _GZIPPED[key]
    out = gzip.compress(body, 6)
    with _GZIPPED_LOCK:
        _GZIPPED[key] = out
        while len(_GZIPPED) > 8:
            _GZIPPED.popitem(last=False)
    return out


class EngineRoutes:
    """ASGI middleware that lets the engine answer its routes. main.py adds it first, so it sits innermost, next to the
    routes: every request has passed the host check, the sign-in gate and the body limit before it gets here, and its
    answer gets the same headers and compression as a Python route's."""

    def __init__(self, app):
        self.app = app

    async def __call__(self, scope, receive, send):
        if not ON or scope["type"] != "http" or not ENGINE.serves(scope["method"], scope["path"]):
            return await self.app(scope, receive, send)
        messages, body = [], b""
        try:
            while True:
                m = await receive()
                messages.append(m)
                if m["type"] != "http.request":
                    break
                body += m.get("body", b"")
                if not m.get("more_body", False):
                    break
        except HTTPException as e:   # BodyLimit's 413, raised as the body arrives
            return await _send_json(send, e.status_code, json.dumps({"detail": e.detail}).encode())
        out = await run_in_threadpool(ENGINE.handle, scope["method"], scope["path"], scope["query_string"].decode("latin-1"), body)
        if out is None:
            # not the engine's yet for this request: the Python route answers, reading the same body
            pending = iter(messages)

            async def replay():
                return next(pending, None) or await receive()
            return await self.app(scope, replay, send)
        status, body = out
        if len(body) >= KEEP_GZIPPED and b"gzip" in dict(scope["headers"]).get(b"accept-encoding", b""):
            return await _send_json(send, status, await run_in_threadpool(_gzipped, body), gzipped=True)
        await _send_json(send, status, body)
