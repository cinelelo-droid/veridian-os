#!/usr/bin/env python3
"""Host contract tests for the serial readback predicate."""

import importlib.util
import unittest
from pathlib import Path


spec = importlib.util.spec_from_file_location(
    "echo_readback", Path(__file__).with_name("verify-echo-readback.py")
)
verifier = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verifier)

GOOD = (
    b"[uart] claimed by 17\r\nveridian> export ECHO_V=lit\r\n"
    b"veridian> run echo a b\r\nspawned echo pid=8 state=live\r\n"
    b"wait pid=8 exited code=3\r\nveridian> run echo\r\n"
    b"spawned echo pid=9 state=live\r\nwait pid=9 exited code=1\r\n"
)


class EchoReadbackTest(unittest.TestCase):
    def test_complete_session(self):
        for stage in ("export", "args", "bare"):
            self.assertTrue(verifier.verify(GOOD, stage, 0)[0], stage)

    def test_refuses_absent_or_mismatched_markers(self):
        for bad in (
            GOOD.replace(b"[uart] claimed by 17\r\n", b""),
            GOOD.replace(b"[uart] claimed by 17\r\n", b"") + b"[uart] claimed by 17\r\n",
            GOOD.replace(b"export ECHO_V=lit", b"export ECHO_V=no"),
            GOOD.replace(b"veridian> run echo a b", b"veridian> run echo a"),
            GOOD.replace(b"spawned echo pid=8 state=live\r\n", b""),
            GOOD.replace(b"pid=8 exited code=3", b"pid=80 exited code=3"),
            GOOD.replace(b"pid=8 exited code=3", b"pid=8 running code=3"),
            GOOD.replace(b"pid=8 exited code=3", b"pid=8 exited code=1"),
            GOOD.replace(b"spawned echo pid=9 state=live", b"spawned echo pid=8 state=live"),
            GOOD.replace(b"pid=9 exited code=1", b"pid=19 exited code=1"),
            GOOD.replace(b"pid=9 exited code=1", b"pid=9 exited code=3"),
            GOOD.replace(b"spawned echo pid=9 state=live\r\n", b""),
            GOOD.replace(b"wait pid=9 exited code=1\r\n", b""),
        ):
            self.assertFalse(verifier.verify(bad, "bare", 0)[0], bad)

    def test_refuses_stale_or_out_of_order_answers(self):
        self.assertFalse(verifier.verify(GOOD.replace(b"veridian> run echo a b\r\n", b""), "args", 0)[0])
        self.assertFalse(verifier.verify(GOOD.replace(b"wait pid=8 exited code=3\r\n", b"") + b"wait pid=8 exited code=3\r\n", "bare", 0)[0])
        self.assertFalse(verifier.verify(GOOD.replace(b"spawned echo pid=8 state=live\r\n", b"veridian> \r\nspawned echo pid=8 state=live\r\n"), "args", 0)[0])

    def test_refused_export_and_latest_injection(self):
        refused = GOOD.replace(
            b"veridian> run echo a b",
            b"export: variable table full (16 vars)\r\nveridian> run echo a b",
        )
        for stage in ("export", "args", "bare"):
            self.assertFalse(verifier.verify(refused, stage, 0)[0], stage)
        self.assertFalse(verifier.verify(GOOD + b"veridian> export ECHO_V=lit\r\n", "bare", 0)[0])

    def test_refused_export_cannot_pass_on_stale_re_echo(self):
        stale = GOOD.replace(
            b"veridian> run echo a b",
            b"export: variable table full (16 vars)\r\n"
            b"veridian> export ECHO_V=lit\r\nveridian> run echo a b",
        )
        for stage in ("export", "args", "bare"):
            self.assertFalse(verifier.verify(stale, stage, 0)[0], stage)
        clean_recall = GOOD.replace(
            b"veridian> run echo a b",
            b"veridian> export ECHO_V=lit\r\nveridian> run echo a b",
        )
        for stage in ("export", "args", "bare"):
            self.assertFalse(verifier.verify(clean_recall, stage, 0)[0], stage)

    def test_offset_binds_current_injection_across_partial_prompt(self):
        old = GOOD + b"veridian> "
        offset = len(old)
        self.assertFalse(verifier.verify(old, "bare", offset)[0])
        current = old + GOOD.split(b"veridian> export ECHO_V=lit\r\n", 1)[1]
        self.assertFalse(verifier.verify(current, "bare", offset)[0])
        complete = old + b"export ECHO_V=lit\r\n" + GOOD.split(b"veridian> export ECHO_V=lit\r\n", 1)[1]
        self.assertTrue(verifier.verify(complete, "bare", offset)[0])
        self.assertFalse(verifier.verify(complete, "bare", len(complete))[0])


if __name__ == "__main__":
    unittest.main()
