#!/usr/bin/env python3
"""Focused controls for GUI-07 exact serial-line validation."""
from __future__ import annotations

import unittest

from verify_gui07_qemu import require_exact_line_counts


class ExactSerialLineTests(unittest.TestCase):
    def test_lf_lines_pass(self):
        require_exact_line_counts(
            "before\nGUI|FILESYSTEM|PATH|DOCUMENTS\nafter\n",
            {"GUI|FILESYSTEM|PATH|DOCUMENTS": 1},
        )

    def test_crlf_lines_pass_after_text_normalization(self):
        require_exact_line_counts(
            "before\r\nGUI|FILESYSTEM|PATH|DOCUMENTS\r\nafter\r\n",
            {"GUI|FILESYSTEM|PATH|DOCUMENTS": 1},
        )

    def test_missing_marker_fails(self):
        with self.assertRaisesRegex(RuntimeError, "found 0"):
            require_exact_line_counts(
                "GUI|FILESYSTEM|PATH|DOCUMENTS-extra\n",
                {"GUI|FILESYSTEM|PATH|DOCUMENTS": 1},
            )

    def test_duplicate_marker_fails(self):
        with self.assertRaisesRegex(RuntimeError, "found 2"):
            require_exact_line_counts(
                "GUI|FILESYSTEM|PATH|DOCUMENTS\nGUI|FILESYSTEM|PATH|DOCUMENTS\n",
                {"GUI|FILESYSTEM|PATH|DOCUMENTS": 1},
            )

    def test_expected_navigation_revisits_are_counted(self):
        require_exact_line_counts(
            "GUI|FILESYSTEM|PATH|DOCUMENTS\nGUI|FILESYSTEM|PATH|DOCUMENTS\n",
            {"GUI|FILESYSTEM|PATH|DOCUMENTS": 2},
        )


if __name__ == "__main__":
    unittest.main()
