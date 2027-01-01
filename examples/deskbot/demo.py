"""Launch the local Ulemii demo and record an optional, minimal action timeline."""

import contextlib
import ipaddress
import json
import os
import pathlib
import secrets
import subprocess
import time


def private_host(value):
    ip = ipaddress.IPv4Address(value)
    if not any(
        ip in ipaddress.ip_network(net)
        for net in ("127.0.0.1/32", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")
    ):
        raise ValueError("use loopback or the computer's private Wi-Fi IPv4 address")
    return str(ip)


@contextlib.contextmanager
def workspace(args, server, key):
    if args.ulemi is None:
        yield None
        return
    # The demo gets a dedicated database. Keep provider keys, guest settings
    # and the town service's private key out of the child environment.
    allowed = {
        "PATH",
        "HOME",
        "USERPROFILE",
        "SYSTEMROOT",
        "WINDIR",
        "APPDATA",
        "LOCALAPPDATA",
        "TMP",
        "TEMP",
        "TMPDIR",
        "LANG",
        "LC_ALL",
        "NODE_PATH",
    }
    env = {k: v for k, v in os.environ.items() if k.upper() in allowed}
    env.update(ULEMI_DESKBOT_KEY=key, ULEMI_DESKBOT_PORT=str(server.server_port))
    if args.host != "127.0.0.1":
        env["ULEMI_TOKEN"] = secrets.token_urlsafe(12)
    path = args.db.with_name(args.db.name + ".redb")
    with subprocess.Popen(
        [
            str(args.ulemi.resolve(strict=True)),
            "serve",
            "--host",
            args.host,
            "--port",
            str(args.web_port),
            "--db",
            str(path),
        ],
        env=env,
    ) as child:
        try:
            print(f"Open Ulemii · http://{args.host}:{args.web_port}/", flush=True)
            if "ULEMI_TOKEN" in env:
                print("Private Wi-Fi only · user ulemii · password", env["ULEMI_TOKEN"], flush=True)
            yield child
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()


class Timeline:
    """Allowlisted fields only. No free text, identities, wall time or auth data."""

    def __init__(self, path: pathlib.Path, simulated, clock=time.monotonic):
        self.stream = path.open("x", encoding="utf-8")
        self.clock = clock
        self.start = self.clock()
        self.simulated = simulated
        self.previous = None
        self.round_token = None
        self.round_number = 0

    def record(self, action, view, started, round_token=None):
        # Label each newly observed round in order. Keep the input digest
        # in memory only, so two traces cannot be linked by a device ID.
        if round_token and round_token != self.round_token:
            self.round_token = round_token
            self.round_number += 1
        state = (view["state"], view.get("phase"), view.get("feedback"), self.round_number)
        if action == "read" and self.previous == state:
            return
        self.previous = state
        now = self.clock()
        event = dict(
            t_ms=round(1000 * (now - self.start)),
            elapsed_ms=round(1000 * (now - started)),
            source="simulated" if self.simulated else "usb",
            action=action,
            result=view["result"],
            state=state[0],
        )
        if round_token:
            event["round_index"] = self.round_number
        for field in ("phase", "minutes", "remaining_ms", "feedback"):
            if field in view:
                event[field] = view[field]
        self.stream.write(json.dumps(event, separators=(",", ":")) + "\n")
        self.stream.flush()

    def close(self):
        self.stream.close()
