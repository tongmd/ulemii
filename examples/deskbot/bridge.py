"""One loopback adapter per body. Python 3.11+. Only real USB requires pyserial."""

import argparse
import hashlib
import hmac
import http.server
import json
import os
import pathlib
import re
import secrets
import sqlite3
import sys
import threading
import time

from body import SerialBody, VirtualBody, Unavailable, _unique, validate_snapshot
from demo import Timeline, private_host, workspace


def digest(*parts):
    return hashlib.sha256(json.dumps(parts, separators=(",", ":")).encode()).hexdigest()


def stamp(row):
    return digest(row["target"], row["boot"], row["round"], row["revision"])[:32]


def round_id(row):
    return digest(row["target"], row["boot"], row["round"])


def valid(q):
    fields = {"owner", "action", "binding", "op_id", "stamp", "code", "minutes"}
    if (
        not isinstance(q, dict)
        or set(q) != fields
        or type(q["minutes"]) is not int
        or not 1 <= q["minutes"] <= 60
        or any(not isinstance(q[k], str) for k in fields - {"minutes"})
        or not re.fullmatch("[0-9a-f]{64}", q["owner"])
    ):
        return False
    if q["action"] in ("read", "open"):
        return not any(q[k] for k in ("op_id", "code", "stamp", "binding"))
    if not re.fullmatch(r"[A-Za-z0-9_.-]{1,96}", q["op_id"]):
        return False
    if q["action"] == "retire":
        return not any(q[k] for k in ("code", "stamp", "binding"))
    if q["action"] == "pair":
        return not q["binding"] and not q["stamp"] and bool(re.fullmatch("[0-9]{6}", q["code"]))
    if q["code"] or not re.fullmatch("[0-9a-f]{32}", q["binding"]):
        return False
    if q["action"] == "disconnect":
        return not q["stamp"]
    return q["action"] in {"start", "pause", "resume", "cancel"} and bool(
        re.fullmatch("[0-9a-f]{32}", q["stamp"])
    )


class Adapter:
    def __init__(
        self, body, database, *, clock=time.monotonic, announce=lambda _: None, town=None, trace=None
    ):
        self.body, self.clock, self.announce, self.town = body, clock, announce, town
        self.trace = trace
        self.lock = threading.Lock()
        self.db = sqlite3.connect(database, check_same_thread=False)
        self.db.executescript("""
          CREATE TABLE IF NOT EXISTS pairing (
            slot INTEGER PRIMARY KEY CHECK(slot=1), owner TEXT, binding TEXT, target TEXT, pair_op TEXT,
            prior TEXT, prior_round TEXT);
          INSERT OR IGNORE INTO pairing(slot) VALUES(1);
          CREATE TABLE IF NOT EXISTS ops (id TEXT PRIMARY KEY, fingerprint TEXT, result TEXT);
        """)
        self.code, self.snapshot, self.sampled = None, None, 0
        self.discovering = not body.simulated
        self.expires, self.attempts = 0, 0
        owner, _, target, *_ = self.pairing()
        if target and not body.simulated:
            body.accept_target = lambda device: digest(device) == target
        if not owner:
            self.issue()

    def pairing(self):
        return self.db.execute(
            "SELECT owner,binding,target,pair_op,prior,prior_round FROM pairing WHERE slot=1"
        ).fetchone()

    def issue(self):
        self.code = f"{secrets.randbelow(1000000):06}"
        self.expires, self.attempts = self.clock() + 300, 0
        self.announce(self.code)

    def _remember(self, row):
        if not row:
            raise Unavailable()
        validate_snapshot(row)
        # The current controller and the owner of the last observed round
        # can differ. Changing grants cannot transfer a historical result.
        owner, _, target, _, _, seen = self.pairing()
        if owner and target == digest(row["target"]) and seen != round_id(row):
            with self.db:
                self.db.execute(
                    "UPDATE pairing SET prior=?,prior_round=? WHERE slot=1", (owner, round_id(row))
                )
        self.snapshot, self.sampled = row, self.clock()
        return row

    def sample(self, *, fresh=False):
        if not fresh and self.snapshot and self.clock() - self.sampled < 0.30:
            return self.snapshot
        try:
            return self._remember(self.body.read())
        except (Unavailable, ValueError):
            self.snapshot = None
            raise Unavailable() from None

    def _view(self, owner, result, *, offline=False):
        current, binding, target, _, prior, prior_round = self.pairing()
        view = dict(state="unpaired", result=result, simulated=self.body.simulated)
        if result == "revoked":
            return view
        if not current:
            if self.discovering and not self.body.boot and result in ("ok", "offline"):
                view["state"] = "discovering"
                if self.body.problem:
                    view["problem"] = self.body.problem
            return view
        if result == "occupied" or not hmac.compare_digest(owner, current):
            return dict(view, state="occupied")
        view.update(binding=binding, state="offline")
        row = self.snapshot
        if offline or not row or target != digest(row["target"]):
            if not self.body.simulated and self.body.problem:
                view["problem"] = self.body.problem
            return view
        elapsed = round(1000 * max(0, self.clock() - self.sampled)) if row["phase"] == "running" else 0
        view.update(
            state="connected",
            stamp=stamp(row),
            phase=row["phase"],
            minutes=row["minutes"],
            remaining_ms=max(0, row["remaining_ms"] - elapsed),
            feedback=row["feedback"],
            capabilities=["start", "pause", "resume", "cancel", "caption", "expression", "touch", "voice"]
            if not self.body.simulated
            else ["start", "pause", "resume", "cancel", "simulate"],
        )
        # Do not carry another app's completion or cancelled duration into a
        # newly paired view. Keep the device stamp for the next CAS.
        if (
            prior
            and prior != owner
            and prior_round == round_id(row)
            and row["phase"] in ("finished", "ready")
        ):
            view.update(phase="ready", minutes=0, feedback="none")
        if self.town:
            self.town.observe(row)
            view["town"] = self.town.status
        return view

    def _revoke(self):
        with self.db:
            # The cable may have gone away between a write and its reply.
            # Require the same controller until the round can be reconciled.
            if (
                self.snapshot is None
                and self.db.execute("SELECT 1 FROM ops WHERE result='pending' LIMIT 1").fetchone()
            ):
                self.db.execute("UPDATE pairing SET prior=owner,prior_round='unknown' WHERE slot=1")
            self.db.execute("UPDATE pairing SET owner=NULL,binding=NULL,pair_op=NULL WHERE slot=1")
            self.db.execute("DELETE FROM ops")
        self.snapshot = None
        if self.town:
            self.town.disconnect()
        self.body.release()
        self.discovering = False
        self.issue()

    def request(self, q):
        if not valid(q):
            raise ValueError("invalid request")
        started = self.clock()
        with self.lock:
            try:
                view = self._request(dict(q, action="read") if q["action"] == "open" else q)
            except Unavailable:
                self.snapshot = None
                view = self._view(q["owner"], "offline", offline=True)
            if self.trace:
                try:
                    current = self.snapshot
                    token = None
                    if current and view.get("phase") in ("running", "paused", "finished"):
                        token = round_id(current)
                    self.trace.record(q["action"], view, started, token)
                except OSError:
                    self.trace = None
                    print("Recording stopped. Check the output file.", file=sys.stderr)
            return view

    def _request(self, q):
        owner, action = q["owner"], q["action"]
        current, binding, target, paired, prior, prior_round = self.pairing()
        if action == "pair":
            claim = digest(q["op_id"], q["code"])
            if current:
                if current == owner and hmac.compare_digest(paired, claim):
                    self.sample()
                    return self._view(owner, "replayed")
                return self._view(owner, "occupied")
            if self.clock() >= self.expires or self.attempts >= 5:
                return self._view(owner, "expired")
            if not hmac.compare_digest(self.code, q["code"]):
                self.attempts += 1
                return self._view(owner, "bad_code")
            self.discovering = not self.body.simulated
            row = self.sample(fresh=True)
            if target and target != digest(row["target"]):
                return self._view(owner, "different_device")
            if (
                prior
                and prior != owner
                and row["phase"] in {"running", "paused"}
                and prior_round in ("unknown", round_id(row))
            ):
                return self._view(owner, "finish_first")
            target = digest(row["target"])
            if not self.body.simulated:
                self.body.accept_target = lambda device: digest(device) == target
            with self.db:
                round_owner = owner if row["phase"] in ("running", "paused") else prior or owner
                self.db.execute(
                    "UPDATE pairing SET owner=?,binding=?,target=?,pair_op=?,prior=?,prior_round=? WHERE slot=1",
                    (owner, secrets.token_hex(16), target, claim, round_owner, round_id(row)),
                )
            self.code = None
            return self._view(owner, "paired")

        if not current or not hmac.compare_digest(current, owner):
            return self._view(owner, "ok" if action == "read" else "revoked")
        if action not in ("read", "retire") and not hmac.compare_digest(binding, q["binding"]):
            return self._view(owner, "revoked")
        if action in ("disconnect", "retire"):
            self._revoke()
            return self._view(owner, "disconnected")

        row = self.sample()
        if target != digest(row["target"]):
            return self._view(owner, "different_device", offline=True)
        if action == "read":
            return self._view(owner, "ok")

        op = digest(binding, q["op_id"])
        fingerprint = digest(action, q["stamp"], q["minutes"])
        receipt = self.db.execute("SELECT fingerprint,result FROM ops WHERE id=?", (op,)).fetchone()
        if receipt:
            if receipt[0] != fingerprint:
                return self._view(owner, "conflict")
            if receipt[1] != "pending":
                return self._view(owner, "replayed" if receipt[1] == "applied" else receipt[1])
            # A detached USB cable may hide an applied write. A fresh device
            # read determines the outcome, never a blind toggle or cue replay.
            row = self.sample(fresh=True)
            if target != digest(row["target"]):
                return self._view(owner, "different_device", offline=True)
            if row["tag"] == op[:16]:
                self._receipt(op, fingerprint, "applied")
                return self._view(owner, "replayed")
        if stamp(row) != q["stamp"]:
            self._receipt(op, fingerprint, "stale")
            return self._view(owner, "stale")
        self._receipt(op, fingerprint, "pending")
        try:
            changed = self._remember(self.body.command(action, row, op[:16], q["minutes"]))
        except (ValueError, Unavailable):
            self.snapshot = None
            raise Unavailable() from None
        if (
            changed["target"] != row["target"]
            or changed["boot"] != row["boot"]
            or changed["result"] not in {"applied", "stale", "busy", "active"}
            or changed["result"] == "applied"
            and (changed["tag"] != op[:16] or changed["revision"] == row["revision"])
        ):
            raise Unavailable()
        self._receipt(op, fingerprint, changed["result"])
        return self._view(owner, changed["result"])

    def _receipt(self, op, fingerprint, result):
        with self.db:
            self.db.execute("INSERT OR REPLACE INTO ops VALUES(?,?,?)", (op, fingerprint, result))
            self.db.execute("DELETE FROM ops WHERE rowid <= (SELECT max(rowid)-512 FROM ops)")

    def poll(self):
        with self.lock:
            current, _, target, *_ = self.pairing()
            if not current:
                if self.clock() >= self.expires or self.attempts >= 5:
                    self.issue()
                if self.discovering:
                    self.body.discover()
                return
            try:
                row = self.sample()
                if self.town and digest(row["target"]) == target:
                    self.town.observe(row)
            except Unavailable:
                pass


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if (
            self.path != "/v1/focus"
            or self.headers.get("Origin") is not None
            or self.headers.get("Host") != f"127.0.0.1:{self.server.server_port}"
            or self.headers.get_content_type() != "application/json"
            or not hmac.compare_digest(self.headers.get("Authorization", "").encode(), self.server.auth)
        ):
            return self.send_error(403)
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 1024:
                raise ValueError()
            q = json.loads(self.rfile.read(length), object_pairs_hook=_unique)
            data = json.dumps(self.server.adapter.request(q), separators=(",", ":")).encode()
        except (ValueError, RecursionError):
            return self.send_error(400)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def serve(adapter, port, key):
    if not re.fullmatch("[0-9a-f]{64}", key):
        raise ValueError("set ULEMI_DESKBOT_KEY to 32 random bytes as lowercase hex")
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
    server.adapter, server.auth = adapter, ("Bearer " + key).encode()
    return server


def console(adapter, stop):
    for line in sys.stdin:
        cmd = line.strip()
        if cmd == "quit":
            stop.set()
            return
        with adapter.lock:
            if cmd == "code" and not adapter.pairing()[0]:
                adapter.discovering = not adapter.body.simulated
                adapter.issue()
            elif cmd == "disconnect" and adapter.pairing()[0]:
                adapter._revoke()
            elif adapter.body.simulated:
                b = adapter.body
                if cmd in {"online", "offline"}:
                    b.online = cmd == "online"
                elif cmd == "reboot":
                    b.reboot()
                elif cmd in {"start", "pause", "resume", "cancel"} and b.online:
                    b.command(cmd, b.read(), "", 25)
                elif cmd == "finish":
                    b.until = b.clock()
                else:
                    continue
                adapter.snapshot = None
                print("Virtual body ·", cmd, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--simulate", action="store_true")
    mode.add_argument("--port", help="explicit USB port, for example COM4")
    p.add_argument("--firmware", help="ELF SHA-256 of the approved build")
    p.add_argument(
        "--db", type=pathlib.Path, required=True, help="adapter SQLite file outside your source tree"
    )
    p.add_argument("--town", type=int, help="optional local Huishui port")
    p.add_argument(
        "--ulemi", type=pathlib.Path, help="also run a dedicated workspace using this Ulemii executable"
    )
    p.add_argument("--host", default="127.0.0.1", type=private_host, help="workspace IPv4 on private Wi-Fi")
    p.add_argument("--web-port", default=19620, type=int)
    p.add_argument(
        "--trace", type=pathlib.Path, help="new JSONL file with action, state and elapsed time only"
    )
    a = p.parse_args()
    if a.host != "127.0.0.1" and not a.ulemi:
        p.error("--host applies to --ulemi only")
    if not 1 <= a.web_port <= 65535:
        p.error("--web-port must be between 1 and 65535")
    if not a.simulate and not a.firmware:
        p.error("provide --firmware for real USB")
    if a.simulate and a.town:
        p.error("only a real body can share completions with a town")
    town = None
    if a.town:
        from town import Town

        town = Town(a.town, os.environ["ULEMI_TOWN_KEY"])
    body = VirtualBody() if a.simulate else SerialBody(a.port, a.firmware)
    trace = Timeline(a.trace, body.simulated) if a.trace else None
    adapter = Adapter(
        body, a.db, announce=lambda code: print("Pairing code:", code, flush=True), town=town, trace=trace
    )
    key = secrets.token_hex(32) if a.ulemi else os.environ.get("ULEMI_DESKBOT_KEY", "")
    port = 0 if a.ulemi else int(os.getenv("ULEMI_DESKBOT_PORT", "19621"))
    stop = threading.Event()
    with serve(adapter, port, key) as server, workspace(a, server, key) as child:
        print(
            "SIMULATION · start, pause, resume, cancel, finish, offline, online, reboot"
            if a.simulate
            else "DeskBot USB · waiting for the selected body",
            flush=True,
        )
        print("Local controls: code, disconnect, quit", flush=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        threading.Thread(target=console, args=(adapter, stop), daemon=True).start()
        try:
            while not stop.is_set():
                if child is not None and child.poll() is not None:
                    raise SystemExit("Ulemii exited. Check its workspace and port.")
                adapter.poll()
                stop.wait(0.33)
        except KeyboardInterrupt:
            pass
        finally:
            server.shutdown()
            with adapter.lock:
                adapter.body.release()
                adapter.db.close()
                if trace:
                    trace.close()


if __name__ == "__main__":
    main()
