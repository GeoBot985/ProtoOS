import json
from pathlib import Path
import tempfile
import unittest

from dos_compat_inspect import inspect_catalog


REPO = Path(__file__).resolve().parents[1]
CATALOG = Path(__file__).with_name("dos_compat_catalog.json")


class CatalogInspectionTests(unittest.TestCase):
    def test_committed_catalog_hashes_sizes_and_static_limitations(self):
        report = inspect_catalog(REPO, CATALOG)
        self.assertEqual(len(report["specimens"]), 6)
        self.assertEqual(report["specimens"][3]["confirmed_metadata"]["bytes"], 1)
        self.assertEqual(report["specimens"][3]["static_candidates"]["selected_opcode_byte_counts"]["0x0f"], 1)
        self.assertIsNone(report["specimens"][0]["dynamically_observed"])
        self.assertIn("not a complete disassembly", report["specimens"][0]["static_candidates"]["warning"])
        rust_catalog = (REPO / "gui/src/dos_catalog.rs").read_text(encoding="utf-8")
        for specimen in report["specimens"]:
            metadata = specimen["confirmed_metadata"]
            self.assertIn(f'id: "{metadata["id"]}"', rust_catalog)
            self.assertIn(f'sha256: "{metadata["sha256"]}"', rust_catalog)

    def test_hash_mismatch_fails_inspection(self):
        catalog = json.loads(CATALOG.read_text(encoding="utf-8"))
        catalog["specimens"][0]["sha256"] = "0" * 64
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "catalog.json"
            path.write_text(json.dumps(catalog), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
                inspect_catalog(REPO, path)


if __name__ == "__main__":
    unittest.main()
