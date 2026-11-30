import unittest

from verify_gui10_qemu import frame_hash, marker
from verify_gui_qemu import start_menu_item_center


class WindowedVgaEvidenceTests(unittest.TestCase):
    def test_guest_reference_hashes_change_with_r7_position(self):
        self.assertEqual(frame_hash(152, 92), frame_hash(152, 92))
        self.assertNotEqual(frame_hash(152, 92), frame_hash(156, 94))

    def test_serial_frame_hash_parses_fixed_width_hex(self):
        value = frame_hash(152, 92)
        line = f"GUI|DOS10|FRAME_HASH|{value:016x}\n"
        self.assertEqual(marker(line, "GUI|DOS10|FRAME_HASH|"), value)

    def test_vga_demo_is_eleventh_start_menu_entry(self):
        self.assertEqual(start_menu_item_center(720, 10), 626)


if __name__ == "__main__":
    unittest.main()
