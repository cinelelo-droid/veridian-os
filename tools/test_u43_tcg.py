#!/usr/bin/env python3
"""Regression tests for raw/echo boundaries with interleaved domain diagnostics."""
import importlib
import unittest

runner = importlib.import_module("run-u43-tcg")


class EchoBoundaryTests(unittest.TestCase):
    def test_interleaved_rx_diagnostics_preserve_echo_and_raw_mapping(self):
        raw = b"r[CONSOLE] rx byte=0x72\r\nu[registry] Received IPC!\r\nn app\r\n[CONSOLE] rx drained n=8\r\noutput\r\nveridian> "
        visible, positions = runner.echo_view(raw)
        self.assertEqual(visible, b"run app\r\noutput\r\nveridian> ")
        newline = visible.index(b"\n")
        self.assertEqual(raw[positions[newline] + 1:], b"[CONSOLE] rx drained n=8\r\noutput\r\nveridian> ")

    def test_partial_diagnostic_text_never_counts_as_echo(self):
        for tail in (b"[", b"[CON", b"[CONSOLE] run app", b"[registry] run app"):
            self.assertEqual(runner.echo_view(b"r" + tail)[0], b"r")

    def test_program_output_and_unknown_markers_are_preserved(self):
        raw = b"[BYE] env U43=runtime\r\n[unknown] hello\r\n"
        self.assertEqual(runner.echo_view(raw)[0], raw)

    def test_every_chunk_prefix_is_monotonic(self):
        raw = b"r[CONSOLE] rx byte=0x72\r\nu[registry] Received IPC!\r\nn app\r\n"
        previous = b""
        for end in range(len(raw) + 1):
            visible, _ = runner.echo_view(raw[:end])
            self.assertTrue(visible.startswith(previous))
            previous = visible


if __name__ == "__main__":
    unittest.main()
