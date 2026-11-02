#!/usr/bin/env python3
"""Verify a frozen cumulative solo handoff; never merge or run OS gates.

--record records current remote-tracking refs after an explicit fetch.
--archives additionally rechecks each delivery's retained evidence in one
temporary detached worktree and retains the verifier output. No Cargo/QEMU.
Default verification needs Git objects and recorded files, not remote access.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
BASE = "cb528d97a1648ce30521f2f763d418d82de4fc8b"
TIP = "daa0382653c7e6f6d7e7f49672dcd4049051232b"
CHAIN = [
    ("feat/base-01-verified-baseline", "6e4619a86df030f595506ae7a240e898e5806dd9", "base01"),
    ("fix/sec01-bootinfo-initialization", "21ea0e44b6306085831bc21d340013d0a05ef902", "sec01-bootinfo"),
    ("fix/boot02-bounded-file-loading", "99f2ad5e00619c54ecad93eb378043c809483c72", "boot02-files"),
    ("fix/sec01-kernel-memory-ownership", "a88f6200cb8706f51e341ceac18011fd5c1ce463", "sec01-kernel-memory"),
    ("fix/sec01-local-ioport-revocation", "9b796a25d43b0c065a85bf4a9817cf1dbc65ffe0", "sec01-local-ioport"),
    ("fix/val01-build-provenance", "3ef376e4e010969a73e076f1b4ed5325d80b204f", "val01-build-provenance"),
    ("test/sec01-ring3-ioport-revocation", "2a974c4c30c524f1dbc5ecf680e3e345892cf0ce", "sec01-ring3-ioport"),
    ("docs/sec01-irq11-applicability", TIP, None),
]
INTEGRATIONS = dict(solo=BASE, native_alpha="be9d07cb693ccc5a4baa11d00f6313b115d3d305",
    wave="c1c46da607a1bdfb5a3d015860be15412c201089")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def expected_refs():
    refs = {"solo-integration": BASE, "integration/native-alpha": INTEGRATIONS["native_alpha"],
        "wave1/integration": INTEGRATIONS["wave"], "wave1-integration": INTEGRATIONS["wave"]}
    refs.update({branch: commit for branch, commit, _ in CHAIN})
    return refs


def verifier(folder):
    if folder is None:
        return "docs/baselines/evidence/sec01-irq11/review.py"
    return "kernel/logs/solo-integration/" + folder + ("/evidence.py" if folder == "sec01-ring3-ioport" else "/verify.py")


def inventory():
    previous, stages = BASE, []
    for branch, commit, folder in CHAIN:
        subprocess.run(["git", "merge-base", "--is-ancestor", previous, commit], cwd=ROOT, check=True)
        assert not git("rev-list", "--merges", previous + ".." + commit)
        commits = git("rev-list", "--reverse", previous + ".." + commit).splitlines()
        stage = dict(branch=branch, commit=commit, previous=previous, commits=commits,
            files=git("diff", "--name-only", previous, commit).splitlines(), verifier=verifier(folder))
        if folder:
            directory = ROOT / "kernel/logs/solo-integration" / folder
            receipt_path = directory / ("normal/receipt.json" if folder == "sec01-ring3-ioport" else "receipt.json")
            receipt = json.loads(receipt_path.read_text())
            manifest_path = directory / "manifest.json"
            manifest = json.loads(manifest_path.read_text())
            assert receipt["verdict"] == manifest["verdict"] == "PASS"
            assert manifest["starting_base"] == previous
            subprocess.run(["git", "merge-base", "--is-ancestor", receipt["head"], commit], cwd=ROOT, check=True)
            stage.update(receipt=str(receipt_path.relative_to(ROOT)), receipt_sha256=sha(receipt_path.read_bytes()),
                manifest=str(manifest_path.relative_to(ROOT)), manifest_sha256=sha(manifest_path.read_bytes()),
                tested_head=receipt["head"], source_pins=len(receipt["source_sha256"]))
        stages.append(stage)
        previous = commit
    commits = git("rev-list", "--reverse", BASE + ".." + TIP).splitlines()
    assert commits == [commit for stage in stages for commit in stage["commits"]] and len(commits) == 29
    assert git("rev-list", "--left-right", "--count", BASE + "..." + TIP).split() == ["0", "29"]
    return dict(base=BASE, tip=TIP, integration_shas=INTEGRATIONS, stages=stages,
        total_commits=len(commits), merges_in_range=0,
        scope="Cumulative solo topic chain and archived-evidence rechecks. No integration, build, native boot, CI or global-backlog acceptance.")


def record(archives):
    data = inventory()
    data["observed_at"] = datetime.now(timezone.utc).isoformat()
    data["remote_tracking_refs"] = {name: git("rev-parse", "refs/remotes/origin/" + name) for name in expected_refs()}
    assert data["remote_tracking_refs"] == expected_refs(), "a selected ref moved; reassess instead of relabeling this snapshot"
    data["archives"] = []
    if archives:
        parent = Path(tempfile.mkdtemp(prefix="solo-handoff-", dir="/workspace/scratch"))
        tree = parent / "checkout"
        added = False
        try:
            subprocess.run(["git", "worktree", "add", "--detach", str(tree), CHAIN[0][1]], cwd=ROOT,
                check=True, capture_output=True)
            added = True
            for stage in data["stages"]:
                subprocess.run(["git", "checkout", "--detach", stage["commit"]], cwd=tree, check=True, capture_output=True)
                assert not subprocess.check_output(["git", "status", "--porcelain"], cwd=tree)
                argv = [sys.executable, "-B", str(tree / stage["verifier"])]
                try:
                    ran = subprocess.run(argv, cwd=tree, capture_output=True, timeout=60)
                    raw, rc, timed_out = ran.stdout + ran.stderr, ran.returncode, False
                except subprocess.TimeoutExpired as error:
                    raw = (error.stdout or b"") + (error.stderr or b"") + b"\nArchive verifier exceeded 60s\n"
                    rc, timed_out = -1, True
                log = str(len(data["archives"]) + 1) + ".log"
                (OUT / log).write_bytes(raw)
                data["archives"].append(dict(commit=stage["commit"], argv=argv, cwd=str(tree),
                    exit=rc, timed_out=timed_out, log=log, sha256=sha(raw), kind="archive verification, no new OS execution"))
                print(stage["branch"], "archive exit", rc, flush=True)
        finally:
            if added:
                subprocess.run(["git", "worktree", "remove", str(tree)], cwd=ROOT, check=True, capture_output=True)
            shutil.rmtree(parent)
    (OUT / "handoff.json").write_text(json.dumps(data, indent=2) + "\n")
    verify()


def verify():
    data = json.loads((OUT / "handoff.json").read_text())
    assert all(data[key] == value for key, value in inventory().items())
    assert data["remote_tracking_refs"] == expected_refs()
    assert len(data["archives"]) == 8, "the handoff requires all eight archived verifiers to be recorded"
    for stage, run in zip(data["stages"], data["archives"]):
        assert run["commit"] == stage["commit"]
        assert sha((OUT / run["log"]).read_bytes()) == run["sha256"]
        assert run["exit"] == 0 and not run["timed_out"], "retained archive verifier failed: " + stage["branch"]
    print("Solo handoff verified: eight cumulative stages, 29 commits, eight archive rechecks; integration pending")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", action="store_true")
    parser.add_argument("--archives", action="store_true")
    args = parser.parse_args()
    if args.archives != args.record:
        parser.error("recording requires --record --archives; use no flags to verify the snapshot")
    record(args.archives) if args.record else verify()
