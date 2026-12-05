"""Prompt-gated COM1 turn relay for scripted VeridianOS shell sessions.

Callers send one command line only after the guest reprints ``veridian> ``,
and absorb guest TX until the next prompt (or a timeout) before the following
line.  The relay is transport-agnostic: unit tests drive it with in-memory
chunks; ``tools/qemu-serial-drive.py`` wires it to a TCP socket.
"""

from __future__ import annotations

import time
from typing import Callable, Optional

DEFAULT_PROMPT = b"veridian> "

RecvFn = Callable[[], bytes]
SendFn = Callable[[bytes], None]
NowFn = Callable[[], float]


class PromptRelay:
    """Accumulate guest TX and gate host command injection on prompts."""

    def __init__(self, prompt: bytes = DEFAULT_PROMPT, now: NowFn = time.monotonic):
        self.prompt = prompt
        self._now = now
        self.buffer = bytearray()
        self.prompt_count = 0

    def ingest(self, chunk: bytes) -> int:
        """Append guest bytes; return count of newly observed prompts."""
        if not chunk:
            return 0
        self.buffer.extend(chunk)
        new_total = self.buffer.count(self.prompt)
        delta = new_total - self.prompt_count
        self.prompt_count = new_total
        return delta

    def may_send_next(self, sent_commands: int) -> bool:
        """True when another prompt arrived and a new command may be sent."""
        return self.prompt_count > sent_commands

    def send_line(self, send: SendFn, line: str) -> None:
        send(line.encode() + b"\n")

    def wait_until_prompts(
        self,
        recv: RecvFn,
        *,
        need_count: int,
        deadline: float,
        on_chunk: Optional[Callable[[bytes], None]] = None,
        idle_sleep: float = 0.05,
    ) -> bool:
        """Read via ``recv`` until ``prompt_count >= need_count`` or ``deadline``."""
        while self.prompt_count < need_count and self._now() < deadline:
            chunk = recv()
            if chunk:
                self.ingest(chunk)
                if on_chunk:
                    on_chunk(chunk)
            else:
                time.sleep(idle_sleep)
        return self.prompt_count >= need_count

    def run_turn(
        self,
        recv: RecvFn,
        send: SendFn,
        line: str,
        *,
        sent_commands: int,
        deadline: float,
        on_chunk: Optional[Callable[[bytes], None]] = None,
    ) -> tuple[bool, int]:
        """Wait for a prompt, send ``line``, return ``(ok, new_sent_count)``."""
        need = sent_commands + 1
        if not self.wait_until_prompts(
            recv, need_count=need, deadline=deadline, on_chunk=on_chunk
        ):
            return False, sent_commands
        self.send_line(send, line)
        return True, sent_commands + 1

