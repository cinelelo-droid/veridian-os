#!/usr/bin/env python3
"""Select the verified ABI replay bound from the current GitHub event."""

import json
import os
import re
import subprocess
from pathlib import Path


REPLAY_BASE_ENV = "ABI_FREEZE_REPLAY_BASE"
SHA_RE = re.compile(r"^[0-9a-fA-F]{40}$")
ZERO_SHA = "0" * 40


def check_environment(event_name, payload, base_environment):
    """Build the guard environment without inventing a bound for new branches."""
    environment = dict(base_environment)
    environment.pop(REPLAY_BASE_ENV, None)

    if event_name == "pull_request":
        base = payload.get("pull_request", {}).get("base", {}).get("sha")
        if not isinstance(base, str) or not SHA_RE.fullmatch(base):
            raise ValueError("pull_request event is missing a valid base SHA")
    elif event_name == "push":
        base = payload.get("before")
        if not isinstance(base, str) or not SHA_RE.fullmatch(base):
            raise ValueError("push event is missing a valid before SHA")
        if base == ZERO_SHA:
            base = None
    else:
        raise ValueError(f"unsupported GitHub event: {event_name!r}")

    if base is not None:
        environment[REPLAY_BASE_ENV] = base
    return environment


def main():
    try:
        event_name = os.environ["GITHUB_EVENT_NAME"]
        event_path = Path(os.environ["GITHUB_EVENT_PATH"])
        payload = json.loads(event_path.read_text(encoding="utf-8"))
        environment = check_environment(event_name, payload, os.environ)
    except (KeyError, OSError, json.JSONDecodeError, ValueError) as exc:
        print(f"FAIL: cannot select ABI freeze replay base: {exc}")
        return 2

    if REPLAY_BASE_ENV in environment:
        print(f"ABI freeze replay base: {environment[REPLAY_BASE_ENV]}")
    else:
        print("ABI freeze replay base: guard auto-detection (new branch push)")

    guard = Path(__file__).with_name("check-abi-freeze.sh")
    return subprocess.call(["bash", str(guard)], env=environment)


if __name__ == "__main__":
    raise SystemExit(main())
