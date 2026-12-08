import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts'))
from verify_gui22_desktop_lifecycle import execution_manifest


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
