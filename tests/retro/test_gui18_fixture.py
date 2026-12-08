from __future__ import annotations

import hashlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tools" / "retro"))
import le_fixup_decoder
import le_image_layout
from generate_r11_fixture import GUI18_MODES, GUI18_SOURCE, make_gui18_image
from le_complete_relocation import apply_complete


def nasm_path() -> str | None:
    found = shutil.which("nasm")
    if found:
        return found
    local = Path.home() / "AppData/Local/ProtoOS/tools/nasm-2.16.01/nasm.exe"
    return str(local) if local.is_file() else None


class Gui18FixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.nasm = nasm_path()
        if cls.nasm is None:
            raise unittest.SkipTest("NASM is required for GUI-18 specimen checks")

    def assemble(self, mode: str = "gui18-positive") -> bytes:
        with tempfile.TemporaryDirectory(prefix="protoos-gui18-asm-") as directory:
            output = Path(directory) / "app.bin"
            subprocess.run(
                [self.nasm, "-f", "bin", "-Wall", "-Werror", "-D",
                 f"GUI18_MODE={GUI18_MODES[mode]}", str(GUI18_SOURCE), "-o", str(output)],
                check=True,
                capture_output=True,
            )
            return output.read_bytes()

    def test_specimen_layout_and_assembled_boundary_operand(self) -> None:
        code = self.assemble()
        image = make_gui18_image(code)
        layout = le_image_layout.build_load_plan(image, "gui18-synthetic.le")
        decoded = le_fixup_decoder.decode(image, layout)
        self.assertEqual(layout["format"], "LE")
        self.assertTrue(layout["entry"]["within_executable_object"])
        self.assertEqual([(o["virtual_size"], o["flags"]) for o in layout["objects"]],
                         [(8192, 5), (8192, 3)])
        self.assertEqual(decoded["coverage"]["records_decoded"], 3)
        self.assertEqual(decoded["counts_by_source_type"], {"offset32": 2, "selector16": 1})
        self.assertEqual(decoded["records"][0]["source_type"], "selector16")
        self.assertEqual(decoded["records"][0]["source_offsets"], [1])
        self.assertEqual(decoded["records"][1]["source_offsets"], [4094])
        self.assertEqual(decoded["records"][2]["source_offsets"], [-2])
        self.assertEqual(code[0], 0xB8)  # mov eax, selector16 patches its low word
        self.assertEqual(code[4093], 0xBB)  # mov ebx, OFFSET32 immediate
        self.assertEqual(hashlib.sha256(image).hexdigest(),
                         hashlib.sha256(make_gui18_image(self.assemble())).hexdigest())

    def test_gui17_reference_matches_two_placements_and_selector_models(self) -> None:
        image = make_gui18_image(self.assemble())
        layout = le_image_layout.build_load_plan(image, "gui18-synthetic.le")
        decoded = le_fixup_decoder.decode(image, layout)
        a = apply_complete(image, layout, decoded,
                           {1: 0x40000000, 2: 0x40010000}, {1: 0x1B, 2: 0x1B})
        b = apply_complete(image, layout, decoded,
                           {1: 0x50000000, 2: 0x50010000}, {1: 0x33, 2: 0x43})
        self.assertEqual(a["records_accounted"], 3)
        self.assertEqual(a["logical_relocation_operations"], 2)
        self.assertEqual(a["merged_cross_page_representations"], 1)
        self.assertEqual(a["selector_writes"], 1)
        self.assertEqual(a["buffers"][1][4094:4098], (0x40010008).to_bytes(4, "little"))
        self.assertEqual(a["buffers"][1][1:3], (0x1B).to_bytes(2, "little"))
        self.assertEqual(b["buffers"][1][4094:4098], (0x50010008).to_bytes(4, "little"))
        self.assertEqual(b["buffers"][1][1:3], (0x43).to_bytes(2, "little"))
        self.assertNotEqual(a["buffers"][1][4094:4098], b["buffers"][1][4094:4098])
        self.assertNotEqual(a["buffers"][1][1:3], b["buffers"][1][1:3])
        for result in (a, b):
            self.assertTrue(result["independent_write_set_match"])
            self.assertTrue(result["untouched_bytes_unchanged"])
            self.assertTrue(result["source_unchanged"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
