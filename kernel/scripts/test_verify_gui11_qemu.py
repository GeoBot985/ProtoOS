import unittest

from verify_gui11_qemu import count_rgb, lab_row_point, lab_run_point, marker


class Gui11VerifierTests(unittest.TestCase):
    def test_catalog_and_run_coordinates_are_inside_expected_regions(self):
        bounds = (100, 80, 760, 560)
        run = lab_run_point(bounds)
        first = lab_row_point(bounds, 0)
        last = lab_row_point(bounds, 5)
        self.assertTrue(bounds[0] < run[0] < bounds[0] + bounds[2])
        self.assertTrue(bounds[1] < run[1] < bounds[1] + bounds[3])
        self.assertLess(first[1], last[1])

    def test_marker_uses_latest_guest_value_and_rejects_missing_values(self):
        text = "GUI|DOS11|SPECIMEN|0000000000000001\nGUI|DOS11|SPECIMEN|0000000000000004\n"
        self.assertEqual(marker(text, "GUI|DOS11|SPECIMEN|"), 4)
        with self.assertRaisesRegex(RuntimeError, "missing serial marker"):
            marker(text, "GUI|DOS11|EXIT_CODE|")

    def test_rgb_count_uses_pixel_triplets(self):
        pixels = bytes((185, 255, 190, 1, 2, 3, 185, 255, 190))
        self.assertEqual(count_rgb(pixels, (185, 255, 190)), 2)


if __name__ == "__main__":
    unittest.main()
