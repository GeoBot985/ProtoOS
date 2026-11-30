import unittest

from verify_gui08_qemu import require_execution_record
from verify_gui_qemu import start_menu_item_center


def execution_transcript() -> str:
    return "".join(
        f"{prefix}{value:016x}\n"
        for prefix, value in (
            ("GUI|APP|OPENED|", 0x100),
            ("GUI|DOS|COM_BYTES|", 53),
            ("GUI|DOS|FIXTURE_LOADED|", 1),
            ("GUI|DOS|INSTRUCTIONS|", 9),
            ("GUI|DOS|AH09_CALLS|", 1),
            ("GUI|DOS|AH4C_CALLS|", 1),
            ("GUI|DOS|OUTPUT_BYTES|", 24),
            ("GUI|DOS|EXIT_CODE|", 42),
            ("GUI|DOS|WORKSPACES_ACTIVE|", 0),
            ("GUI|DOS|INPUT_DROPS_DURING_RUN|", 0),
            ("GUI|DOS|EVENT_ELAPSED_TSC_TICKS|", 12_345),
        )
    ) + "GUI|DOS|EXECUTION|PASS\n"


class DosExecutionEvidenceTests(unittest.TestCase):
    def test_actual_interpreter_markers_pass(self):
        result = require_execution_record(execution_transcript(), 1, 0x100)
        self.assertEqual(result["instructions"], 9)
        self.assertEqual(result["exit_code"], 42)

    def test_window_open_alone_is_not_dos_execution_evidence(self):
        with self.assertRaisesRegex(RuntimeError, "DOS execution evidence"):
            require_execution_record("GUI|APP|OPENED|0000000000000100\n", 1, 0x100)

    def test_wrong_instruction_count_fails_even_with_pass_marker(self):
        text = execution_transcript().replace("INSTRUCTIONS|0000000000000009", "INSTRUCTIONS|0000000000000008")
        with self.assertRaisesRegex(RuntimeError, "INSTRUCTIONS"):
            require_execution_record(text, 1, 0x100)

    def test_non_dos_window_open_does_not_shift_execution_ownership(self):
        text = execution_transcript() + "GUI|APP|OPENED|0000000000000002\n"
        second = execution_transcript().replace("0000000000000100", "0000000000000102")
        text += second.replace("GUI|DOS|EXECUTION|PASS\n", "")
        text += "GUI|DOS|EXECUTION|PASS\n"
        result = require_execution_record(text, 2, 0x102)
        self.assertEqual(result["exit_code"], 42)

    def test_dos_hello_is_the_ninth_start_menu_item(self):
        self.assertEqual(start_menu_item_center(720, 8), 656)
        with self.assertRaises(ValueError):
            start_menu_item_center(720, 9)


if __name__ == "__main__":
    unittest.main()
