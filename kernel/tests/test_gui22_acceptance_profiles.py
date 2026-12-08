import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'kernel/scripts'))
from verify_gui22_qemu import sha256, validate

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
            with self.assertRaisesRegex(ValueError, "exactly one"):
                validate(Path(temp), SHA, 'desktop')

    def test_renamed_desktop_and_missing_serial(self):
        with tempfile.TemporaryDirectory() as temp:
            evidence = Path(temp)
            original = "gui22h-final-cycle20-r7"
            label = "candidate-desktop"
            report = json.loads((SOURCE / f"{original}.validation.json").read_text())
            (evidence / "fixtures").mkdir()
            shutil.copy2(SOURCE / report["boot_image"]["path"], evidence)
            shutil.copy2(SOURCE / "fixtures" / report["fixture"]["path"], evidence / "fixtures")
            (evidence / f"{label}.validation.json").write_text(json.dumps(report))
            serial = evidence / f"{label}.serial.log"
            shutil.copy2(SOURCE / f"{original}.serial.log", serial)
            self.assertEqual(validate(evidence, SHA, "desktop")["profile_result"], "PASS")
            serial.unlink()
            with self.assertRaises(FileNotFoundError):
                validate(evidence, SHA, "desktop")

    def test_fat_image_and_manifest_mutations(self):
        with tempfile.TemporaryDirectory() as temp:
            evidence = Path(temp) / "direct"
            shutil.copytree(SOURCE / "official-gui22", evidence)
            summary_path = evidence / "summary.json"
            summary = json.loads(summary_path.read_text())
            records = {}
            for kind, filename in (("image", "test-fat.img"), ("manifest", "test-fat.json")):
                path = evidence / filename
                path.write_bytes(kind.encode())
                records[kind] = {"path": filename, "bytes": path.stat().st_size, "sha256": sha256(path)}
            summary["fixture_volume"] = records
            summary_path.write_text(json.dumps(summary))
            self.assertEqual(validate(evidence, SHA, "direct")["fat_artifacts"], "PASS")
            for kind, record in records.items():
                with self.subTest(kind=kind):
                    path = evidence / record["path"]
                    path.write_bytes(b"x" * record["bytes"])
                    with self.assertRaisesRegex(ValueError, f"FAT {kind} mismatch"):
                        validate(evidence, SHA, "direct")
                    path.write_bytes(kind.encode())

if __name__ == '__main__':
    unittest.main()
