import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import dos_executable_inspector as inspector


def mz_fixture(total=64, relocation_count=1):
    data = bytearray(max(total, 64))
    data[:2] = b"MZ"
    struct.pack_into("<HHHHHHHHHHHH", data, 2,
                     total % 512 or 512, (total + 511) // 512,
                     relocation_count, 4, 2, 0xFFFF, 0x1234, 0x200,
                     0x100, 0x5678, 0x9abc, 0x1c)
    struct.pack_into("<H", data, 0x1a, 0)  # overlay number
    if relocation_count:
        struct.pack_into("<HH", data, 0x1c, 0x10, 0x20)
    return data


class InspectorTests(unittest.TestCase):
    def test_mz_reports_header_load_range_registers_and_relocations(self):
        result = inspector.inspect(bytes(mz_fixture()))
        self.assertEqual(result["structural_identification"]["format"], "DOS MZ")
        self.assertEqual(result["mz"]["header_size_bytes"], 64)
        self.assertEqual(result["mz"]["declared_file_size_bytes"], 64)
        self.assertEqual(result["mz"]["relocation_count"], 1)
        self.assertEqual(result["mz"]["initial_cs_ip"], {"cs": 0x9abc, "ip": 0x5678})
        self.assertEqual(result["mz"]["initial_ss_sp"], {"ss": 0x1234, "sp": 0x200})
        self.assertEqual(result["mz"]["load_image_file_range"], [64, 64])
        self.assertFalse(result["execution_performed"])

    def test_rejects_relocation_table_outside_header(self):
        data = mz_fixture()
        struct.pack_into("<H", data, 0x18, 0x3f)
        with self.assertRaisesRegex(inspector.FormatError, "relocation table"):
            inspector.inspect(bytes(data))

    def test_le_signature_is_only_confirmed_when_pointed_to_and_bounded(self):
        ext = 64
        data = bytearray(64 + 0xC4)
        data[:64] = mz_fixture(64, relocation_count=0)
        data[0x3c:0x40] = struct.pack("<I", ext)
        data[ext:ext + 2] = b"LE"
        struct.pack_into("<I", data, ext + 0x28, 4096)
        result = inspector.inspect(bytes(data))
        self.assertEqual(result["extended_header"]["format"], "LE")
        self.assertTrue(result["extended_header"]["outside_declared_mz_image"])
        self.assertEqual(result["structural_identification"]["chained_format_confidence"],
                         "confirmed signature at MZ e_lfanew")

    def test_truncated_chained_header_rejected(self):
        data = bytearray(66)
        data[:64] = mz_fixture(64, relocation_count=0)
        struct.pack_into("<I", data, 0x3c, 64)
        data[64:66] = b"LE"
        with self.assertRaisesRegex(inspector.FormatError, "LE fixed header"):
            inspector.inspect(bytes(data))

    def test_out_of_file_reserved_pointer_is_ambiguous_not_mz_failure(self):
        data = mz_fixture(64, relocation_count=0)
        struct.pack_into("<I", data, 0x3c, 0x1000)
        result = inspector.inspect(bytes(data))
        self.assertEqual(result["structural_identification"]["format"], "DOS MZ")
        self.assertIn("outside the actual file", result["unsupported_or_ambiguous"][0]["reason"])

    def test_pointer_inside_header_is_ignored_for_ordinary_mz(self):
        data = mz_fixture(64, relocation_count=0)
        struct.pack_into("<I", data, 0x3c, 32)
        result = inspector.inspect(bytes(data))
        self.assertEqual(result["structural_identification"]["format"], "DOS MZ")
        self.assertIn("inside the declared MZ header", result["unsupported_or_ambiguous"][0]["reason"])

    def test_ordinary_short_header_does_not_treat_load_bytes_as_e_lfanew(self):
        data = bytearray(mz_fixture(128, relocation_count=1))
        struct.pack_into("<H", data, 8, 2)  # 32-byte legacy MZ header
        struct.pack_into("<I", data, 0x3c, 0xfffffff0)  # ordinary load-image bytes
        result = inspector.inspect(bytes(data))
        self.assertEqual(result["structural_identification"]["format"], "DOS MZ")
        self.assertNotIn("extended_header", result)
        self.assertNotIn("dos_stub_present", result["mz"])

    def test_ordinary_64_byte_mz_with_zero_e_lfanew_has_no_stub(self):
        data = mz_fixture(128, relocation_count=1)
        result = inspector.inspect(bytes(data))
        self.assertEqual(result["structural_identification"]["format"], "DOS MZ")
        self.assertNotIn("extended_header", result)
        self.assertNotIn("dos_stub_present", result["mz"])

    def test_lx_page_map_extent_uses_eight_byte_entries(self):
        ext = 64
        map_offset = 0xC4 + 24
        size = ext + map_offset + 8
        data = bytearray(size)
        data[:64] = mz_fixture(64, relocation_count=0)
        data[2:4] = struct.pack("<H", size)
        struct.pack_into("<I", data, 0x3c, ext)
        data[ext:ext + 2] = b"LX"
        struct.pack_into("<I", data, ext + 0x14, 1)  # pages
        struct.pack_into("<I", data, ext + 0x40, 0xC4)  # object table
        struct.pack_into("<I", data, ext + 0x44, 1)  # objects
        struct.pack_into("<I", data, ext + 0x48, map_offset)
        struct.pack_into("<I", data, ext + 0x28, 4096)
        valid = inspector.inspect(bytes(data))
        self.assertEqual(valid["extended_header"]["page_map_entry_size"], 8)
        truncated = bytearray(data[:-1])
        struct.pack_into("<H", truncated, 2, len(truncated))
        with self.assertRaisesRegex(inspector.FormatError, "LX page map"):
            inspector.inspect(bytes(truncated))

    def test_raw_com_and_extender_string_remain_heuristic(self):
        result = inspector.inspect(b"DOS4GW" + bytes(range(1, 40)), "SAMPLE.COM")
        self.assertEqual(result["structural_identification"]["format"], "raw DOS COM candidate")
        self.assertEqual(result["structural_identification"]["confidence"], "heuristic")
        self.assertIn("string", result["signatures"][0]["meaning"])

    def test_unknown_format_is_not_promoted_by_extender_string(self):
        result = inspector.inspect(b"DOS4GW" + bytes(0x10000))
        self.assertEqual(result["structural_identification"]["format"], "unknown")

    def test_configurable_input_size_limit(self):
        with self.assertRaisesRegex(inspector.FormatError, "size limit"):
            inspector.inspect(b"012345", max_input_size=5)
        self.assertEqual(inspector.inspect(b"12345", max_input_size=5)["file"]["configured_max_size"], 5)

    def test_cli_enforces_configured_input_size_before_inspection(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "sample.bin"
            path.write_bytes(b"123456")
            script = Path(inspector.__file__)
            result = subprocess.run([sys.executable, str(script), str(path), "--max-input-size", "5"],
                                    text=True, capture_output=True, check=False)
        self.assertEqual(result.returncode, 1)
        self.assertIn("size limit", result.stderr)


if __name__ == "__main__":
    unittest.main()
