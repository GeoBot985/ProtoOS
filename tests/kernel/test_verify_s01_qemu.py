#!/usr/bin/env python3
"""Mutation controls for strict S-01 guest transcript validation."""
from __future__ import annotations

import unittest

from verify_s01_qemu import validate


COMMON = [
    "S01|G0|POST_CR3_BOUNDARY_READS|PASS",
    "S01|G0|ALIAS|PROTOOS_VIEW|RO|SUPERVISOR|NX|PASS",
    "S01|G0|ALIAS|IDENTITY|RW|PASS",
    "S01|G0|ALIAS|PHYSICAL_OFFSET|RW|PASS",
    "S01|G0|BACKING_FRAMES|PHYSICALLY_IMMUTABLE|NO",
    "S01|G0|SUPERVISOR_WRITE|FAULT_ERROR_3|PASS",
    "S01|G0|SUPERVISOR_FETCH|NX_ERROR_11|PASS",
    "S01|G0|CPL3_READ|DENIED|PASS",
    "S01|G0|CPL3_WRITE|DENIED|PASS",
    "S01|G0|ALLOCATOR|NO_ALLOCATE_OR_RELEASE|PASS",
    "S01|G0|PASS",
    "M02|BOOT|PASS",
    "M01|BOOT|PASS",
]
POSITIVE = [
    "S01|FS|GEOMETRY|FAT16|PASS",
    "S01|FS|ROOT_ENUM|PASS",
    "S01|FS|NESTED_ENUM|PASS",
    "S01|FS|MISSING_PATH|PASS",
    "S01|FS|NESTED_LFN|PASS",
    "S01|FS|EMPTY_FILE|PASS",
    "S01|FS|FRAGMENTED_READ|PASS",
    "S01|FS|READ_ONLY|PASS",
    "S01|FS|PASS",
]
NEGATIVE = [
    "S01|FS|REJECT|IDENTIFIED|PASS",
    "INVALID_BACKUP_BOOT",
    "S01|FS|NEGATIVE|PASS",
]


class S01TranscriptTests(unittest.TestCase):
    def test_valid_positive_transcript_passes(self):
        self.assertTrue(validate("\n".join(COMMON + POSITIVE), 33, None)["pass"])

    def test_valid_negative_transcript_passes(self):
        self.assertTrue(validate("\n".join(COMMON + NEGATIVE), 33, "INVALID_BACKUP_BOOT")["pass"])

    def test_duplicate_common_success_marker_fails(self):
        transcript = COMMON + POSITIVE + ["S01|G0|PASS"]
        self.assertFalse(validate("\n".join(transcript), 33, None)["pass"])

    def test_duplicate_filesystem_success_marker_fails(self):
        transcript = COMMON + POSITIVE + ["S01|FS|PASS"]
        self.assertFalse(validate("\n".join(transcript), 33, None)["pass"])

    def test_duplicate_corruption_success_marker_fails(self):
        transcript = COMMON + NEGATIVE + ["S01|FS|NEGATIVE|PASS"]
        self.assertFalse(validate("\n".join(transcript), 33, "INVALID_BACKUP_BOOT")["pass"])

    def test_wrong_error_identity_and_extra_error_fail(self):
        transcript = COMMON + ["S01|FS|REJECT|IDENTIFIED|PASS", "INVALID_GEOMETRY",
                               "INVALID_BACKUP_BOOT", "S01|FS|NEGATIVE|PASS"]
        self.assertFalse(validate("\n".join(transcript), 33, "INVALID_BACKUP_BOOT")["pass"])

    def test_substring_and_wrong_exit_are_not_accepted(self):
        transcript = COMMON + [marker for marker in POSITIVE if marker != "S01|FS|PASS"]
        transcript.append("prefix S01|FS|PASS suffix")
        self.assertFalse(validate("\n".join(transcript), 33, None)["pass"])
        transcript = COMMON + POSITIVE + ["S01|FS|PASS duplicate"]
        self.assertFalse(validate("\n".join(transcript), 33, None)["pass"])
        self.assertFalse(validate("\n".join(COMMON + POSITIVE), 0, None)["pass"])

    def test_geometry_must_be_exactly_one_supported_marker(self):
        transcript = COMMON + POSITIVE + ["S01|FS|GEOMETRY|FAT32|PASS"]
        self.assertFalse(validate("\n".join(transcript), 33, None)["pass"])

    def test_mixed_positive_and_negative_results_fail(self):
        transcript = COMMON + POSITIVE + NEGATIVE
        self.assertFalse(validate("\n".join(transcript), 33, None)["pass"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
