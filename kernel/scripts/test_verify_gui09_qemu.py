import unittest

from verify_gui09_qemu import require_waiting_stable
from verify_gui_qemu import start_menu_item_center


def snapshot(prefix: str, value: int) -> str:
    return f"GUI|DOS09|{prefix}|{value:016x}\n"


class InteractiveDosEvidenceTests(unittest.TestCase):
    def test_waiting_ticks_require_stable_guest_counters_and_no_unfocused_input(self):
        text = "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 14) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        text += "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 14) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        text += "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 14) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        self.assertEqual(require_waiting_stable(text), {"ticks": 3, "instructions": 14, "accepted_input": 0})

    def test_waiting_tick_detects_guest_progress(self):
        text = "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 14) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        text += "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 15) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        text += "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 16) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        with self.assertRaisesRegex(RuntimeError, "counters advanced"):
            require_waiting_stable(text)

    def test_waiting_tick_detects_unfocused_input_leak(self):
        text = ""
        for _ in range(3):
            text += "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 14) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 0)
        text += "GUI|DOS09|WAIT_TICK\n" + snapshot("INSTRUCTIONS", 14) + snapshot("AH01_CALLS", 1) + snapshot("ACCEPTED_INPUT", 1)
        with self.assertRaisesRegex(RuntimeError, "leaked"):
            require_waiting_stable(text)

    def test_console_and_vga_are_tenth_and_eleventh_menu_items(self):
        self.assertEqual(start_menu_item_center(720, 9), 596)
        self.assertEqual(start_menu_item_center(720, 10), 626)
        with self.assertRaises(ValueError):
            start_menu_item_center(720, 12)


if __name__ == "__main__":
    unittest.main()
