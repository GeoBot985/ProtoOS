import unittest

from gui21_evidence import validate_call_sequence


def h(value: int) -> str:
    return f"{value:016x}"


def transcript() -> str:
    lines = []
    for number, function, ax, cf in ((1, 0x30, 0x1606, 0), (2, 0x3d, 5, 0), (3, 0x3f, 2, 0)):
        lines += [f"GUI21|CALL|NUMBER|{h(number)}", f"GUI21|CALL|AH|{h(function)}",
                  f"GUI21|CALL|AX-OUT|{h(ax)}", f"GUI21|CALL|CF-OUT|{h(cf)}"]
    return "\n".join(lines) + "\n"


class Gui21CallEvidenceTests(unittest.TestCase):
    def test_exact_order_and_results_are_accepted(self) -> None:
        self.assertEqual(validate_call_sequence(transcript(), [0x30, 0x3d, 0x3f], [0x1606, 5, 2], [0, 0, 0]), [])

    def test_rejects_reordered_or_duplicated_calls(self) -> None:
        text = transcript().replace(f"GUI21|CALL|AH|{h(0x3d)}", f"GUI21|CALL|AH|{h(0x3f)}", 1)
        self.assertTrue(validate_call_sequence(text, [0x30, 0x3d, 0x3f], [0x1606, 5, 2], [0, 0, 0]))
        self.assertTrue(validate_call_sequence(transcript() + transcript(),
                                               [0x30, 0x3d, 0x3f], [0x1606, 5, 2], [0, 0, 0]))

    def test_rejects_corrupted_ax_or_carry(self) -> None:
        for corrupted in (transcript().replace(f"GUI21|CALL|AX-OUT|{h(5)}", f"GUI21|CALL|AX-OUT|{h(6)}", 1),
                          transcript().replace(f"GUI21|CALL|CF-OUT|{h(0)}", f"GUI21|CALL|CF-OUT|{h(1)}", 1)):
            self.assertTrue(validate_call_sequence(corrupted, [0x30, 0x3d, 0x3f], [0x1606, 5, 2], [0, 0, 0]))


if __name__ == "__main__":
    unittest.main()
