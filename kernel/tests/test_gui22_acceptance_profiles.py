import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'kernel/scripts'))
from verify_gui22_qemu import validate

SOURCE = ROOT / 'docs/gui/evidence/gui-22/acceptance/gui22l-h-final'
SHA = '97b87e902cf41bb68ebfb6a37583fd84b5173380'

class AcceptanceProfiles(unittest.TestCase):
    def test_direct_and_preemption_profiles(self):
        with tempfile.TemporaryDirectory() as temp:
            evidence = Path(temp) / 'direct'
            shutil.copytree(SOURCE / 'official-gui22', evidence)
            path = evidence / 'summary.json'
            original = json.loads(path.read_text())
            self.assertEqual(validate(evidence, SHA, 'preemption')['profile_result'], 'PASS')
            for missing in ('preempt-kernel-termination', 'preempt-fault-containment'):
                mutated = json.loads(json.dumps(original))
                del mutated['runs'][missing]
                path.write_text(json.dumps(mutated))
                with self.assertRaises(ValueError):
                    validate(evidence, SHA, 'preemption')
            direct = json.loads(json.dumps(original))
            for name in ('preempt-kernel-termination', 'preempt-fault-containment'):
                del direct['runs'][name]
            path.write_text(json.dumps(direct))
            result = validate(evidence, SHA, 'direct')
            self.assertEqual(result['profile_result'], 'PASS')
            self.assertEqual(sum(row['result'] == 'NOT RUN' for row in result['specimens']), 2)

    def test_desktop_missing_evidence_fails(self):
        with tempfile.TemporaryDirectory() as temp:
            with self.assertRaises(OSError):
                validate(Path(temp), SHA, 'desktop')

if __name__ == '__main__':
    unittest.main()
