import importlib.util
from pathlib import Path
import sys
import unittest


BUILD = Path(__file__).parents[2] / "kernel/scripts/build.py"
sys.path.insert(0, str(BUILD.parent))
SPEC = importlib.util.spec_from_file_location("protoos_build", BUILD)
build = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build)


class BuildFeatureSelectionTests(unittest.TestCase):
    def test_gui22_modes_do_not_enable_test_features_by_default(self):
        self.assertEqual(build.selected_features("gui22"), ["kernel/gui22"])
        self.assertEqual(build.selected_features("gui22-desktop"), ["kernel/gui22-desktop"])

    def test_gui22_test_features_require_explicit_opt_in(self):
        self.assertEqual(build.selected_features("gui22", gui22_test=True),
                         ["kernel/gui22", "kernel/gui22-test"])
        self.assertEqual(build.selected_features("gui22-desktop", gui22_test=True),
                         ["kernel/gui22-desktop", "kernel/gui22-test"])
        self.assertEqual(build.selected_features("gui22", gui22_test=True,
                                                 gui22_test_yield_count=100),
                         ["kernel/gui22", "kernel/gui22-test-yield-100"])

    def test_yield_override_cannot_implicitly_enable_test_features(self):
        with self.assertRaisesRegex(ValueError, "explicit --gui22-test"):
            build.selected_features("gui22", gui22_test_yield_count=100)
        with self.assertRaisesRegex(ValueError, "requires --mode gui22"):
            build.selected_features("gui21", gui22_test=True)


if __name__ == "__main__":
    unittest.main()
