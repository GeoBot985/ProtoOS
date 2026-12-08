from __future__ import annotations

import importlib.util
from pathlib import Path
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("generate_rem02_specimen", Path(__file__).parents[1] / "scripts/generate_rem02_specimen.py")
GENERATOR = importlib.util.module_from_spec(SPEC)
assert SPEC and SPEC.loader
SPEC.loader.exec_module(GENERATOR)


class Rem02SpecimenTests(unittest.TestCase):
    def test_independent_specimens_have_distinct_expected_data_and_behavior(self):
        self.assertNotEqual(GENERATOR.SOURCES["no-file"][0], GENERATOR.SOURCES["dpmi"][0])
        self.assertNotEqual(GENERATOR.SOURCES["no-file"][1], GENERATOR.SOURCES["dpmi"][1])
        no_file = GENERATOR.SOURCES["no-file"][0].read_text(encoding="utf-8")
        dpmi = GENERATOR.SOURCES["dpmi"][0].read_text(encoding="utf-8")
        self.assertNotIn("int 0x31", no_file.lower())
        self.assertIn("mov eax, 0x0400", dpmi.lower())
        for source in (no_file, dpmi):
            self.assertIn("DATA_BASE + 160", source)
            self.assertIn("CODE_BASE + expected", source)
            self.assertIn("expected_end - expected", source)
            self.assertIn("0x00004c00", source.lower())

    def test_generated_images_preserve_the_full_formerly_overwritten_range(self):
        nasm = str(Path.home() / "AppData/Local/ProtoOS/tools/nasm-2.16.01/nasm.exe")
        if not Path(nasm).is_file():
            self.skipTest("pinned NASM executable is unavailable")
        with tempfile.TemporaryDirectory(prefix="protoos-rem02-host-") as tmp:
            for name, (_, expected) in GENERATOR.SOURCES.items():
                output = Path(tmp) / f"{name}.le"
                GENERATOR.generate(name, nasm, output)
                data = output.read_bytes()
                le = int.from_bytes(data[0x3C:0x40], "little")
                payload = int.from_bytes(data[le + 0x80:le + 0x84], "little")
                self.assertEqual(data[payload + 4096 + 160:payload + 4096 + 196], expected)

    def test_runtime_fixture_controls_are_test_feature_gated_and_do_not_write_app_data(self):
        r10 = (REPO / "kernel/core/src/arch/x86_64/r10.rs").read_text(encoding="utf-8")
        r11 = (REPO / "kernel/core/src/arch/x86_64/r11.rs").read_text(encoding="utf-8")
        self.assertNotIn("0x4755_4100", r10)
        self.assertNotIn("0x4755_4101", r10)
        self.assertNotIn("peer_witnesses", r10)
        self.assertNotIn("(DATA_BASE + 188) as *mut", r11)
        self.assertIn('#[cfg(feature = "gui22-test")]\n    {\n        let progress', r11)
        self.assertIn('#[cfg(any(feature = "gui21-test", feature = "gui22-test"))]', r11)


if __name__ == "__main__":
    unittest.main()
