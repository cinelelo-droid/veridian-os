#!/usr/bin/env python3
"""Host tests for COM1 recv classification and raw interactive forwarding (no QEMU).

``interactive_com1_recv_outcome`` is shared by ``run_interactive`` and the
scripted ``PromptRelay`` loop in ``main()``.
"""

import importlib.util
import queue
import unittest
from collections import deque
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "qemu_serial_drive",
    Path(__file__).with_name("qemu-serial-drive.py"),
)
drive = importlib.util.module_from_spec(spec)
spec.loader.exec_module(drive)

drain_host_input_to_com1 = drive.drain_host_input_to_com1
interactive_com1_recv_outcome = drive.interactive_com1_recv_outcome
DETACH_BYTE = drive.DETACH_BYTE


def pop_from_deque(pending: deque):
    def pop_byte():
        if not pending:
            raise queue.Empty
        return pending.popleft()

    return pop_byte


class InteractiveCom1RecvOutcomeTest(unittest.TestCase):
    def test_timeout_waits(self):
        self.assertEqual(
            interactive_com1_recv_outcome(chunk=b"", timed_out=True), "wait"
        )

    def test_empty_recv_means_closed(self):
        self.assertEqual(
            interactive_com1_recv_outcome(chunk=b"", timed_out=False), "closed"
        )

    def test_non_empty_forwards(self):
        self.assertEqual(
            interactive_com1_recv_outcome(chunk=b"veridian> ", timed_out=False),
            "forward",
        )

    def test_scripted_empty_after_timeout_is_not_closed(self):
        """Scripted main must pass timed_out=True on socket.timeout, not b\"\" alone."""
        wait = interactive_com1_recv_outcome(chunk=b"", timed_out=True)
        closed = interactive_com1_recv_outcome(chunk=b"", timed_out=False)
        self.assertEqual(wait, "wait")
        self.assertEqual(closed, "closed")
        self.assertNotEqual(wait, closed)


class InteractiveForwardTest(unittest.TestCase):
    def test_forwards_keys_verbatim_newline_ends_line(self):
        pending = deque([b"h", b"e", b"l", b"p", b"\r", b"q", b"u", b"i", b"t", b"\r"])
        sent: list[bytes] = []

        status, burst = drain_host_input_to_com1(
            sent.append,
            pop_from_deque(pending),
        )
        self.assertEqual(status, "ok")
        self.assertEqual(burst, b"help\rquit\r")
        self.assertEqual(sent, [b"h", b"e", b"l", b"p", b"\r", b"q", b"u", b"i", b"t", b"\r"])

    def test_midline_edit_byte_forwarded_as_typed(self):
        pending = deque([b"p", b"z", b"\x7f", b"s", b"\r"])
        sent: list[bytes] = []

        status, burst = drain_host_input_to_com1(
            sent.append,
            pop_from_deque(pending),
        )
        self.assertEqual(status, "ok")
        self.assertEqual(burst, b"pz\x7fs\r")
        self.assertEqual(sent, [b"p", b"z", b"\x7f", b"s", b"\r"])

    def test_ctrl_right_bracket_detaches_without_sending_detach_byte(self):
        pending = deque([b"l", DETACH_BYTE, b"\r"])
        sent: list[bytes] = []

        status, burst = drain_host_input_to_com1(
            sent.append,
            pop_from_deque(pending),
        )
        self.assertEqual(status, "ctrl]")
        self.assertEqual(burst, b"l")
        self.assertEqual(sent, [b"l"])

    def test_eof_with_ignore_eof_operator_mode(self):
        pending = deque([b"h", b"i", None])
        sent: list[bytes] = []

        status, burst = drain_host_input_to_com1(
            sent.append,
            pop_from_deque(pending),
            ignore_eof=True,
        )
        self.assertEqual(status, "ignored_eof")
        self.assertEqual(burst, b"hi")
        self.assertEqual(sent, [b"h", b"i"])

    def test_partial_burst_then_wait(self):
        pending = deque([b"a", b"b"])
        sent: list[bytes] = []

        status1, burst1 = drain_host_input_to_com1(
            sent.append,
            pop_from_deque(pending),
        )
        self.assertEqual((status1, burst1), ("ok", b"ab"))

        status2, burst2 = drain_host_input_to_com1(
            sent.append,
            pop_from_deque(pending),
        )
        self.assertEqual((status2, burst2), ("ok", b""))


if __name__ == "__main__":
    unittest.main()