from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

import verify_gui07r_qemu as verifier


class Gui07rVerifierTests(unittest.TestCase):
    def test_fixture_has_required_size_and_boundary_specimens(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "LARGE.TXT"
            data = verifier.generate_document(path)
            self.assertEqual(data, path.read_bytes())
            self.assertGreater(len(data), 3 * 4096)
            self.assertEqual(data[4095:4097], b"\r\n")
            self.assertEqual(data[8190:8193], "€".encode("utf-8"))
            self.assertIn(b"REGION-00", data)
            self.assertIn(b"REGION-04", data)
            self.assertTrue(any(data[index:index + 256] == b"L" * 256 for index in range(len(data) - 255)))

    def test_fnv64_matches_standard_empty_and_known_input_vectors(self) -> None:
        self.assertEqual(verifier.fnv(b""), 0xCBF29CE484222325)
        self.assertEqual(verifier.fnv(b"a"), 0xAF63DC4C8601EC8C)

    def test_serial_marker_parser_preserves_exact_hex_values(self) -> None:
        text = "GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|0000000000001000\r\n"
        self.assertEqual(verifier.marker_values(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|"), [4096])
        self.assertEqual(verifier.count_line(text, "GUI|FILESYSTEM|DOCUMENT|CHUNK|PASS"), 0)


if __name__ == "__main__":
    unittest.main()
