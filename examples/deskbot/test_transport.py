"""Optional conformance test against DeskBot-Hardware/tests/ulemii_transport.cc."""

import json
import os
import subprocess
import time
import unittest
from body import SerialBody, Unavailable
from bridge import Adapter
from test_bridge import cmd


class Pipe:
    in_waiting = 0

    def __init__(self, proc):
        self.proc, self.is_open = proc, True
        self.beacon = proc.stdout.readline()
        self.hello = True

    def open(self):
        # The real board repeats its identity. Reuse the C++ startup beacon
        # on reopening this pipe without restarting the underlying clock.
        self.is_open = self.hello = True

    def write(self, data):
        size = self.proc.stdin.write(data)
        self.proc.stdin.flush()
        return size

    def read_until(self, *args, **kwargs):
        if self.hello:
            self.hello = False
            return self.beacon
        line = self.proc.stdout.readline()
        if not line:
            raise OSError("test peer closed")
        return line

    def close(self):
        self.is_open = False


class DropStart(Pipe):
    """Drop one request or consume its reply before the adapter can see it."""

    def __init__(self, proc, direction):
        super().__init__(proc)
        self.direction = direction
        self.operators = []
        self.emitted = 0
        self.missing = False

    def write(self, data):
        self.missing = False
        op = json.loads(data)["operation"]
        self.operators.append(op)
        if op.startswith("focus.start:"):
            if self.direction == "outbound":
                self.direction = None
                self.missing = True
                return len(data)
            self.emitted += 1
            if self.direction == "reply":
                self.direction = None
                size = super().write(data)
                super().read_until()
                self.missing = True
                return size
        return super().write(data)

    def read_until(self, *args, **kwargs):
        if self.missing:
            time.sleep(0.055)
            return b""
        return super().read_until(*args, **kwargs)


@unittest.skipUnless(os.getenv("DESKBOT_TEST_PEER"), "requires optional C++ host fixture")
class Conformance(unittest.TestCase):
    def peer(self, drop=None):
        proc = subprocess.Popen(
            [os.environ["DESKBOT_TEST_PEER"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE
        )

        def close():
            proc.stdin.close()
            proc.wait(timeout=3)
            proc.stdout.close()

        self.addCleanup(close)
        dev = SerialBody.__new__(SerialBody)
        dev.serial = DropStart(proc, drop) if drop else Pipe(proc)
        dev.firmware = "a" * 64
        dev.target = dev.boot = dev.session = None
        dev.next_send = dev.last_hello = 0
        dev.partial = b""
        return dev

    def test_start_reconciles_both_wire_faults_with_one_native_round(self):
        for direction, attempts in (("outbound", 2), ("reply", 1)):
            with self.subTest(direction=direction):
                dev = self.peer(direction)
                adapter = Adapter(dev, ":memory:")
                self.addCleanup(adapter.db.close)
                first = adapter.request(cmd("pair", code=adapter.code))
                request = cmd("start", first, minutes=25)
                outcome = adapter.request(request)
                self.assertEqual((outcome["result"], outcome["feedback"]), ("applied", "presented"))
                self.assertEqual(adapter.request(request)["result"], "replayed")
                live = dev.read()
                self.assertEqual((live["round"], live["phase"]), (1, "running"))
                ops = dev.serial.operators
                writes = [op for op in ops if op.startswith("focus.start:")]
                self.assertEqual((len(writes), len(set(writes)), dev.serial.emitted), (attempts, 1, 1))
                self.assertEqual(ops[ops.index(writes[0]) + 1], "focus.read")
                dev.release()

    def test_adapter_reconnects_to_the_same_native_clock(self):
        dev = self.peer()
        adapter = Adapter(dev, ":memory:")
        self.addCleanup(adapter.db.close)
        send = adapter.request
        first = send(cmd("pair", code=adapter.code))
        lease = dev.session
        request = cmd("start", first, minutes=12)
        self.assertEqual(send(request)["feedback"], "presented")
        self.assertEqual(send(request)["result"], "replayed")
        dev.serial.write(b"tap\n")
        adapter.sample(fresh=True)
        paused = send(cmd())
        self.assertEqual(paused["phase"], "paused")
        self.assertTrue(0 < paused["remaining_ms"] < 720000)
        send(cmd("disconnect", paused))
        second = send(cmd("pair", code=adapter.code, op="again"))
        self.assertNotEqual(lease, dev.session)
        self.assertNotEqual(paused["binding"], second["binding"])
        self.assertEqual(paused["stamp"], second["stamp"])
        self.assertEqual(paused["remaining_ms"], second["remaining_ms"])
        self.assertEqual(send(cmd("resume", paused))["result"], "revoked")
        self.assertEqual(send(cmd("resume", second))["phase"], "running")
        dev.release()

    def test_release_stops_the_session(self):
        dev = self.peer()
        dev.read()
        before = dev.sequence
        dev.release()
        self.assertEqual(dev.sequence, before + 1)
        self.assertFalse(dev.serial.is_open)
        self.assertIsNone(dev.session)

    def test_roundtrip_and_expiry(self):
        dev = self.peer()
        first = dev.read()
        self.assertEqual(first["phase"], "ready")
        dev.serial.write(b"talk\n")
        self.assertEqual(dev.command("start", first, "0" * 16, 25)["result"], "busy")
        dev.serial.write(b"idle\n")
        running = dev.command("start", first, "1" * 16, 25)
        self.assertEqual(running["remaining_ms"], 1500000)
        self.assertEqual(running["feedback"], "presented")
        self.assertEqual(dev.command("start", first, "1" * 16, 25)["result"], "stale")
        dev.serial.write(b"tap\n")
        paused = dev.read()
        self.assertEqual(paused["phase"], "paused")
        self.assertEqual(dev.command("cancel", running, "2" * 16, 25)["result"], "stale")
        resumed = dev.command("resume", paused, "3" * 16, 25)
        self.assertEqual(resumed["remaining_ms"], paused["remaining_ms"])
        self.assertEqual(resumed["round"], running["round"])
        dev.serial.write(b"finish\n")
        done = dev.read()
        self.assertEqual(done["phase"], "finished")
        self.assertEqual(done["round"], done["completed"])
        dev.serial.write(b"expire\n")
        with self.assertRaises(Unavailable):
            dev.command("start", done, "4" * 16, 25)
        self.assertFalse(dev.serial.is_open)


if __name__ == "__main__":
    unittest.main()
