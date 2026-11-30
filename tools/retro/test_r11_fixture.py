#!/usr/bin/env python3
"""Independent source, relocation, object-layout and app-opcode checks for R11."""
from __future__ import annotations

import hashlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from generate_r11_fixture import MODES, ROOT, SOURCE, make_image


class R11FixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.nasm = shutil.which("nasm")
        if cls.nasm is None:
            raise unittest.SkipTest("NASM is required for reproducible R11 fixture checks")

    def assemble(self, mode: str) -> bytes:
        with tempfile.TemporaryDirectory(prefix="protoos-r11-host-test-") as directory:
            output = Path(directory) / "app.bin"
            subprocess.run(
                [self.nasm, "-f", "bin", "-Wall", "-Werror", "-D", f"R11_MODE={MODES[mode]}", str(SOURCE), "-o", str(output)],
                check=True,
                capture_output=True,
            )
            return output.read_bytes()

    def test_real_source_assembles_as_32_bit_flat_application(self) -> None:
        code = self.assemble("positive")
        self.assertGreater(len(code), 20)
        self.assertEqual(code[0], 0xBE)  # mov esi, imm32, patched by LE relocation
        self.assertIn(b"\xcd\x84", code)
        self.assertIn((0x52313145).to_bytes(4, "little"), code)

    def test_le_image_has_code_data_and_relocated_data_pointer(self) -> None:
        image = make_image(self.assemble("positive"))
        h = int.from_bytes(image[0x3C:0x40], "little")
        self.assertEqual(image[h : h + 4], b"LE\0\0")
        self.assertEqual(int.from_bytes(image[h + 0x18 : h + 0x1C], "little"), 1)
        fix_page = h + int.from_bytes(image[h + 0x68 : h + 0x6C], "little")
        fix_rec = h + int.from_bytes(image[h + 0x6C : h + 0x70], "little")
        self.assertEqual([int.from_bytes(image[fix_page + i * 4 : fix_page + (i + 1) * 4], "little") for i in range(5)], [0, 9, 9, 9, 9])
        self.assertEqual(image[fix_rec], 7)
        self.assertEqual(int.from_bytes(image[fix_rec + 2 : fix_rec + 4], "little"), 1)
        self.assertEqual(image[fix_rec + 4], 2)
        self.assertEqual(int.from_bytes(image[fix_rec + 5 : fix_rec + 9], "little"), 8)
        payload = image[-8192:]
        self.assertEqual(payload[4096 + 8 : 4096 + 12], (17).to_bytes(4, "little"))
        self.assertEqual(payload[4096 + 12 : 4096 + 16], (25).to_bytes(4, "little"))
        self.assertEqual(hashlib.sha256(image).hexdigest(), hashlib.sha256(make_image(self.assemble("positive"))).hexdigest())

    def test_negative_code_variants_are_distinct_and_targeted(self) -> None:
        code_write = self.assemble("code-page-write")
        kernel_read = self.assemble("kernel-read")
        kernel_write = self.assemble("kernel-write")
        data_exec = self.assemble("data-exec")
        wrong = self.assemble("wrong-result")
        self.assertIn(bytes.fromhex("c6050010004090"), code_write)
        self.assertIn(bytes.fromhex("8b7e108b07"), kernel_read)
        self.assertIn(bytes.fromhex("8b7e10c707efbeadde"), kernel_write)
        self.assertIn(bytes.fromhex("b800000140ffe0"), data_exec)
        self.assertIn(bytes.fromhex("40"), wrong)
        self.assertNotEqual(code_write, kernel_write)


if __name__ == "__main__":
    unittest.main(verbosity=2)
