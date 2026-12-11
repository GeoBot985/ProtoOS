#!/usr/bin/env python3
"""Mutation controls for strict M-04 serial-evidence acceptance."""
import unittest
from verify_m04 import application_lifecycle_order, validate

DIGEST = "a" * 64
HASH_LINES = "\n".join(f"M04|PAYLOAD_SHA256|{i}|{DIGEST[i*16:(i+1)*16]}" for i in range(4))
APP = "\n".join([
    "M04|START", HASH_LINES, "M04|ELF|VALIDATED|BEFORE_ENTRY",
    "M04|MAP|PAGE_VA|0000008001000000", "M04|MAP|PAGE_FLAGS|0000000000000005",
    "M04|MAP|PAGE_VA|0000008001002000", "M04|MAP|PAGE_FLAGS|0000000000000006",
    "M04|MAP|PAGE_VA|00000080011ff000", "M04|MAP|PAGE_FLAGS|0000000000000006",
    "M04|MAP|GUARD|UNMAPPED", "M04|LOAD|ENTRY|0000008001000000",
    "M04|LOAD|IMAGE_PAGES|0000000000000002", "M04|LOAD|TOTAL_PAGES|0000000000000003",
    "M04|TASK|A|FRAME_VALIDATED|PASS",
    "M04|TASK|A|START|CPL3", "M04|SCHEDULE|PREEMPT|A_TO_B",
    "M04|PEER|B|CONTINUED|PASS", "M04|APP|RESULT|000000000007a314",
    "M04|APP|EXIT_STATUS|0000000000000000", "M04|CLEANUP|A|REVOKE_RELEASE|PASS",
    "M04|APP|ACCEPTED_RESULT|000000000007a314", "M04|SCENARIO|APPLICATION|PASS",
    "M03|MEMORY|REVOKE_RELEASE_ZERO_REUSE|PASS", "M04|MEMORY|FINAL_ACCOUNTING|PASS", "M04|BOOT|PASS",
])
INVALID = "\n".join([
    "M04|START", HASH_LINES, "M04|REJECT|BEFORE_FRAME_ACQUIRE|PASS",
    "M04|REJECT|NO_TASK_A_ENTRY|PASS", "M04|REJECT|ELF_VALIDATION|PASS",
    "M04|REJECT|ERROR_CODE|0000000000000003", "M04|SCENARIO|INVALID|PASS", "M04|BOOT|PASS",
])

class StrictEvidenceTests(unittest.TestCase):
    def check_app(self, text=APP, code=33, timeout=False):
        return validate("a1", text, code, timeout, DIGEST)["pass"]

    def test_valid_application(self): self.assertTrue(self.check_app())
    def test_preemption_before_start_trap_can_resume_and_complete(self):
        before = (
            "M04|TASK|A|FRAME_VALIDATED|PASS\n"
            "M04|TASK|A|START|CPL3\n"
            "M04|SCHEDULE|PREEMPT|A_TO_B\n"
            "M04|PEER|B|CONTINUED|PASS\n"
        )
        after = (
            "M04|TASK|A|FRAME_VALIDATED|PASS\n"
            "M04|SCHEDULE|PREEMPT|A_TO_B\n"
            "M04|PEER|B|CONTINUED|PASS\n"
            "M04|TASK|A|START|CPL3\n"
        )
        self.assertTrue(self.check_app(APP.replace(before, after)))
    def test_fault_allows_preemption_before_start_handshake(self):
        serial = "\n".join([
            "M04|SCHEDULE|PREEMPT|A_TO_B", "M04|PEER|B|CONTINUED|PASS",
            "M04|TASK|A|START|CPL3", "M04|FAULT|A|VECTOR14|CPL3|SUPERVISOR_READ|PASS",
            "M04|TASK|A|TERMINATED|FAULT", "M04|CLEANUP|A|REVOKE_RELEASE|PASS",
        ])
        self.assertTrue(application_lifecycle_order("fault", serial))
        self.assertTrue(application_lifecycle_order("fault", serial.replace(
            "M04|PEER|B|CONTINUED|PASS\nM04|TASK|A|START|CPL3\n",
            "M04|TASK|A|START|CPL3\nM04|PEER|B|CONTINUED|PASS\n",
        )))
        self.assertFalse(application_lifecycle_order("fault", serial.replace(
            "M04|TASK|A|START|CPL3\n", ""
        )))
        self.assertFalse(application_lifecycle_order("fault", serial.replace(
            "M04|PEER|B|CONTINUED|PASS\n", ""
        )))
    def test_peer_must_follow_application_preemption(self):
        self.assertFalse(self.check_app(APP.replace(
            "M04|SCHEDULE|PREEMPT|A_TO_B\nM04|PEER|B|CONTINUED|PASS\n",
            "M04|PEER|B|CONTINUED|PASS\nM04|SCHEDULE|PREEMPT|A_TO_B\n",
        )))
    def test_missing_result_rejected(self): self.assertFalse(self.check_app(APP.replace("M04|APP|RESULT|000000000007a314\n", "")))
    def test_duplicate_success_rejected(self): self.assertFalse(self.check_app(APP + "\nM04|BOOT|PASS"))
    def test_wrong_result_rejected(self): self.assertFalse(self.check_app(APP.replace("000000000007a314", "0000000000000001")))
    def test_wrong_payload_hash_rejected(self): self.assertFalse(validate("a1", APP, 33, False, "b"*64)["pass"])
    def test_unexpected_fault_rejected(self): self.assertFalse(self.check_app(APP + "\nM04|FAULT|A|VECTOR14|CPL3|SUPERVISOR_READ|PASS"))
    def test_missing_peer_rejected(self): self.assertFalse(self.check_app(APP.replace("M04|PEER|B|CONTINUED|PASS\n", "")))
    def test_wrong_exit_code_rejected(self): self.assertFalse(self.check_app(APP, 1))
    def test_timeout_rejected(self): self.assertFalse(self.check_app(APP, 33, True))
    def test_writable_executable_mapping_rejected(self): self.assertFalse(self.check_app(APP.replace("PAGE_FLAGS|0000000000000005", "PAGE_FLAGS|0000000000000007")))
    def test_missing_guard_evidence_rejected(self): self.assertFalse(self.check_app(APP.replace("M04|MAP|GUARD|UNMAPPED\n", "")))
    def test_missing_initial_frame_validation_rejected(self): self.assertFalse(self.check_app(APP.replace("M04|TASK|A|FRAME_VALIDATED|PASS\n", "")))
    def test_unverified_page_count_rejected(self): self.assertFalse(self.check_app(APP.replace("TOTAL_PAGES|0000000000000003", "TOTAL_PAGES|0000000000000004")))
    def test_valid_invalid_rejection(self): self.assertTrue(validate("invalid", INVALID, 33, False, DIGEST)["pass"])
    def test_invalid_without_category_rejected(self): self.assertFalse(validate("invalid", INVALID.replace("0000000000000003", "0000000000000002"), 33, False, DIGEST)["pass"])

if __name__ == "__main__": unittest.main(verbosity=2)
