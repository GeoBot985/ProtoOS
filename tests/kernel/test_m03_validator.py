"""Negative controls for the M-03 standard-mode evidence validator."""
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT_DIR = Path(__file__).resolve().parents[2] / "kernel/scripts"
sys.path.insert(0, str(SCRIPT_DIR))
import verify_m03  # noqa: E402

SOURCE_SHA = "a" * 40
verify_m03.SOURCE_SHA = SOURCE_SHA
IMAGE_SHA = "b" * 64


def valid_standard_transcript() -> str:
    lines = [
        "M02|BOOT|PASS", "M03|START", "M03|MODE|STANDARD", "M03|STACK|GUARDS|PASS",
        "M03|MEMORY|STALE_LEASE_REJECTED|PASS", "M03|MEMORY|REVOKE_RELEASE_ZERO_REUSE|PASS",
        "M03|TASK|A|CR3|0000000000001000", "M03|TASK|A|KERNEL_STACK|0000000000008000",
        "M03|TASK|B|CR3|0000000000002000", "M03|TASK|B|KERNEL_STACK|0000000000009000",
        # Legal startup race: A is preempted before its first test-trap START marker.
        "M03|PREEMPT|A_TO_B", "M03|TASK|B|START", "M03|PREEMPT|B_TO_A",
        "M03|TASK|A|START", "M03|PREEMPT|A_TO_B", "M03|PREEMPT|B_TO_A",
        "M03|CPU|B|NONCOOP_DONE", "M03|EVENT|BLOCK_TASK|0000000000000001",
        "M03|CPU|A|NONCOOP_DONE", "M03|EVENT|SIGNAL_GENERATION|0000000000000001",
        "M03|EVENT|BLOCKED_ZERO_SERVICE|PASS", "M03|EVENT|WAKE_TASK|0000000000000001",
        "M03|STATE|A|GPR|PASS", "M03|STATE|B|GPR|PASS",
        "M03|STATE|A|GPR_X87_XMM_MXCSR|PASS", "M03|STATE|B|GPR_X87_XMM_MXCSR|PASS",
        "M03|TASK|B|FINISH|PASS", "M03|CLEANUP|B|RELEASED_PFN|0000000000000101",
        "M03|TASK|A|FINISH|PASS", "M03|CLEANUP|A|RELEASED_PFN|0000000000000100",
        "M03|SCENARIO|STANDARD|PASS", "M03|BOOT|PASS", "M01|BOOT|PASS",
    ]
    metrics = {
        "M03|SCHED|TICKS|": 3, "M03|SCHED|DISPATCHES_A|": 2, "M03|SCHED|DISPATCHES_B|": 2,
        "M03|SCHED|PREEMPTIONS|": 2, "M03|SCHED|PREEMPTIONS_A|": 1,
        "M03|SCHED|PREEMPTIONS_B|": 1, "M03|SCHED|SERVICE_A|": 2, "M03|SCHED|SERVICE_B|": 2,
        "M03|SCHED|WAIT_A|": 1, "M03|SCHED|WAIT_B|": 1, "M03|SCHED|MAX_WAIT_A|": 1,
        "M03|SCHED|MAX_WAIT_B|": 1, "M03|SCHED|YIELDS|": 1, "M03|SCHED|CONTEXT_SWITCHES|": 3,
        "M03|EVENT|BLOCKS|": 1, "M03|EVENT|WAKES|": 1, "M03|TIMER|IRQ_COUNT|": 3,
        "M03|TIMER|EOI_COUNT|": 3, "M03|TIMER|SPURIOUS_COUNT|": 0, "M03|TIMER|ARM_COUNT|": 3,
        "M03|TIMER|DIVISOR|": 11931, "M03|TIMER|NOMINAL_HZ|": 100,
        "M03|TIMER|TSC_DELTA_MIN|": 1, "M03|TIMER|TSC_DELTA_MAX|": 2,
        "M03|IDLE|ENTRIES|": 0, "M03|IDLE|EXITS|": 0, "M03|MEMORY|PEAK_LEASES|": 2,
        "M03|RESOURCE|TASK_RECORD_BYTES|": 0x108, "M03|RESOURCE|KERNEL_STACK_BYTES|": 0x8000,
        "M03|RESOURCE|XSTATE_BYTES|": 0x400, "M03|RESOURCE|TRAP_FRAME_BYTES|": 0xb0,
        "M03|RESOURCE|TASK_COUNT|": 2,
    }
    lines.extend(f"{key}{value:016x}" for key, value in metrics.items())
    lines.extend("M03|TIMER|EOI|MASTER_PIC|PASS" for _ in range(3))
    return "\n".join(lines) + "\n"


class M03StandardValidatorTests(unittest.TestCase):
    def validate(self, transcript: str) -> dict:
        return verify_m03.validate(transcript, "standard", 33, False, SOURCE_SHA, IMAGE_SHA, IMAGE_SHA)

    def test_accepts_timer_preemption_before_first_start_marker(self) -> None:
        result = self.validate(valid_standard_transcript())
        self.assertTrue(result["pass"], result["reasons"])

    def test_early_preemption_does_not_substitute_for_post_start_preemption(self) -> None:
        transcript = valid_standard_transcript()
        after_a_start = transcript.index("M03|TASK|A|START\n") + len("M03|TASK|A|START\n")
        transcript = transcript[:after_a_start] + transcript[after_a_start:].replace("M03|PREEMPT|A_TO_B\n", "", 1)
        self.assertIn("task-a-not-preempted-after-start", self.validate(transcript)["reasons"])

    def test_rejects_unfair_runnable_wait(self) -> None:
        transcript = valid_standard_transcript().replace(
            "M03|SCHED|MAX_WAIT_A|0000000000000001", "M03|SCHED|MAX_WAIT_A|0000000000000002")
        self.assertIn("runnable-wait-bound-exceeded", self.validate(transcript)["reasons"])

    def test_rejects_missing_zero_blocked_service_evidence(self) -> None:
        transcript = valid_standard_transcript().replace("M03|EVENT|BLOCKED_ZERO_SERVICE|PASS\n", "")
        self.assertIn("missing-or-duplicate:M03|EVENT|BLOCKED_ZERO_SERVICE|PASS",
                      self.validate(transcript)["reasons"])

    def test_rejects_missing_block_or_wakeup_event(self) -> None:
        transcript = valid_standard_transcript().replace("M03|EVENT|BLOCK_TASK|0000000000000001\n", "")
        self.assertIn("event marker must occur exactly once: BLOCK_TASK (found 0)",
                      self.validate(transcript)["reasons"])
        transcript = valid_standard_transcript().replace(
            "M03|EVENT|BLOCK_TASK|0000000000000001\n",
            "M03|EVENT|BLOCK_TASK|0000000000000001\nM03|EVENT|BLOCK_TASK|0000000000000001\n")
        self.assertIn("event marker must occur exactly once: BLOCK_TASK (found 2)",
                      self.validate(transcript)["reasons"])
        transcript = valid_standard_transcript().replace("M03|EVENT|WAKE_TASK|0000000000000001\n", "")
        self.assertIn("event marker must occur exactly once: WAKE_TASK (found 0)",
                      self.validate(transcript)["reasons"])

    def test_rejects_missing_event_accounting(self) -> None:
        transcript = valid_standard_transcript().replace(
            "M03|EVENT|WAKES|0000000000000001", "M03|EVENT|WAKES|0000000000000000")
        self.assertIn("event-block-wake-count", self.validate(transcript)["reasons"])

    def test_rejects_missing_task_termination(self) -> None:
        transcript = valid_standard_transcript().replace("M03|TASK|B|FINISH|PASS\n", "")
        self.assertIn("missing-or-duplicate:M03|TASK|B|FINISH|PASS", self.validate(transcript)["reasons"])

    def test_rejects_task_resume_after_termination(self) -> None:
        transcript = valid_standard_transcript().replace(
            "M03|CLEANUP|B|RELEASED_PFN", "M03|RESUME|B\nM03|CLEANUP|B|RELEASED_PFN")
        self.assertIn("terminated-task-resumed:B", self.validate(transcript)["reasons"])

    def test_failure_evidence_is_serialized_as_incomplete_and_failed(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "m03-qemu-evidence.json"
            with mock.patch.object(verify_m03.subprocess, "check_output",
                                   return_value="pinned tool version\n"):
                verify_m03.write_evidence(output, "FAIL", [{"run": "standard-run-2"}],
                                          "QEMU emulator version 8.2.2", 3, 20.0)
            document = json.loads(output.read_text())
            self.assertEqual(document["result"], "FAIL")
            self.assertFalse(document["complete"])
            self.assertEqual(document["runs"], [{"run": "standard-run-2"}])


if __name__ == "__main__":
    unittest.main()
