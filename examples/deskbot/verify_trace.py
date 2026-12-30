"""Check the first cross-device handoff without printing any raw records."""

import argparse
import json
from pathlib import Path

from body import _unique


def verify(path, source):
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
            except (ValueError, TypeError, RecursionError):
                raise ValueError(f"Wrong source or unexpected value on line {i}") from None
            events.append(row)

    def find(label, start=0, **fields):
        for index in range(start, len(events)):
            if all(events[index].get(k) == v for k, v in fields.items()):
                return index
        raise ValueError(f"Missing step: {label}")

    paired = find("pair", action="pair", result="paired", state="connected")
    first = find("start", paired + 1, action="start", result="applied", phase="running")
    number = events[first].get("round_index")
    if not number:
        raise ValueError("Missing round")
    cue = find("cue receipt", first, feedback="presented", phase="running", round_index=number)
    pause = find("pause readback", cue + 1, action="read", phase="paused", round_index=number)
    remaining = events[pause].get("remaining_ms")
    if not remaining or any(e["action"] == "pause" and e["result"] == "applied" for e in events[first:pause]):
        raise ValueError("Expected a pause originating outside the app")
    restored = find(
        "same paused value on reopen",
        pause + 1,
        action="open",
        phase="paused",
        remaining_ms=remaining,
        round_index=number,
    )
    revoke = find("disconnect", restored + 1, action="disconnect", result="disconnected")
    again = find("pair again", revoke + 1, action="pair", result="paired", state="connected")
    if events[again].get("round_index") != number or any(
        e["action"] == "start" and e["result"] == "applied" for e in events[first + 1 : again + 1]
    ):
        raise ValueError("The original round was replaced")
    return dict(source=source, round_index=number, paused_and_reopened_ms=remaining, starts_through_repair=1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--source", choices=["simulated", "usb"], required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.trace, args.source)))
    except ValueError as exc:
        parser.error(str(exc))
