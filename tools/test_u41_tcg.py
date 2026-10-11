"""Tests of the session observer; these are host transport tests, not TCG proof."""

import importlib
import io
from pathlib import Path
import socket
import struct
import tempfile
import threading
import unittest

runner = importlib.import_module("run-u41-tcg")


class Alive:
    def poll(self):
        return None


class ObserverTests(unittest.TestCase):
    def response(self, command, output, existing=b""):
        client, server = socket.socketpair()
        def echo():
            with server:
                while True:
                    byte = server.recv(1)
                    if not byte:
                        return
                    server.sendall(byte)
                    if byte == b"\n":
                        server.sendall(output + b"veridian> ")
                        return
        thread = threading.Thread(target=echo)
        thread.start()
        with client:
            session = runner.Session(client, Alive(), io.BytesIO())
            session.data.extend(existing)
            response = session.command(command)
        thread.join(timeout=1)
        self.assertFalse(thread.is_alive())
        return response

    def test_expected_text_in_input_does_not_count_as_output(self):
        response = self.response("echo expected-token", b"other-token\r\n")
        self.assertEqual(response, "other-token\n")
        self.assertNotIn("expected-token", response)

    def test_only_bytes_after_echoed_newline_are_returned(self):
        self.assertEqual(self.response("jobs", b"jobs: none\r\n"), "jobs: none\n")

    def test_a_previous_prompt_cannot_complete_the_next_command(self):
        self.assertEqual(self.response("uptime", b"uptime 42 us\r\n", b"veridian> "), "uptime 42 us\n")

    def test_staging_measures_unaligned_load_and_ignores_empty_segment(self):
        elf = bytearray(64 + 2*56)
        elf[:5] = b"\x7fELF\x02"
        struct.pack_into("<Q", elf, 32, 64)
        struct.pack_into("<HH", elf, 54, 56, 2)
        struct.pack_into("<IIQQQQQQ", elf, 64, 1, 5, 0, 0x1003, 0, 100, 4096, 4096)
        struct.pack_into("<IIQQQQQQ", elf, 120, 1, 6, 0, 0x3000, 0, 0, 0, 4096)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "shell.elf"
            path.write_bytes(elf)
            self.assertEqual(runner.load_pages(path), 2)


if __name__ == "__main__":
    unittest.main()
