import unittest

from generate_gui21_fat import FILES, build


class Gui21FatFixtureTests(unittest.TestCase):
    def test_generated_fat16_volume_has_self_verified_files_and_hashes(self) -> None:
        image, manifest = build()
        self.assertEqual(manifest["filesystem"], "FAT16 raw superfloppy")
        self.assertEqual(manifest["image_bytes"], len(image))
        self.assertTrue(manifest["verified_by_independent_bpb_root_fat_readback"])
        self.assertEqual(set(manifest["files"]), set(FILES))
        for name, data in FILES.items():
            self.assertEqual(manifest["files"][name]["length"], len(data))
        self.assertEqual(manifest["files"]["EMPTY.BIN"]["length"], 0)
        self.assertIn(0, FILES["DATA.BIN"])
        self.assertIn(0x80, FILES["DATA.BIN"])


if __name__ == "__main__":
    unittest.main()
