import importlib.util
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("build_data_volume.py")
spec = importlib.util.spec_from_file_location("build_data_volume", SCRIPT)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

class VolumeBoundsTests(unittest.TestCase):
    def test_accepts_dos_83_paths(self):
        self.assertEqual(module.validate_member("cfg/e_end.cfg"), "cfg/e_end.cfg")
        self.assertEqual(module.validate_member("_p_.exe"), "_p_.exe")

    def test_normalizes_backslashes(self):
        self.assertEqual(module.validate_member(r"cfg\e_end.cfg"), "cfg/e_end.cfg")

    def test_rejects_traversal_and_absolute_paths(self):
        for path in ("../evil.com", "cfg/../../evil.com", "/absolute.exe", r"C:\evil.exe"):
            with self.subTest(path=path), self.assertRaises(ValueError):
                module.validate_member(path)

    def test_rejects_non_dos_names(self):
        for path in ("longfilename.exe", "cfg/e_config.toolong", "bad name.exe"):
            with self.subTest(path=path), self.assertRaises(ValueError):
                module.validate_member(path)

    def test_per_file_limit_is_enforced(self):
        with self.assertRaises(ValueError):
            module.enforce_size("big.bin", 11, 10, 0, 20)

    def test_aggregate_limit_is_enforced(self):
        with self.assertRaises(ValueError):
            module.enforce_size("next.bin", 6, 10, 15, 20)

    def test_rejects_device_and_source_overwrite_paths(self):
        for path in (r"\\.\PhysicalDrive0", r"\\?\GLOBALROOT\Device\Harddisk0\Partition1"):
            with self.subTest(path=path), self.assertRaises(ValueError):
                module.validate_output_path(Path(path))
        source = Path("source.zip")
        with self.assertRaises(ValueError):
            module.validate_output_path(source, archive=source)
    def test_positive_limits_are_required(self):
        with self.assertRaises(SystemExit):
            module.main(["--archive", "a.zip", "--inventory", "i.json", "--fixtures", "f", "--nasm", "nasm.exe", "--output", "o.raw", "--max-file-size", "0"])

if __name__ == "__main__":
    unittest.main()
