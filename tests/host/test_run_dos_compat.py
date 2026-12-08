import unittest

from run_dos_compat import cleanup_is_reported


class HostRunnerCleanupReportTests(unittest.TestCase):
    def test_reports_local_reset_without_claiming_shared_workspace_release(self):
        result = {
            "local_machine_reset": True,
            "shared_workspace_release": "UNAVAILABLE_HOST_LOCAL_MACHINE",
        }
        self.assertTrue(cleanup_is_reported(result))
        self.assertFalse(cleanup_is_reported({**result, "workspace_released": True}))

    def test_rejects_missing_local_reset_or_ambiguous_shared_release(self):
        self.assertFalse(cleanup_is_reported({
            "local_machine_reset": False,
            "shared_workspace_release": "UNAVAILABLE_HOST_LOCAL_MACHINE",
        }))
        self.assertFalse(cleanup_is_reported({
            "local_machine_reset": True,
            "shared_workspace_release": "RELEASED",
        }))


if __name__ == "__main__":
    unittest.main()
