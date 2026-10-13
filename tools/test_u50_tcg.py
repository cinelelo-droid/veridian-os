#!/usr/bin/env python3
"""Check U50 serial pacing with interleaved tails and raw assertion boundaries."""
import importlib
import re
import unittest

runner = importlib.import_module("run-u50-tcg")


class Socket:
    def __init__(self, session, output, dropped=None):
        self.session, self.output, self.dropped = session, output, dropped
        self.sent = []

    def sendall(self, data):
        self.sent.append(data)
        if data == b"\n":
            self.session.data.extend(b"\r\n[SHELL] cmd=echo\r\n" + self.output + b"veridian> ")
        elif data != self.dropped:
            self.session.data.extend(data + b"[registry] Returning error status! Words: [loader] ready\r\nUNKNOWN\r\n")


class Session(runner.Session):
    def __init__(self, output=b"", dropped=None):
        self.data = bytearray()
        self.sock = Socket(self, output, dropped)

    def expect_echo(self, marker, start, seconds):
        visible, positions = runner.observer.echo_view(self.data)
        index = visible.find(marker, start)
        if index < 0:
            raise TimeoutError("missing individual echo")
        return index, positions

    def expect(self, marker, start, seconds):
        index = self.data.find(marker, start)
        if index < 0:
            raise TimeoutError("missing recovered prompt")
        return index


class Observer(unittest.TestCase):
    def test_interleaved_orphan_tails_do_not_require_a_contiguous_echo(self):
        session = Session(b"native output\r\n")
        response = session.command("echo unique-marker")
        self.assertIn("native output", response)
        self.assertEqual(session.sock.sent, [bytes([b]) for b in b"echo unique-marker\n"])

    def test_expected_marker_in_input_is_excluded_from_the_raw_response(self):
        response = Session().command("echo u50-native-progress")
        self.assertNotIn("u50-native-progress", response)

    def test_response_assertions_keep_unfiltered_diagnostics(self):
        response = Session(b"[registry] native diagnostic\r\nactual\r\n").command("echo x")
        self.assertIn("[registry] native diagnostic", response)
        self.assertIn("actual", response)

    def test_an_unobserved_individual_byte_cannot_complete_the_command(self):
        with self.assertRaises(TimeoutError):
            Session(dropped=b"z").command("echo z")

    def test_empty_or_overlong_input_is_rejected_before_sending(self):
        for text in ("", "x" * 128):
            session = Session()
            with self.assertRaises(ValueError):
                session.command(text)
            self.assertEqual(session.sock.sent, [])

    def test_raw_literal_accepts_only_known_diagnostic_interleaving(self):
        raw = "genfile: created bytes=[registry] Received IPC! op=OP_LOOKUP\n4097"
        self.assertIsNotNone(re.search(runner.raw_literal("genfile: created bytes=4097"), raw))
        self.assertIsNone(re.search(runner.raw_literal("genfile: created bytes=4097"), raw.replace("4097", "4096")))
        self.assertIsNone(re.search(runner.raw_literal("genfile: created bytes=4097"), "genfile: created bytes=unexpected\n4097"))


if __name__ == "__main__":
    unittest.main()
