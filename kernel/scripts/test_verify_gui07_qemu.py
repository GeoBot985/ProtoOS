#!/usr/bin/env python3
"""Focused controls for GUI-07 exact serial-line validation."""
from __future__ import annotations

import unittest

from verify_gui07_qemu import require_single_exact_lines


class ExactSerialLineTests(unittest.TestCase):
    def test_lf_lines_pass(self):
        require_single_exact_lines("before\nGUI|FILESYSTEM|PATH|DOCUMENTS\nafter\n", [
            "GUI|FILESYSTEM|PATH|DOCUMENTS",
        ])

    def test_crlf_lines_pass_after_text_normalization(self):
        require_single_exact_lines("before\r\nGUI|FILESYSTEM|PATH|DOCUMENTS\r\nafter\r\n", [
            "GUI|FILESYSTEM|PATH|DOCUMENTS",
        ])

    def test_missing_marker_fails(self):
        with self.assertRaisesRegex(RuntimeError, "found 0"):
            require_single_exact_lines("GUI|FILESYSTEM|PATH|DOCUMENTS-extra\n", [
                "GUI|FILESYSTEM|PATH|DOCUMENTS",
            ])

    def test_duplicate_marker_fails(self):
        with self.assertRaisesRegex(RuntimeError, "found 2"):
            require_single_exact_lines(
                "GUI|FILESYSTEM|PATH|DOCUMENTS\nGUI|FILESYSTEM|PATH|DOCUMENTS\n",
                ["GUI|FILESYSTEM|PATH|DOCUMENTS"],
            )


if __name__ == "__main__":
    unittest.main()
