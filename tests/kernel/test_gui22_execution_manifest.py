import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'kernel/scripts'))
from verify_gui22_desktop_lifecycle import execution_manifest, validate_execution_manifest


class ExecutionManifestTests(unittest.TestCase):
    def test_records_build_command_and_file_hashes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            image, fixture, serial, validator = [root / name for name in ('image', 'fixture', 'serial', 'validator')]
            for path in (image, fixture, serial, validator):
                path.write_bytes(path.name.encode())
            build = {'source_sha': 'a' * 40, 'source_tree': 'b' * 40, 'mode': 'gui22-desktop'}
            result = execution_manifest(build, image, fixture, ['qemu', '-drive', str(image)],
                                        {'serial': serial, 'validation': root / 'missing'}, validator, 0)
            self.assertEqual(result['build'], build)
            self.assertEqual(result['image']['sha256'], hashlib.sha256(b'image').hexdigest())
            self.assertEqual(result['fixture']['sha256'], hashlib.sha256(b'fixture').hexdigest())
            self.assertEqual(result['outputs']['serial']['sha256'], hashlib.sha256(b'serial').hexdigest())
            self.assertEqual(result['outputs']['validation']['status'], 'NOT RUN')
            self.assertEqual(result['qemu_command'][0], 'qemu')
            self.assertEqual(result['qemu_exit_code'], 0)
            self.assertEqual(result['validator']['sha256'], hashlib.sha256(b'validator').hexdigest())

    def test_offline_rejects_wrong_source_mode_and_modified_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            image, fixture, validator = [root / n for n in ('image', 'fixture', 'validator')]
            for item in (image, fixture, validator):
                item.write_bytes(item.name.encode())
            build = {'source_sha': 'a' * 40, 'source_tree': 'b' * 40,
                     'mode': 'gui22-desktop', 'production_source_clean': True,
                     'artifact_sha256': hashlib.sha256(b'image').hexdigest()}
            m = execution_manifest(build, image, fixture, ['qemu'], {}, validator, 0)
            validate_execution_manifest(m, 'a' * 40, 'b' * 40)
            with self.assertRaises(ValueError):
                validate_execution_manifest(m, 'c' * 40, 'b' * 40)
            with self.assertRaises(ValueError):
                validate_execution_manifest(m, 'a' * 40, 'b' * 40, 'gui22')
            fixture.write_bytes(b'changed')
            with self.assertRaises(ValueError):
                validate_execution_manifest(m, 'a' * 40, 'b' * 40)
            fixture.write_bytes(b'fixture')
            m['build']['artifact_sha256'] = '0' * 64
            with self.assertRaises(ValueError):
                validate_execution_manifest(m, 'a' * 40, 'b' * 40)

    def test_mutation_changes_recorded_hash(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'image'
            path.write_bytes(b'one')
            first = execution_manifest({}, path, path, [], {}, path, None)
            path.write_bytes(b'two')
            second = execution_manifest({}, path, path, [], {}, path, None)
            self.assertNotEqual(first['image']['sha256'], second['image']['sha256'])


if __name__ == '__main__':
    unittest.main()
