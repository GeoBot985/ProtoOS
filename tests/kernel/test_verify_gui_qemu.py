import unittest

from verify_gui_qemu import (
    app_bounds_from_serial,
    counter_increment_bounds,
    start_menu_item_center,
    exact_marker_counts,
    mouse_button,
    pixel_region_difference,
    serial_marker_count_ready,
    serial_marker_line_ready,
)


class SerialMarkerReadinessTests(unittest.TestCase):
    def test_region_pixel_difference_ignores_pixels_outside_requested_icon(self):
        left = bytearray(4 * 3 * 3)
        right = bytearray(left)
        right[0:3] = bytes((255, 255, 255))
        right[(1 * 4 + 2) * 3:(1 * 4 + 2) * 3 + 3] = bytes((1, 2, 3))
        self.assertEqual(pixel_region_difference(left, right, 4, (2, 1, 1, 1)), 1)

    def test_boot_success_markers_require_exactly_one_occurrence(self):
        markers = ["M01|BOOT|PASS", "M01|BOOT|SERIAL_OK"]
        self.assertEqual(exact_marker_counts("M01|BOOT|PASS\nM01|BOOT|SERIAL_OK\n", markers),
                         {marker: 1 for marker in markers})
        with self.assertRaisesRegex(RuntimeError, "marker counts invalid"):
            exact_marker_counts("M01|BOOT|PASS\nM01|BOOT|PASS\nM01|BOOT|SERIAL_OK\n", markers)
        with self.assertRaisesRegex(RuntimeError, "marker counts invalid"):
            exact_marker_counts("M01|BOOT|PASS\n", markers)

    def test_mouse_button_supports_primary_and_secondary_buttons(self):
        self.assertEqual(mouse_button(True), {"type": "btn", "data": {"button": "left", "down": True}})
        self.assertEqual(mouse_button(False, "right"), {"type": "btn", "data": {"button": "right", "down": False}})
        with self.assertRaises(ValueError):
            mouse_button(True, "extra")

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

    def test_marker_count_ignores_partial_lines(self):
        marker = "GUI|WINDOW|RESIZED|"
        text = marker + "0000000000000106\n" + marker + "0000000000000106"
        self.assertEqual(serial_marker_count_ready(text, marker, 0), 1)
        self.assertEqual(serial_marker_count_ready(text + "\n", marker, 0), 2)


class ApplicationBoundsEvidenceTests(unittest.TestCase):
    def test_counter_button_rectangle_uses_guest_window_geometry(self):
        window = app_bounds_from_serial(
            "GUI|APP|OPENED|0000000000000100\nGUI|APP|BOUNDS|00100180017c0118\n",
            0x100,
        )
        self.assertEqual(window, (16, 384, 380, 280))
        self.assertEqual(counter_increment_bounds(window), (117, 580, 52, 30))
        self.assertEqual(counter_increment_bounds(window, "blue"), (118, 582, 52, 30))

    def test_start_menu_item_rows_use_current_eleven_item_menu(self):
        self.assertEqual(start_menu_item_center(720, 5), 476)
        self.assertEqual(start_menu_item_center(720, 8), 566)
        self.assertEqual(start_menu_item_center(720, 9), 596)
        self.assertEqual(start_menu_item_center(720, 10), 626)
        self.assertEqual(start_menu_item_center(720, 11), 656)
        with self.assertRaises(ValueError):
            start_menu_item_center(720, 12)

    def test_decodes_bounds_after_matching_open_marker(self):
        text = (
            "GUI|APP|OPENED|0000000000000106\n"
            "GUI|APP|BOUNDS|00300020017c017c\n"
        )
        self.assertEqual(app_bounds_from_serial(text, 0x106), (48, 32, 380, 380))

    def test_rejects_bounds_marker_unrelated_to_an_open_event(self):
        with self.assertRaisesRegex(RuntimeError, "open marker"):
            app_bounds_from_serial("GUI|APP|BOUNDS|0000000000000000\n", 0x106)

    def test_rejects_open_event_without_following_bounds(self):
        with self.assertRaisesRegex(RuntimeError, "bounds marker"):
            app_bounds_from_serial("GUI|APP|OPENED|0000000000000106\n", 0x106)


if __name__ == "__main__":
    unittest.main()
