import unittest

from verify_gui_qemu import serial_marker_line_ready


class SerialMarkerReadinessTests(unittest.TestCase):
    def test_partial_marker_prefix_is_not_ready(self):
        self.assertFalse(
            serial_marker_line_ready(
                "earlier\nGUI|WINDOW|MINIMIZED|", "GUI|WINDOW|MINIMIZED|", 8
            )
        )

    def test_complete_marker_line_is_ready(self):
        self.assertTrue(
            serial_marker_line_ready(
                "earlier\nGUI|WINDOW|MINIMIZED|0000000000000101\n",
                "GUI|WINDOW|MINIMIZED|",
                8,
            )
        )

    def test_marker_before_requested_offset_is_ignored(self):
        self.assertFalse(
            serial_marker_line_ready(
                "GUI|WINDOW|MINIMIZED|0000000000000101\nmore",
                "GUI|WINDOW|MINIMIZED|",
                1,
            )
        )


if __name__ == "__main__":
    unittest.main()
