import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / 'tests/kernel'
sys.path.insert(0, str(SCRIPTS))
from verify_gui22_desktop_lifecycle import execution_manifest, has_gui22_test_feature


class EntryPointTests(unittest.TestCase):
    def test_desktop_acceptance_requires_explicit_test_build_feature(self):
        self.assertTrue(has_gui22_test_feature({'effective_build_features': ['kernel/gui22-test']}))
        self.assertTrue(has_gui22_test_feature({'effective_build_features': ['kernel/gui22-test-yield-100']}))
        self.assertFalse(has_gui22_test_feature({'effective_build_features': ['kernel/gui22-desktop']}))
        self.assertFalse(has_gui22_test_feature({'mode': 'gui22-desktop'}))

    def test_cli_accepts_and_rejects_corrupted_artifacts(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            image, fixture, serial, validator = [root / n for n in ('image', 'fixture', 'serial', 'validator')]
            for path in (image, fixture, serial, validator):
                path.write_bytes(path.name.encode())
            build = {'source_sha': 'a' * 40, 'source_tree': 'b' * 40, 'mode': 'gui22-desktop',
                     'production_source_clean': True, 'artifact_sha256': hashlib.sha256(b'image').hexdigest()}
            manifest = root / 'manifest.json'
            manifest.write_text(json.dumps(execution_manifest(build, image, fixture, ['qemu'], {'serial': serial}, validator, 0)))
            command = [sys.executable, str(SCRIPTS / 'verify_gui22_provenance.py'), str(manifest),
                       '--source-sha', 'a' * 40, '--source-tree', 'b' * 40]
            self.assertEqual(subprocess.run(command, capture_output=True).returncode, 0)
            for path in (image, fixture, serial, validator):
                old = path.read_bytes()
                path.write_bytes(b'corrupt')
                self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0, path.name)
                path.write_bytes(old)

    def test_real_entrypoints_reject_dirty_tracked_inputs(self):
        with tempfile.TemporaryDirectory() as temp:
            repo = Path(temp)
            shutil.copytree(SCRIPTS, repo / 'tests/kernel', ignore=shutil.ignore_patterns('__pycache__'))
            shutil.copytree(ROOT / 'tools/kernel', repo / 'tools/kernel', ignore=shutil.ignore_patterns('__pycache__'))
            fixture = repo / 'docs' / 'fixture.le'
            fixture.parent.mkdir(parents=True)
            fixture.write_bytes(b'fixture')
            def git(*args):
                return subprocess.run(['git', *args], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()
            git('init', '-q')
            git('config', 'user.email', 'test@example.invalid')
            git('config', 'user.name', 'test')
            git('add', '.')
            git('commit', '-qm', 'fixture')
            env = os.environ.copy()
            env['PROTOOS_M01_SOURCE_SHA'] = git('rev-parse', 'HEAD')
            for input_file in (repo / 'tools/kernel/build.py', fixture):
                original = input_file.read_bytes()
                try:
                    input_file.write_bytes(original + b'\n')
                    for script, arguments in [('build.py', ['--mode', 'gui22-desktop']),
                                              ('verify_gui22_desktop_lifecycle.py', ['--fixture', str(fixture)])]:
                        run = subprocess.run([sys.executable, str(repo / ('tools/kernel' if script == 'build.py' else 'tests/kernel') / script), *arguments],
                                             cwd=repo, env=env, capture_output=True, text=True, timeout=15)
                        self.assertNotEqual(run.returncode, 0, script)
                        self.assertIn('tracked production source is modified', run.stdout + run.stderr)
                finally:
                    input_file.write_bytes(original)
            self.assertEqual(git('status', '--porcelain', '--untracked-files=no'), '')


if __name__ == '__main__':
    unittest.main()
