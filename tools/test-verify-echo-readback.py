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
    b"veridian> run echo --envp ECHO_V=lit\r\nspawned echo pid=10 state=live\r\n"
    b"wait pid=10 exited code=30\r\nveridian> run echo --envp ECHO_V=zzz\r\n"
    b"spawned echo pid=11 state=live\r\nwait pid=11 exited code=31\r\n"
    b"veridian> run --bare echo\r\nspawned echo pid=12 state=live\r\n"
    b"wait pid=12 exited code=9\r\n"
    b"veridian> run echo a b c d e f g h\r\n"
    b"run: argv exceeds the contract bounds (8 entries, 32 bytes each)\r\n"
    b"veridian> run echo --envp\r\nspawned echo pid=14 state=live\r\n"
    b"wait pid=14 exited code=32\r\n"
    b"veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\n"
    b"run echo\r\n"  # second injected line pre-buffers: bare echo,
    # belated prompt glues onto the refusal output
    b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n"
    b"veridian> for v in 1 2 3 4 5 6 7 8; do unset EN_V$v; done\r\n"
    b"run echo\r\n"
    b"veridian> spawned echo pid=15 state=live\r\n"
    b"wait pid=15 exited code=1\r\n"
)

ALL_STAGES = ("export", "args", "bare", "envp-pos", "envp-neg", "bare0",
            "argv-bound", "envp-missing", "envp-over", "envp-recover")


class EchoReadbackTest(unittest.TestCase):
    def test_complete_session(self):
        for stage in ALL_STAGES:
            self.assertTrue(verifier.verify(GOOD, stage)[0], stage)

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
            # echo-envp-argc0 legs: the positive leg must bind code=30
            # (envp carried the verbatim entry), the negative leg
            # code=31 (content-sensitive, not any-envp-present), the
            # bare-RUN leg code=9 (argc=0, out of the 0..=8 band).
            GOOD.replace(b"veridian> run echo --envp ECHO_V=lit\r\n", b""),
            GOOD.replace(b"veridian> run echo --envp ECHO_V=lit", b"veridian> run echo --envp ECHO_V=zzz"),
            GOOD.replace(b"spawned echo pid=10 state=live\r\n", b""),
            GOOD.replace(b"pid=10 exited code=30", b"pid=10 exited code=31"),
            GOOD.replace(b"pid=10 exited code=30", b"pid=10 exited code=3"),
            GOOD.replace(b"veridian> run echo --envp ECHO_V=zzz\r\n", b""),
            GOOD.replace(b"pid=11 exited code=31", b"pid=11 exited code=30"),
            GOOD.replace(b"pid=11 exited code=31", b"pid=11 exited code=1"),
            GOOD.replace(b"veridian> run --bare echo\r\n", b""),
            GOOD.replace(b"veridian> run --bare echo", b"veridian> run echo"),
            GOOD.replace(b"spawned echo pid=12 state=live", b"spawned echo pid=11 state=live"),
            GOOD.replace(b"pid=12 exited code=9", b"pid=12 exited code=1"),
            GOOD.replace(b"pid=12 exited code=9", b"pid=12 exited code=0"),
            GOOD.replace(b"wait pid=12 exited code=9\r\n", b""),
            # echo-bounds legs: the argv/envp overflow refusals are
            # child-free by contract — a spawned ACK in the refuse
            # window is a smuggled clip; the missing-arg arm is a real
            # code=32 child; recovery re-binds code=1 on a fresh pid.
            GOOD.replace(b"veridian> run echo a b c d e f g h\r\n", b""),
            GOOD.replace(b"run: argv exceeds the contract bounds (8 entries, 32 bytes each)\r\n", b""),
            GOOD.replace(b"run: argv exceeds the contract bounds", b"run: argv silently clipped"),
            GOOD.replace(b"veridian> run echo --envp\r\n", b""),
            GOOD.replace(b"spawned echo pid=14 state=live", b"spawned echo pid=12 state=live"),
            GOOD.replace(b"pid=14 exited code=32", b"pid=14 exited code=31"),
            GOOD.replace(b"veridian> for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done\r\n", b""),
            GOOD.replace(b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n", b""),
            GOOD.replace(b"veridian> for v in 1 2 3 4 5 6 7 8; do unset EN_V$v; done\r\n", b""),
            GOOD.replace(b"veridian> spawned echo pid=15 state=live", b"veridian> spawned echo pid=14 state=live"),
            GOOD.replace(b"pid=15 exited code=1", b"pid=15 exited code=0"),
            GOOD.replace(b"wait pid=15 exited code=1\r\n", b""),
        ):
            self.assertFalse(verifier.verify(bad, "envp-recover")[0], bad)

    def test_refusal_legs_reject_spawned_children(self):
        # An ACK inside a refusal window is a smuggled clip, not a
        # pass — every refuse leg must stay child-free.
        smuggle = GOOD.replace(
            b"run: argv exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
            b"spawned echo pid=14 state=live\r\n"
            b"run: argv exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
        )
        self.assertFalse(verifier.verify(smuggle, "envp-recover")[0])
        smuggle = GOOD.replace(
            b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
            b"spawned echo pid=16 state=live\r\n"
            b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
        )
        self.assertFalse(verifier.verify(smuggle, "envp-recover")[0])
        # The glued form of the smuggle carries the belated prompt on the
        # ACK itself; it must fail the same way.
        smuggle = GOOD.replace(
            b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
            b"veridian> spawned echo pid=16 state=live\r\n"
            b"run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
        )
        self.assertFalse(verifier.verify(smuggle, "envp-recover")[0])
        # A refusal landing after the command's own prompt window is a
        # stale answer, not this command's typed refusal.
        stale_refuse = GOOD.replace(
            b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
            b"veridian> \r\n"
            b"run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
        )
        self.assertFalse(verifier.verify(stale_refuse, "envp-recover")[0])

    def test_envp_over_child_free_region_runs_to_next_injection(self):
        # The belated prompt marks only the command's FIRST output
        # line; a smuggled child's ACK may land on any later line of
        # the same output region, bare or prompt-glued.
        for stage in ("envp-over", "envp-recover"):
            post_prompt = GOOD.replace(
                b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
                b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n"
                b"spawned echo pid=16 state=live\r\nwait pid=16 exited code=30\r\n",
            )
            self.assertFalse(verifier.verify(post_prompt, stage)[0], stage)
            glued_ack = GOOD.replace(
                b"veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n",
                b"run: envp exceeds the contract bounds (8 entries, 32 bytes each)\r\n"
                b"veridian> spawned echo pid=16 state=live\r\nwait pid=16 exited code=30\r\n",
            )
            self.assertFalse(verifier.verify(glued_ack, stage)[0], stage)

    def test_pid_freshness_is_setwise_across_legs(self):
        # A recovery ACK replaying ANY earlier leg's pid is a
        # stale-transcript splice, not a fresh pid.
        replay = GOOD.replace(
            b"veridian> spawned echo pid=15 state=live\r\nwait pid=15 exited code=1",
            b"veridian> spawned echo pid=8 state=live\r\nwait pid=8 exited code=1",
        )
        self.assertFalse(verifier.verify(replay, "envp-recover")[0])
        replay = GOOD.replace(
            b"veridian> spawned echo pid=15 state=live\r\nwait pid=15 exited code=1",
            b"veridian> spawned echo pid=12 state=live\r\nwait pid=12 exited code=1",
        )
        self.assertFalse(verifier.verify(replay, "envp-recover")[0])

    def test_refuses_stale_or_out_of_order_answers(self):
        self.assertFalse(verifier.verify(GOOD.replace(b"veridian> run echo a b\r\n", b""), "args")[0])
        self.assertFalse(verifier.verify(GOOD.replace(b"wait pid=8 exited code=3\r\n", b"") + b"wait pid=8 exited code=3\r\n", "bare0")[0])
        self.assertFalse(verifier.verify(GOOD.replace(b"spawned echo pid=8 state=live\r\n", b"veridian> \r\nspawned echo pid=8 state=live\r\n"), "args")[0])

    def test_refused_export_and_latest_injection(self):
        refused = GOOD.replace(
            b"veridian> run echo a b",
            b"export: variable table full (16 vars)\r\nveridian> run echo a b",
        )
        for stage in ALL_STAGES:
            self.assertFalse(verifier.verify(refused, stage)[0], stage)
        self.assertFalse(verifier.verify(GOOD + b"veridian> export ECHO_V=lit\r\n", "bare0")[0])

    def test_refused_export_cannot_pass_on_stale_re_echo(self):
        stale = GOOD.replace(
            b"veridian> run echo a b",
            b"export: variable table full (16 vars)\r\n"
            b"veridian> export ECHO_V=lit\r\nveridian> run echo a b",
        )
        for stage in ALL_STAGES:
            self.assertFalse(verifier.verify(stale, stage)[0], stage)
        clean_recall = GOOD.replace(
            b"veridian> run echo a b",
            b"veridian> export ECHO_V=lit\r\nveridian> run echo a b",
        )
        for stage in ALL_STAGES:
            self.assertFalse(verifier.verify(clean_recall, stage)[0], stage)

    def test_offset_binds_current_injection_across_partial_prompt(self):
        old = GOOD + b"veridian> "
        offset = len(old)
        self.assertFalse(verifier.verify(old, "bare0", offset)[0])
        current = old + GOOD.split(b"veridian> export ECHO_V=lit\r\n", 1)[1]
        self.assertFalse(verifier.verify(current, "bare0", offset)[0])
        complete = old + b"export ECHO_V=lit\r\n" + GOOD.split(b"veridian> export ECHO_V=lit\r\n", 1)[1]
        self.assertTrue(verifier.verify(complete, "bare0", offset)[0])
        self.assertFalse(verifier.verify(complete, "bare0", len(complete))[0])


if __name__ == "__main__":
    unittest.main()
