#!/usr/bin/env python3
"""Host tests for prompt-gated COM1 turn relay (no QEMU)."""

import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "serial_prompt_relay",
    Path(__file__).with_name("serial_prompt_relay.py"),
)
relay_mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(relay_mod)

PromptRelay = relay_mod.PromptRelay
DEFAULT_PROMPT = relay_mod.DEFAULT_PROMPT


class FakeClock:
    def __init__(self, start: float = 1000.0):
        self.t = start

    def now(self) -> float:
        return self.t

    def advance(self, dt: float) -> None:
        self.t += dt


class PromptRelayTest(unittest.TestCase):
    def test_ingest_counts_prompts_across_chunk_boundaries(self):
        r = PromptRelay()
        parts = [
            b"boot\r\nveridian",
            b"> ",
            b"ok\r\nveridian> ",
        ]
        total_new = 0
        for p in parts:
            total_new += r.ingest(p)
        self.assertEqual(r.prompt_count, 2)
        self.assertEqual(total_new, 2)
        self.assertIn(DEFAULT_PROMPT, r.buffer)

    def test_may_send_only_after_prompt(self):
        r = PromptRelay()
        self.assertFalse(r.may_send_next(0))
        r.ingest(b"veridian> ")
        self.assertTrue(r.may_send_next(0))
        self.assertFalse(r.may_send_next(1))

    def test_run_turn_waits_then_sends(self):
        clock = FakeClock()
        chunks = [
            b"[SHELL] hello\r\nveridian> ",
            b"help output\r\nveridian> ",
        ]
        sent_payloads: list[bytes] = []

        def recv() -> bytes:
            return chunks.pop(0) if chunks else b""

        def send(payload: bytes) -> None:
            sent_payloads.append(payload)

        r = PromptRelay(now=clock.now)
        ok, n = r.run_turn(
            recv, send, "help", sent_commands=0, deadline=clock.t + 10.0
        )
        self.assertTrue(ok)
        self.assertEqual(n, 1)
        self.assertEqual(sent_payloads, [b"help\n"])

        ok2, n2 = r.run_turn(
            recv, send, "ls", sent_commands=n, deadline=clock.t + 10.0
        )
        self.assertTrue(ok2)
        self.assertEqual(n2, 2)
        self.assertEqual(sent_payloads, [b"help\n", b"ls\n"])

    def test_run_turn_times_out_without_prompt(self):
        clock = FakeClock()
        r = PromptRelay(now=clock.now)

        def recv() -> bytes:
            clock.advance(0.1)
            return b""

        ok, n = r.run_turn(
            recv, lambda _b: None, "help", sent_commands=0, deadline=clock.t + 0.25
        )
        self.assertFalse(ok)
        self.assertEqual(n, 0)

    def test_scripted_two_turn_session(self):
        """One line at a time: observe prompt, send, observe next prompt."""
        transcript = (
            b"banner\r\nveridian> "
            b"  hello.txt\r\nveridian> "
            b"bye\r\n"
        )
        idx = 0
        chunk_size = 11

        def recv() -> bytes:
            nonlocal idx
            if idx >= len(transcript):
                return b""
            out = transcript[idx : idx + chunk_size]
            idx += chunk_size
            return out

        r = PromptRelay()
        sent: list[str] = []
        commands = ["ls", "quit"]
        for cmd in commands:
            def send(_payload: bytes, c: str = cmd) -> None:
                sent.append(c)

            ok, _ = r.run_turn(
                recv,
                send,
                cmd,
                sent_commands=len(sent),
                deadline=1e12,
            )
            self.assertTrue(ok, cmd)
        self.assertEqual(sent, commands)
        self.assertGreaterEqual(r.prompt_count, 2)


if __name__ == "__main__":
    unittest.main()