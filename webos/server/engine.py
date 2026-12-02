"""The Rust engine (../engine: the module sudarshana_engine, which start.sh builds). It answers the /api routes it has taken
over from the Python (PLATFORM_PLAN.md section 8), with the same answers, before the Python routes see them; the desktop
app answers every request with the same engine, so a route ported here is a route both platforms share.

A request the engine can't answer yet (a setting whose calculation isn't ported, say) comes back None and the Python
route answers it as before. SUDARSHANA_ENGINE=off leaves every request to the Python (the parity checks use it).
Without the module the Python answers everything, as before the engine existed."""
import json
import os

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


async def _send_json(send, status: int, body: bytes) -> None:
    await send({"type": "http.response.start", "status": status,
                "headers": [(b"content-type", b"application/json"), (b"content-length", str(len(body)).encode())]})
    await send({"type": "http.response.body", "body": body})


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
        await _send_json(send, out[0], out[1])
