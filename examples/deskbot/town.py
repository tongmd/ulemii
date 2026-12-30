"""Optional Huishui link. Keep slow local storage outside the device loop."""

from collections import deque
import hashlib
import http.client
import json
import re
import threading


class Town:
    def __init__(self, port, key):
        if not 1 <= port <= 65535 or not re.fullmatch("[0-9a-f]{64}", key):
            raise ValueError("expected a loopback port and a separate 32-byte town key")
        self.port, self.key = port, key
        self.status = self.active = None
        self.pending = deque(maxlen=8)
        self.epoch = 0
        self.wake = threading.Event()
        self.lock = threading.Lock()
        self.connected = False
        threading.Thread(target=self._worker, daemon=True).start()

    def _call(self, event=None):
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=1)
        try:
            body = json.dumps(event) if event else None
            conn.request(
                "POST" if body else "GET",
                "/api/town/companion",
                body,
                {
                    "Authorization": "Bearer " + self.key,
                    "X-Tablemate": "1",
                    "Content-Type": "application/json",
                },
            )
            response = conn.getresponse()
            if response.status != 200:
                raise OSError("town unavailable")
            data = json.loads(response.read(4097))
            if not isinstance(data, dict):
                raise ValueError("invalid response")
            if event:
                return data.get("status") in ("recorded", "duplicate", "disabled")
            town = data.get("town")
            if isinstance(town, dict) and all(
                isinstance(town.get(k), str) for k in ("name", "place", "activity")
            ):
                return {k: town[k][:100] for k in ("name", "place", "activity")}
        finally:
            conn.close()

    def disconnect(self):
        with self.lock:
            self.epoch += 1
            self.connected = False
            self.active = self.status = None
            self.pending.clear()

    def observe(self, row):
        # Only a transition witnessed for this paired, opted-in individual can
        # create a note. An already-finished snapshot on pairing is history.
        with self.lock:
            if not self.connected:
                self.connected = True
                self.wake.set()
            if self.active:
                target, boot, number, minutes = self.active
                # A new round can start between two polls. The device retains
                # the number of the last natural completion across that edge.
                same = (target, boot) == (row["target"], row["boot"])
                if same and number == row["completed"]:
                    rid = hashlib.sha256(f"{target}/{boot}/{number}".encode()).hexdigest()
                    self.pending.append({"round": rid, "minutes": minutes})
                    self.wake.set()
                if not same or number != row["round"] or row["phase"] in ("ready", "finished"):
                    self.active = None
            if row["phase"] in ("running", "paused") and self.status:
                self.active = (row["target"], row["boot"], row["round"], row["minutes"])

    def _worker(self):
        while True:
            self.wake.wait(4)
            self.wake.clear()
            with self.lock:
                if not self.connected:
                    continue
                epoch = self.epoch
            try:
                town = self._call()
                with self.lock:
                    if self.epoch != epoch:
                        continue
                    self.status = town
                    if not town:
                        self.pending.clear()
                        self.active = None
                    event = self.pending[0] if self.pending else None
                if event and self._call(event):
                    with self.lock:
                        if self.epoch == epoch and self.pending and self.pending[0] == event:
                            self.pending.popleft()
            except (OSError, ValueError, http.client.HTTPException):
                with self.lock:
                    if self.epoch == epoch:
                        self.status = None
