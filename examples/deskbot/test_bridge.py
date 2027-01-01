import concurrent.futures
import http.client
import json
import pathlib
import tempfile
import threading
import unittest
from unittest.mock import Mock, patch

from body import ReplyTimeout, Unavailable, VirtualBody, SerialBody
from bridge import Adapter, serve, stamp

A, B = "a" * 64, "b" * 64


def cmd(action="read", view=None, *, owner=A, code="", op="once", minutes=25):
    return dict(
        owner=owner,
        action=action,
        minutes=minutes,
        code=code,
        binding=(view or {}).get("binding", ""),
        stamp="" if action == "disconnect" else (view or {}).get("stamp", ""),
        op_id="" if action == "read" else op,
    )


class DroppedReply(VirtualBody):
    drop = False

    def command(self, *args):
        changed = super().command(*args)
        if self.drop:
            self.drop = False
            raise Unavailable()
        return changed


class Product(unittest.TestCase):
    def setUp(self):
        self.t = 0.0
        self.body = DroppedReply(lambda: self.t)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = pathlib.Path(self.tmp.name) / "adapter.db"
        self.attach()

    def attach(self):
        self.adapter = Adapter(self.body, self.path, clock=lambda: self.t)
        self.addCleanup(self.adapter.db.close)
        self.call = self.adapter.request

    def pair(self, owner=A):
        view = self.call(cmd("pair", code=self.adapter.code, owner=owner))
        self.assertEqual(view["result"], "paired")
        return view

    def test_two_owners_race(self):
        code = self.adapter.code
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            replies = list(pool.map(self.call, [cmd("pair", code=code, owner=o) for o in [A, B]]))
        self.assertEqual(sorted(r["state"] for r in replies), ["connected", "occupied"])
        self.assertNotIn("binding", next(r for r in replies if r["state"] == "occupied"))

    def test_twelve_identical_writes_and_two_different_ones(self):
        view = self.pair()
        with concurrent.futures.ThreadPoolExecutor(max_workers=12) as pool:
            replies = list(pool.map(self.call, [cmd("start", view)] * 12))
            self.assertEqual([r["result"] for r in replies].count("applied"), 1)
            self.assertEqual([r["result"] for r in replies].count("replayed"), 11)
            self.assertEqual(self.body.cues, 1)
            view = replies[0]
            replies = list(pool.map(self.call, [cmd("pause", view, op="p"), cmd("cancel", view, op="c")]))
        self.assertEqual(sorted(r["result"] for r in replies), ["applied", "stale"])
        self.assertEqual(replies[0]["stamp"], replies[1]["stamp"])
        self.assertEqual(self.call(cmd("start", view))["result"], "conflict")

    def test_applied_then_lost_reply_after_restart(self):
        launch = cmd("start", self.pair())
        self.body.drop = True
        self.assertEqual(self.call(launch)["state"], "offline")
        self.t += 12.3
        self.adapter.db.close()
        self.attach()
        retry = self.call(launch)
        self.assertEqual(retry["result"], "replayed")
        self.assertEqual(retry["remaining_ms"], 25 * 60000 - 12300)
        self.assertEqual(self.body.cues, 1)
        self.assertEqual(self.call(cmd("pause", retry, op="p"))["state"], "connected")
        self.assertEqual(self.call(launch)["phase"], "paused")

    def test_device_first_natural_finish_only(self):
        self.body.command("start", self.body.read(), "", 2)
        first = self.pair()
        self.t += 35
        self.body.command("pause", self.body.read(), "", 2)
        self.t += 30
        paused = self.call(cmd())
        self.assertEqual(paused["remaining_ms"], 85000)
        self.assertEqual(self.call(cmd("cancel", first, op="old"))["result"], "stale")
        self.call(cmd("resume", paused))
        self.t += 85
        end = self.call(cmd())
        self.assertEqual(end["phase"], "finished")
        self.assertEqual(self.body.read()["completed"], 1)
        self.assertEqual(self.body.cues, 0)
        new = self.call(cmd("start", end, op="start2"))
        self.call(cmd("cancel", new, op="cancel2"))
        self.assertEqual(self.body.read()["completed"], 1)

    def test_revoked_client_and_second_application(self):
        a = self.call(cmd("start", self.pair()))
        self.assertEqual(self.call(cmd(owner=B))["state"], "occupied")
        self.assertEqual(self.call(cmd("pause", a, owner=B, op="steal"))["result"], "revoked")
        self.assertEqual(self.call(cmd("disconnect", a))["state"], "unpaired")
        self.assertEqual(self.call(cmd("pause", a, op="late"))["result"], "revoked")
        self.assertEqual(self.call(cmd("pair", owner=B, code=self.adapter.code))["result"], "finish_first")
        b = self.pair()
        self.assertNotEqual(a["binding"], b["binding"])
        self.assertEqual(self.call(cmd("disconnect", a))["result"], "revoked")
        self.assertEqual(self.body.cues, 1)
        self.call(cmd("cancel", b, op="end"))
        self.call(cmd("disconnect", b))
        self.assertEqual(self.pair(B)["phase"], "ready")
        self.assertNotIn("stamp", self.call(cmd()))

    def test_disconnect_while_unplugged(self):
        a = self.call(cmd("start", self.pair()))
        self.body.online = False
        self.t += 8
        self.assertEqual(self.call(cmd())["state"], "offline")
        self.assertEqual(self.call(cmd("disconnect", a))["state"], "unpaired")
        self.body.online = True
        self.assertEqual(self.call(cmd("pause", a, op="late"))["result"], "revoked")
        self.assertEqual(self.body.read()["phase"], "running")
        self.assertEqual(self.pair()["remaining_ms"], 25 * 60000 - 8000)

    def test_pair_retry_is_bound_to_its_original_claim(self):
        claim = cmd("pair", code=self.adapter.code)
        first = self.call(claim)
        self.assertEqual(self.call(claim)["result"], "replayed")
        wrong = str((int(claim["code"]) + 1) % 1000000).zfill(6)
        self.assertNotIn("binding", self.call(dict(claim, code=wrong)))
        self.call(cmd("disconnect", first))
        second = self.pair()
        late = self.call(cmd("start", first))
        self.assertEqual(late["result"], "revoked")
        self.assertNotIn("binding", late)
        self.assertNotIn("stamp", late)
        self.assertEqual(self.call(cmd())["binding"], second["binding"])
        self.assertEqual(self.body.cues, 0)

    def test_other_app_does_not_inherit_completion_or_duration(self):
        first = self.call(cmd("start", self.pair(), minutes=1))
        self.call(cmd("disconnect", first))
        self.t += 61
        app = self.pair(B)
        self.assertEqual(app["phase"], "ready")
        self.assertEqual(app["minutes"], 0)
        self.assertNotIn("round", app)
        self.assertNotIn("revision", app)
        self.assertNotIn("binding", self.call(cmd()))
        started = self.call(cmd("start", app, owner=B, minutes=12))
        self.assertEqual(started["minutes"], 12)
        self.assertEqual(started["result"], "applied")
        self.assertEqual(self.body.cues, 2)

    def test_repeated_repair_keeps_another_apps_finished_round_private(self):
        original = self.call(cmd("start", self.pair(), minutes=7))
        self.call(cmd("disconnect", original))
        self.t += 421
        self.adapter.poll()
        for _ in range(2):
            # Pairing without ever starting a new round must not transfer
            # ownership of the previous app's last completed duration.
            other = self.pair(B)
            self.assertEqual((other["phase"], other["minutes"]), ("ready", 0))
            self.call(cmd("disconnect", other, owner=B))
            self.adapter.db.close()
            self.attach()
        old = self.pair(A)
        self.assertEqual((old["phase"], old["minutes"]), ("finished", 7))

    def test_revoke_while_offline_then_change_owner(self):
        original = self.call(cmd("start", self.pair(), minutes=9))
        self.body.online = False
        self.t += 10
        self.assertEqual(self.call(cmd())["state"], "offline")
        self.call(cmd("disconnect", original))
        self.adapter.db.close()
        self.attach()
        self.body.online = True
        self.assertEqual(self.call(cmd("pair", code=self.adapter.code, owner=B))["result"], "finish_first")
        self.t += 540
        self.adapter.poll()
        other = self.pair(B)
        self.assertEqual((other["phase"], other["minutes"]), ("ready", 0))
        self.assertEqual(self.call(cmd("resume", original))["result"], "revoked")
        self.assertEqual(self.call(cmd("start", other, owner=B, minutes=6))["result"], "applied")
        self.adapter.db.close()
        self.attach()
        session = self.call(cmd(owner=B))
        self.assertEqual(session["binding"], other["binding"])
        self.assertEqual((session["phase"], session["minutes"]), ("running", 6))
        self.assertEqual(self.body.cues, 2)

    def test_ambiguous_start_cannot_move_to_a_different_owner(self):
        view = self.pair()
        self.body.drop = True
        self.assertEqual(self.call(cmd("start", view))["state"], "offline")
        self.call(cmd("disconnect", view))
        self.adapter.db.close()
        self.attach()
        self.assertEqual(self.call(cmd("pair", owner=B, code=self.adapter.code))["result"], "finish_first")
        self.assertEqual(self.pair()["phase"], "running")
        self.assertEqual(self.body.cues, 1)

    def test_reboot_or_swapped_body(self):
        view = self.pair()
        self.body.reboot()
        self.t += 0.5
        self.assertEqual(self.call(cmd("start", view))["result"], "stale")
        self.body.target = "other"
        self.t += 0.5
        self.assertEqual(self.call(cmd())["result"], "different_device")
        self.assertEqual(self.body.cues, 0)

    def test_codes_expire_and_rotate(self):
        original = self.adapter.code
        self.t += 301
        self.assertEqual(self.call(cmd("pair", code=original))["result"], "expired")
        self.adapter.poll()
        wrong = str((int(self.adapter.code) + 1) % 1000000).zfill(6)
        for _ in range(5):
            self.assertEqual(self.call(cmd("pair", code=wrong))["result"], "bad_code")
        self.assertEqual(self.call(cmd("pair", code=self.adapter.code))["result"], "expired")
        self.adapter.poll()
        self.pair()

    def test_private_loopback_scope_and_contract(self):
        key = "1" * 64
        httpd = serve(self.adapter, 0, key)
        self.addCleanup(httpd.server_close)
        self.addCleanup(httpd.shutdown)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()

        def post(body, **extra):
            conn = http.client.HTTPConnection("127.0.0.1", httpd.server_port, timeout=2)
            try:
                conn.request(
                    "POST",
                    "/v1/focus",
                    json.dumps(body),
                    {"Authorization": "Bearer " + key, "Content-Type": "application/json", **extra},
                )
                reply = conn.getresponse()
                data = reply.read()
                self.assertNotIn(self.adapter.code.encode(), data)
                self.assertNotIn(key.encode(), data)
                return reply.status
            finally:
                conn.close()

        self.assertEqual(post(cmd(), Authorization="Bearer wrong"), 403)
        self.assertEqual(post(cmd(), Origin="null"), 403)
        self.assertEqual(post(cmd(), Host="example.test"), 403)
        self.assertEqual(post(dict(cmd(), prompt="never forwarded")), 400)
        self.assertEqual(post(cmd("toggle", {})), 400)
        self.assertEqual(post(cmd(minutes=True)), 400)
        self.assertEqual(post(cmd()), 200)


class FakeSerial:
    in_waiting = 0

    def __init__(self):
        self.q, self.sent = [], []
        self.is_open = True
        self.hello()

    def hello(self, **values):
        data = dict(
            schema="deskbot.device_link/v1",
            message_type="hello",
            transport="usb_console",
            hardware=dict(chip="esp32s3", board="esp_vocat", flash_bytes=32 << 20, psram_bytes=16 << 20),
            firmware=dict(app_elf_sha256=A),
            device_id="device-" + "f" * 32,
            boot_id="boot-" + "b" * 32,
        )
        self.enqueue(dict(data, **values))

    def enqueue(self, row):
        self.q.append(b"\x1b[32mI (150) DeskBotSession: " + json.dumps(row).encode() + b"\x1b[0m\r\n")

    def close(self):
        self.is_open = False

    def read_until(self, *args, **kwargs):
        return self.q.pop(0)

    def write(self, wire):
        item = json.loads(wire)
        self.sent.append(item)
        common = {k: item[k] for k in ["target_id", "boot_id", "request_id"]}
        common.update(sequence=len(self.sent), session_id="session-" + "b" * 32 + "-1")
        if item["operation"] == "open":
            self.enqueue(
                dict(common, schema=item["schema"], state="ready", message_type="session", lease_ms=30000)
            )
        else:
            self.enqueue(
                dict(
                    common,
                    schema="ulemii.focus/v1",
                    round=1,
                    revision=2,
                    minutes=25,
                    remaining_ms=530,
                    result="ok",
                    phase="running",
                    tag="",
                    feedback="none",
                    completed=0,
                )
            )
        return len(wire)


class SerialTest(unittest.TestCase):
    def body(self):
        dev = SerialBody.__new__(SerialBody)
        dev.serial = FakeSerial()
        dev.firmware = A
        dev.partial = b""
        dev.target = dev.boot = dev.session = None
        dev.next_send = dev.last_hello = 0
        return dev

    def test_handshake_and_sequencing(self):
        dev = self.body()
        row = dev.read()
        self.assertEqual(row["remaining_ms"], 530)
        self.assertEqual(len(stamp(row)), 32)
        self.assertEqual([r["operation"] for r in dev.serial.sent], ["open", "focus.read"])
        self.assertEqual(dev.serial.sent[-1]["session_id"], dev.session)
        with self.assertRaises(Unavailable):
            dev.command("pause", dict(row, boot="old"), "0" * 16, 25)
        self.assertEqual(len(dev.serial.sent), 2)

    def test_do_not_write_to_unknown_build(self):
        dev = self.body()
        dev.firmware = B
        with self.assertRaises(Unavailable):
            dev.read()
        self.assertEqual(dev.problem, "wrong_firmware")
        self.assertFalse(dev.serial.sent)

    def test_delayed_reply_preserves_device_interval(self):
        dev = self.body()
        elapsed = [100.0]
        real_receive = dev._receive

        def receive():
            elapsed[0] += 0.18
            return real_receive()

        with (
            patch("body.time.monotonic", side_effect=lambda: elapsed[0]),
            patch("body.time.sleep", side_effect=lambda t: elapsed.__setitem__(0, elapsed[0] + t)) as sleep,
        ):
            dev._receive = receive
            dev.read()
            self.assertAlmostEqual(sleep.call_args.args[0], 0.28)
            self.assertAlmostEqual(dev.next_send - elapsed[0], 0.28)

    def test_write_timeout_reads_before_one_bounded_retry(self):
        dev = self.body()
        start = dev.read()
        tag = "c" * 16
        applied = dict(start, result="applied", phase="paused", revision=3, tag=tag)
        for observed, result, count in (
            (dict(applied, result="ok"), "applied", 2),
            (dict(start, revision=4), "stale", 2),
            (dict(start, round=2), "stale", 2),
            (start, "applied", 3),
        ):
            dev._exchange = Mock(side_effect=[ReplyTimeout(), observed, applied])
            self.assertEqual(dev.command("pause", start, tag, 25)["result"], result)
            calls = [c.args[0] for c in dev._exchange.call_args_list]
            self.assertEqual(len(calls), count)
            self.assertEqual(calls[1], "focus.read")
            if count == 3:
                self.assertEqual(calls[0], calls[2])

    def test_reconciliation_stops_at_changed_boot_or_uncertain_read(self):
        for case in ("reboot", "target", "busy", "no_reply", "bad_frame", "repeat_timeout"):
            dev = self.body()
            row = dev.read()
            probe = {
                "reboot": dict(row, boot="another"),
                "target": dict(row, target="another"),
                "busy": dict(row, result="busy"),
                "no_reply": ReplyTimeout(),
                "repeat_timeout": row,
                "bad_frame": row,
            }[case]
            first = Unavailable() if case == "bad_frame" else ReplyTimeout()
            dev._exchange = Mock(side_effect=[first, probe, ReplyTimeout()])
            with self.assertRaises(Unavailable):
                dev.command("pause", row, "c" * 16, 25)
            self.assertEqual(dev._exchange.call_count, {"bad_frame": 1, "repeat_timeout": 3}.get(case, 2))
            self.assertFalse(dev.serial.is_open)

    def test_do_not_open_a_swapped_device_even_with_the_same_firmware(self):
        dev = self.body()
        dev.accept_target = lambda target: False
        with self.assertRaises(Unavailable):
            dev.read()
        self.assertEqual(dev.problem, "different_device")
        self.assertFalse(dev.serial.sent)


if __name__ == "__main__":
    unittest.main()
