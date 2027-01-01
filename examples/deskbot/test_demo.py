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
            for mutation in (
                "extra",
                "wrong_round",
                "wrong_remaining",
                "from_app",
                "replayed_pause",
                "offline_pause",
                "wrong_duration",
                "revoked_open",
                "finished_at_rejoin",
                "session_switch",
                "missing_open",
                "wrong_elapsed",
                "mixed_progress",
                "changed_on_rejoin",
            ):
                rows = [json.loads(line) for line in path.read_text().splitlines()]
                paused = next(e for e in rows if e.get("phase") == "paused")
                opened = next(e for e in rows if e["action"] == "open" and e.get("phase") == "paused")
                rejoined = next(e for e in rows if e["action"] == "pair" and e.get("round_index"))
                if mutation == "extra":
                    rows[-1]["prompt"] = "private"
                if mutation == "wrong_round":
                    rejoined["round_index"] += 1
                if mutation == "wrong_remaining":
                    opened["remaining_ms"] += 1
                if mutation == "from_app":
                    paused.update(action="pause", result="applied")
                if mutation == "replayed_pause":
                    rows.insert(rows.index(paused), dict(paused, action="pause", result="replayed"))
                if mutation == "offline_pause":
                    paused.update(state="offline", result="offline")
                if mutation == "wrong_duration":
                    opened["minutes"] = 26
                if mutation == "revoked_open":
                    opened.update(result="revoked")
                if mutation == "finished_at_rejoin":
                    rejoined.update(phase="finished", remaining_ms=0)
                if mutation == "session_switch":
                    rows.insert(rows.index(paused), dict(paused, action="pair", result="paired"))
                if mutation == "missing_open":
                    rows.pop(0)
                if mutation == "wrong_elapsed":
                    rejoined["elapsed_ms"] = 10000000
                if mutation == "mixed_progress":
                    rows.insert(rows.index(opened), dict(opened, action="read", remaining_ms=2000))
                if mutation == "changed_on_rejoin":
                    rejoined.update(phase="paused")
                copy.write_text("".join(json.dumps(r) + "\n" for r in rows))
                with self.assertRaises(ValueError, msg=mutation):
                    verify(copy, "simulated")

    def test_usb_desktop_run_preserves_progress_and_distinguishes_pause_source(self):
        path = pathlib.Path(__file__).with_name("demo") / "usb" / "events.jsonl"
        check = verify(path, "usb", "app")
        self.assertEqual(check["pause_at"], "app")
        self.assertEqual(check["starts_through_repair"], 1)
        for source, side in (("usb", "body"), ("simulated", "app"), ("usb", "other")):
            with self.assertRaises(ValueError):
                verify(path, source, side)
        with self.assertRaises(ValueError):
            verify(path.parent.parent / "simulated.jsonl", "simulated", "app")
        for fault in ("", "outbound", "reply"):
            with self.subTest(fault=fault):
                self.check_usb_case(path.parent / fault / path.name, fault)

    def check_usb_case(self, path, fault):
        check = verify(path, "usb", "app")
        with self.assertRaises(ValueError):
            verify(path, "usb")
        rows = [json.loads(line) for line in path.read_text().splitlines()]
        report = json.loads(path.with_name("summary.json").read_text())
        result = json.loads(path.with_name("result.json").read_text())
        self.assertEqual((report["source"], report["pause"], result["mode"]), ("usb", "app", "app pause"))
        for key in ("board_match", "boot_and_round_match", "same_boot", "expected_firmware"):
            self.assertIs(report[key], True)
        self.assertEqual((report["starts"], report["replayed"], result["attempts"]), (1, 1, 2))
        self.assertEqual((result["cue"], report["cue_receipt"]), ("presented", "presented"))
        if fault:
            wire = report["fault"]
            self.assertEqual(wire["dropped"], fault)
            self.assertTrue(wire["matched"] and wire["consistent"] and wire["reads_after_start"])
            self.assertEqual((wire["attempted"], wire["emitted"]), (2 if fault == "outbound" else 1, 1))
        else:
            self.assertNotIn("fault", report)
        self.assertEqual(check["paused_and_reopened_ms"], report["paused_and_reopened_ms"])
        seconds = (check["paused_and_reopened_ms"] + 999) // 1000
        self.assertEqual(result["restored"], f"{seconds // 60:02d}:{seconds % 60:02d}")
        paired = [r for r in rows if r["result"] == "paired"]
        self.assertEqual(paired[-1]["remaining_ms"], check["paused_and_reopened_ms"])
        self.assertEqual(result["oldGrant"], "revoked")
        self.assertEqual(sum(r["action"] == "start" and r["result"] == "replayed" for r in rows), 1)
        self.assertTrue(any(r["action"] == "pause" and r["result"] == "revoked" for r in rows))
        self.assertTrue(any(r["state"] == "occupied" for r in rows))
        self.assertEqual(
            (rows[-1]["action"], rows[-1]["phase"], report["final"]), ("cancel", "ready", "ready")
        )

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
                                with http.open(
                                    f"http://127.0.0.1:{port}/api/apps", timeout=0.5
                                ) as response:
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
