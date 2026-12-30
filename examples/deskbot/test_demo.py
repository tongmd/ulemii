import json
import os
import pathlib
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.request

from demo import Timeline, private_host
from verify_trace import verify


class Demo(unittest.TestCase):
    def test_recorded_handoff_and_redaction(self):
        path = pathlib.Path(__file__).with_name("demo") / "simulated.jsonl"
        self.assertEqual(verify(path, "simulated")["round_index"], 1)
        with self.assertRaises(ValueError):
            verify(path, "usb")
        with tempfile.TemporaryDirectory() as root:
            copy = pathlib.Path(root) / "trial.jsonl"
            for mutation in ("extra", "wrong_round", "wrong_remaining", "from_app"):
                rows = [json.loads(line) for line in path.read_text().splitlines()]
                paused = next(e for e in rows if e.get("phase") == "paused")
                if mutation == "extra":
                    rows[-1]["prompt"] = "private"
                if mutation == "wrong_round":
                    next(e for e in rows if e["action"] == "pair" and e.get("round_index"))[
                        "round_index"
                    ] += 1
                if mutation == "wrong_remaining":
                    next(e for e in rows if e["action"] == "open" and e.get("phase") == "paused")[
                        "remaining_ms"
                    ] += 1
                if mutation == "from_app":
                    paused.update(action="pause", result="applied")
                copy.write_text("".join(json.dumps(r) + "\n" for r in rows))
                with self.assertRaises(ValueError, msg=mutation):
                    verify(copy, "simulated")

    def test_only_private_addresses(self):
        for ip in ("127.0.0.1", "10.9.0.4", "172.20.10.7", "192.168.1.20"):
            self.assertEqual(private_host(ip), ip)
        for ip in ("0.0.0.0", "8.8.8.8", "localhost", "169.254.1.1"):
            with self.assertRaises(ValueError):
                private_host(ip)

    def test_timeline_allowlist(self):
        with tempfile.TemporaryDirectory() as base:
            path = pathlib.Path(base) / "events.jsonl"
            trace = Timeline(path, True, clock=lambda: 5)
            row = dict(
                feedback="presented",
                phase="running",
                minutes=5,
                remaining_ms=299000,
                result="ok",
                state="connected",
                stamp="secret",
                binding="secret",
                town={"name": "secret"},
            )
            for _ in range(12):
                trace.record("read", row, 4.81)
            trace.record("read", dict(row, phase="paused"), 4.91)
            trace.close()
            text = path.read_text(encoding="utf-8")
            self.assertNotIn("secret", text)
            self.assertEqual(len(text.splitlines()), 2)
            self.assertEqual(json.loads(text.splitlines()[0])["elapsed_ms"], 190)
            with self.assertRaises(FileExistsError):
                Timeline(path, True)

    @unittest.skipUnless(os.environ.get("ULEMI_BIN"), "set ULEMI_BIN for the combined launcher")
    def test_private_workspace_reopens_and_stops(self):
        http = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        exe = pathlib.Path(os.environ["ULEMI_BIN"]).resolve(strict=True)
        with tempfile.TemporaryDirectory() as root:
            for i in range(2):
                with socket.socket() as sock:
                    sock.bind(("127.0.0.1", 0))
                    port = sock.getsockname()[1]
                with subprocess.Popen(
                    [
                        sys.executable,
                        "-B",
                        str(pathlib.Path(__file__).with_name("bridge.py")),
                        "--simulate",
                        "--db",
                        str(pathlib.Path(root) / "demo.sqlite"),
                        "--ulemi",
                        str(exe),
                        "--web-port",
                        str(port),
                    ],
                    stdin=subprocess.PIPE,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                ) as child:
                    try:
                        for _ in range(100):
                            self.assertIsNone(child.poll())
                            try:
                                with http.open(f"http://127.0.0.1:{port}/api/apps", timeout=0.5) as response:
                                    self.assertEqual(response.status, 200)
                                    break
                            except OSError:
                                time.sleep(0.05)
                        else:
                            self.fail("timed out waiting for local workspace")
                    finally:
                        if child.poll() is None:
                            child.communicate(b"quit\n", timeout=8)
                    self.assertEqual(child.returncode, 0)
