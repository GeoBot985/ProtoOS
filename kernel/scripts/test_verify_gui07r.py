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

    def test_qemu_boots_build_artifact_not_fat_fixture(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            boot_image = Path(directory) / "m01-bios.img"
            fixture_image = Path(directory) / "gui07-fat16.img"
            boot_image.write_bytes(b"bootable build artifact")
            fixture_image.write_bytes(b"FAT16 data fixture")
            build = {
                "artifact": str(boot_image),
                "artifact_sha256": verifier.sha(boot_image),
            }

            actual = verifier.validated_boot_image(build)

            self.assertEqual(actual, boot_image)
            self.assertNotEqual(actual, fixture_image)

    def test_boot_image_hash_mismatch_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            boot_image = Path(directory) / "m01-bios.img"
            boot_image.write_bytes(b"boot image")
            with self.assertRaisesRegex(RuntimeError, "boot image hash mismatch"):
                verifier.validated_boot_image({
                    "artifact": str(boot_image),
                    "artifact_sha256": "0" * 64,
                })


if __name__ == "__main__":
    unittest.main()
