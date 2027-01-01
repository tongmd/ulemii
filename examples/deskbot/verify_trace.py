"""Check the first cross-device handoff without printing any raw records."""

import argparse
import json
from pathlib import Path

from body import _unique


def verify(path, source, pause_at="body"):
    if pause_at not in ("body", "app") or source not in ("simulated", "usb"):
        raise ValueError("Select a supported recording and pause origin")
    allowed = {
        "source": {source},
        "action": set("open read pair disconnect retire start pause resume cancel".split()),
        "state": set("unpaired occupied discovering connected offline".split()),
        "result": set(
            "ok offline paired replayed expired bad_code occupied finish_first different_device "
            "revoked disconnected conflict applied stale busy active".split()
        ),
        "phase": {"ready", "running", "paused", "finished"},
        "feedback": {"none", "pending", "skipped", "presented"},
    }
    limits = dict(t_ms=2**53, elapsed_ms=2**32, remaining_ms=3600000, minutes=60, round_index=2**32)
    required = {"source", "action", "result", "state", "t_ms", "elapsed_ms"}
    timer = {"phase", "minutes", "remaining_ms", "feedback"}
    events = []
    with path.open(encoding="utf-8") as stream:
        for i, line in enumerate(stream, 1):
            try:
                row = json.loads(line, object_pairs_hook=_unique)
                if not isinstance(row, dict) or not required.issubset(row):
                    raise ValueError()
                for key, value in row.items():
                    if key in allowed:
                        if value not in allowed[key]:
                            raise ValueError()
                    elif key not in limits or type(value) is not int or not 0 <= value <= limits[key]:
                        raise ValueError()
                if events and row["t_ms"] < events[-1]["t_ms"]:
                    raise ValueError()
                if row["elapsed_ms"] > row["t_ms"] + 1:
                    raise ValueError()
                if row["state"] == "connected":
                    # A second open (such as returning from the gallery) must
                    # not hide an inconsistent first read in the same recording.
                    if row["action"] in {"open", "read"} and row["result"] != "ok":
                        raise ValueError()
                    if not timer.issubset(row) or row["remaining_ms"] > row["minutes"] * 60000:
                        raise ValueError()
                    if row["phase"] != "ready" and (not row.get("round_index") or not row["minutes"]):
                        raise ValueError()
                    if row["phase"] in ("ready", "finished") and row["remaining_ms"]:
                        raise ValueError()
                    if row["phase"] == "paused" and not row["remaining_ms"]:
                        raise ValueError()
                elif (timer | {"round_index"}).intersection(row):
                    raise ValueError()
            except (ValueError, TypeError, RecursionError):
                raise ValueError(f"Wrong source or unexpected value on line {i}") from None
            events.append(row)

    def find(label, start=0, **fields):
        for index in range(start, len(events)):
            if all(events[index].get(k) == v for k, v in fields.items()):
                return index
        raise ValueError(f"Missing step: {label}")

    opened = find("open the new app", action="open", result="ok")
    paired = find("pair", opened + 1, action="pair", result="paired", state="connected")
    first = find("start", paired + 1, action="start", result="applied", state="connected", phase="running")
    number = events[first]["round_index"]
    live = dict(state="connected", round_index=number, minutes=events[first]["minutes"])
    cue = find("cue receipt", first, feedback="presented", phase="running", **live)
    origin = (
        {"action": "read", "result": "ok"} if pause_at == "body" else {"action": "pause", "result": "applied"}
    )
    pause = find("pause", cue + 1, phase="paused", **origin, **live)
    remaining = events[pause]["remaining_ms"]
    # A replay can also acknowledge an app pause that lost its original
    # response. Treat that case as ambiguous, not as a physical handoff.
    if any(
        e.get("phase") == "paused"
        or (e["action"] == "pause" and e["result"] in {"applied", "replayed", "offline"})
        for e in events[first:pause]
    ):
        raise ValueError("The pause origin is ambiguous")
    restored = find(
        "same paused value on reopen",
        pause + 1,
        action="open",
        result="ok",
        phase="paused",
        remaining_ms=remaining,
        **live,
    )
    revoke = find("disconnect", restored + 1, action="disconnect", result="disconnected", state="unpaired")
    again = find("pair again", revoke + 1, action="pair", result="paired", **live)
    links = [e["result"] for e in events[paired : again + 1] if e["result"] in ("paired", "disconnected")]
    starts = [e for e in events[paired:again] if e["action"] == "start" and e["result"] == "applied"]
    if links != ["paired", "disconnected", "paired"] or len(starts) != 1:
        raise ValueError("The original grant or round was replaced")
    before = next(e for e in reversed(events[restored:revoke]) if e["state"] == "connected")
    after = events[again]
    if (
        after["phase"] != before["phase"]
        or after["phase"] not in ("running", "paused")
        or after["remaining_ms"] > remaining
        or (before["phase"] == "paused" and before["remaining_ms"] != after["remaining_ms"])
    ):
        raise ValueError("The round did not resume from its original progress")
    for e in events[first : again + 1]:
        if e["state"] == "connected" and not all(e.get(k) == v for k, v in live.items()):
            raise ValueError("The original round was replaced")
    if any(
        e["state"] == "connected" and (e["phase"] != "paused" or e["remaining_ms"] != remaining)
        for e in events[pause:restored]
    ):
        raise ValueError("The paused progress changed before reopening")
    return dict(
        source=source,
        pause_at=pause_at,
        round_index=number,
        paused_and_reopened_ms=remaining,
        starts_through_repair=1,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--source", choices=["simulated", "usb"], required=True)
    parser.add_argument("--pause-at", choices=["body", "app"], default="body")
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.trace, args.source, args.pause_at)))
    except ValueError as exc:
        parser.error(str(exc))
