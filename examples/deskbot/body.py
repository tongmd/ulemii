"""One timer, two transports. No raw serial log is retained or printed."""

import json
import re
import secrets
import time


class Unavailable(Exception):
    """No verified current device snapshot."""


class ReplyTimeout(Unavailable):
    """A complete frame was sent but no matching reply arrived."""


def _token():
    return secrets.token_hex(16)


class VirtualBody:
    """The same compare-and-set protocol, with deterministic time in tests."""

    simulated = True

    def __init__(self, clock=time.monotonic):
        self.clock = clock
        self.target = "simulation"
        self.online = True
        self.cues = 0
        self.reboot()

    def reboot(self):
        self.boot = _token()
        self.until = 0
        self.row = dict(
            phase="ready",
            round=0,
            revision=0,
            minutes=0,
            completed=0,
            remaining_ms=0,
            feedback="none",
            tag="",
        )

    def read(self):
        if not self.online:
            raise Unavailable()
        if self.row["phase"] == "running":
            self.row["remaining_ms"] = max(0, round((self.until - self.clock()) * 1000))
            if self.row["remaining_ms"] == 0:
                self.row.update(
                    phase="finished", completed=self.row["round"], revision=self.row["revision"] + 1
                )
        return dict(self.row, result="ok", boot=self.boot, target=self.target)

    def command(self, action, snapshot, tag, minutes):
        current = self.read()
        if any(current[k] != snapshot[k] for k in ("boot", "target", "revision", "round")):
            return dict(current, result="stale")
        phase = current["phase"]
        if action == "start" and phase in ("ready", "finished"):
            self.row.update(
                round=current["round"] + 1, minutes=minutes, phase="running", remaining_ms=minutes * 60000
            )
            self.until = self.clock() + minutes * 60
            if tag:
                self.cues += 1
        elif action == "pause" and phase == "running":
            self.row.update(phase="paused")
        elif action == "resume" and phase == "paused":
            self.row.update(phase="running")
            self.until = self.clock() + self.row["remaining_ms"] / 1000
        elif action == "cancel" and phase in ("running", "paused"):
            self.row.update(phase="ready", remaining_ms=0)
        else:
            return dict(current, result="stale")
        self.row.update(
            revision=current["revision"] + (2 if action == "start" else 1),
            tag=tag,
            feedback="presented" if action == "start" and tag else "none",
        )
        return dict(self.read(), result="applied")

    def release(self):
        pass


def _unique(pairs):
    result = dict(pairs)
    if len(pairs) != len(result):
        raise ValueError("duplicate key")
    return result


def validate_snapshot(row):
    for key in ("round", "revision", "minutes", "remaining_ms", "completed"):
        if type(row.get(key)) is not int or not 0 <= row[key] <= 0xFFFFFFFF:
            raise ValueError("bad counter")
    if (
        row.get("phase") not in ("ready", "running", "paused", "finished")
        or row.get("result") not in ("applied", "ok", "busy", "stale", "active")
        or row.get("feedback") not in ("none", "pending", "presented", "skipped")
        or not isinstance(row.get("tag"), str)
        or not re.fullmatch(r"(?:[0-9a-f]{16})?", row["tag"])
        or row["minutes"] > 60
        or row["remaining_ms"] > row["minutes"] * 60000
        or row["completed"] > row["round"]
        or (row["phase"] in ("running", "paused")) != (row["remaining_ms"] > 0)
    ):
        raise ValueError("invalid snapshot")


class SerialBody:
    """DeskBot-Hardware Studio USB. Only a named board and a pinned ELF."""

    simulated = False
    accept_target = None
    problem = None

    def __init__(self, port, firmware):
        import serial

        if not re.fullmatch("[0-9a-f]{64}", firmware):
            raise ValueError("expected a full ELF SHA-256")
        self.port, self.firmware = port, firmware
        self.serial = serial.Serial(port=None, baudrate=115200, timeout=0.055, write_timeout=0.35)
        self.serial.port = port
        self.serial.dtr = self.serial.rts = False
        self.target = self.boot = self.session = None
        self.next_send = self.last_hello = 0
        self.partial = b""

    def release(self):
        # Revoke on the device too. If the cable has already been pulled the
        # lease expires locally on the board and a fresh open supersedes it.
        try:
            if self.session and self.serial.is_open:
                self._exchange("close")
        except (OSError, ValueError, Unavailable):
            pass
        finally:
            self.close()

    def close(self):
        try:
            self.serial.close()
        except OSError:
            pass
        self.session = self.boot = self.target = None
        self.partial = b""

    def _receive(self):
        line = self.partial + self.serial.read_until(b"\n", size=4096)
        self.partial = b""
        if len(line) > 4096:
            return None
        if not line.endswith(b"\n"):
            self.partial = line
            return None
        line = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", line).strip()
        if b"{" not in line:
            return None
        try:
            row = json.loads(line[line.index(b"{") :], object_pairs_hook=_unique)
        except (ValueError, RecursionError):
            return None
        if isinstance(row, dict) and row.get("schema") == "deskbot.device_link/v1":
            hw, fw = row.get("hardware"), row.get("firmware")
            if (
                not isinstance(hw, dict)
                or not isinstance(fw, dict)
                or row.get("message_type") != "hello"
                or row.get("transport") != "usb_console"
                or hw.get("chip") != "esp32s3"
                or hw.get("board") != "esp_vocat"
                or hw.get("flash_bytes") != 32 << 20
                or hw.get("psram_bytes") != 16 << 20
                or not re.fullmatch("device-[0-9a-f]{32}", str(row.get("device_id")))
                or not re.fullmatch("boot-[0-9a-f]{32}", str(row.get("boot_id")))
            ):
                self.problem = "different_device"
                self.close()
                raise Unavailable()
            if self.accept_target and not self.accept_target(row["device_id"]):
                self.problem = "different_device"
                self.close()
                raise Unavailable()
            if fw.get("app_elf_sha256") != self.firmware:
                self.problem = "wrong_firmware"
                self.close()
                raise Unavailable()
            self.problem = None
            if self.boot and (self.boot != row["boot_id"] or self.target != row["device_id"]):
                self.close()
                raise Unavailable()
            self.target, self.boot, self.last_hello = row["device_id"], row["boot_id"], time.monotonic()
            return None
        return row if isinstance(row, dict) else None

    def _exchange(self, operation):
        wait = self.next_send - time.monotonic()
        if wait > 0:
            time.sleep(wait)
        rid = "op-" + _token()
        frame = dict(
            schema="deskbot.studio_session/v1",
            request_id=rid,
            operation=operation,
            target_id=self.target,
            boot_id=self.boot,
            client_nonce=self.nonce,
            session_id=self.session,
        )
        data = json.dumps(frame, separators=(",", ":")).encode("ascii") + b"\n"
        self.next_send = time.monotonic() + 0.28
        if self.serial.write(data) != len(data):
            raise Unavailable()
        deadline = time.monotonic() + 1.15
        while time.monotonic() < deadline:
            row = self._receive()
            if not row or row.get("request_id") != rid:
                continue
            if (
                row.get("target_id") != self.target
                or row.get("boot_id") != self.boot
                or type(row.get("sequence")) is not int
                or not self.sequence < row["sequence"] <= 0xFFFFFFFF
            ):
                raise Unavailable()
            self.sequence = row["sequence"]
            # The board limits replies at the time it consumes the frame.
            # A delayed read must not use up the quiet period for the next write.
            self.next_send = time.monotonic() + 0.28
            if operation == "close":
                if row.get("schema") != frame["schema"] or row.get("state") != "closed":
                    raise Unavailable()
                return
            if operation == "open":
                if (
                    row.get("schema") != frame["schema"]
                    or row.get("state") != "ready"
                    or row.get("message_type") != "session"
                    or row.get("lease_ms") != 30000
                    or not re.fullmatch(
                        "session-" + self.boot[5:] + "-[1-9][0-9]{0,9}", str(row.get("session_id"))
                    )
                ):
                    raise Unavailable()
                self.session = row["session_id"]
                return
            if row.get("session_id") != self.session or row.get("schema") != "ulemii.focus/v1":
                raise Unavailable()
            validate_snapshot(row)
            return dict(row, boot=self.boot, target=self.target)
        raise ReplyTimeout()

    def read(self):
        try:
            if not self.serial.is_open:
                self.serial.open()
            if not self.boot and not self.discover():
                raise Unavailable()
            if not self.session:
                self.nonce, self.sequence = "focus-" + _token(), 0
                self._exchange("open")
            row = self._exchange("focus.read")
            if time.monotonic() - self.last_hello > 24:
                raise Unavailable()
            return row
        except Unavailable:
            # If discovery is still listening, keep the port open for the
            # next beacon. A failure on a known link requires a new lease.
            if self.boot:
                self.close()
            raise
        except (OSError, ValueError) as exc:
            self.close()
            raise Unavailable() from exc

    def discover(self):
        # Passive discovery while the pairing code is outstanding. Do not
        # transmit any command until identity and user intent are both known.
        try:
            if not self.serial.is_open:
                self.serial.open()
            deadline = time.monotonic() + 0.11
            while time.monotonic() < deadline:
                self._receive()
                if self.boot and not self.serial.in_waiting:
                    break
            if self.boot and time.monotonic() - self.last_hello > 22:
                self.close()
            return bool(self.boot)
        except (OSError, ValueError, Unavailable):
            self.close()
            return False

    def command(self, action, snapshot, tag, minutes):
        if (
            not self.session
            or self.target != snapshot["target"]
            or self.boot != snapshot["boot"]
            or action not in ("start", "pause", "resume", "cancel")
            or not re.fullmatch("[a-f0-9]{16}", tag)
            or not 1 <= minutes <= 60
        ):
            raise Unavailable()
        op = f"focus.{action}:{snapshot['round']}:{snapshot['revision']}:{tag}"
        if action == "start":
            op += f":{minutes}"
        try:
            try:
                return self._exchange(op)
            except ReplyTimeout:
                # Stay on the original lease. A later tap or a changed boot
                # owns its result. Retry only the same compare-and-set once.
                current = self._exchange("focus.read")
                if current["result"] != "ok" or any(current[k] != snapshot[k] for k in ("target", "boot")):
                    raise Unavailable()
                if current["tag"] == tag and current["revision"] != snapshot["revision"]:
                    return dict(current, result="applied")
                if any(current[k] != snapshot[k] for k in ("round", "revision", "phase")):
                    return dict(current, result="stale")
                return self._exchange(op)
        except (OSError, ValueError, Unavailable) as exc:
            self.close()
            raise Unavailable() from exc
