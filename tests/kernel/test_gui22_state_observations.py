import unittest

from gui22_state_observations import validate_state_test_observations


def sample() -> str:
    rows = []
    for context in (0, 1):
        for key, value in (("CONTEXT", context), ("CW", 0x037F), ("FSW", 0), ("FTW", 0),
                           ("MXCSR", 0x1F80), ("DIRECT-CW", 0x037F), ("DIRECT-MXCSR", 0x1F80),
                           ("XMM0-QWORD", 0), ("XMM0-QWORD", 0),
                           ("XMM1-QWORD", 0), ("XMM1-QWORD", 0)):
            rows.append(f"GUI22|STATE-TEST|INITIAL|{key}|{value:016x}")
    for context in (0, 1):
        for key, value in (("CONTEXT", context), ("CHECKS", 8), ("FAILURES", 0),
                           ("CW", 0x077F), ("MXCSR", 0x3F80)):
            rows.append(f"GUI22|STATE-TEST|KERNEL-RETURN|{key}|{value:016x}")
    return "\n".join(rows)


class StateObservationTests(unittest.TestCase):
    def test_accepts_sanitized_guest_and_kernel_state(self):
        report = validate_state_test_observations(sample())
        self.assertEqual(report["kernel_return_state"]["1"]["checks"], 8)

    def test_rejects_unsanitized_initial_state(self):
        text = sample().replace("INITIAL|CW|000000000000037f", "INITIAL|CW|000000000000027f", 1)
        with self.assertRaisesRegex(ValueError, "non-sanitized"):
            validate_state_test_observations(text)

    def test_rejects_kernel_state_corruption(self):
        text = sample().replace("KERNEL-RETURN|MXCSR|0000000000003f80",
                                "KERNEL-RETURN|MXCSR|0000000000001f80", 1)
        with self.assertRaisesRegex(ValueError, "sentinel"):
            validate_state_test_observations(text)


if __name__ == "__main__":
    unittest.main()
