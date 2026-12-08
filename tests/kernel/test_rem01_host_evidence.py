import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "kernel/scripts"))
from verify_m02 import host_test_outcome


class HostTestEvidence(unittest.TestCase):
    def test_attribution_and_missing_evidence(self):
        with tempfile.TemporaryDirectory() as temporary:
            evidence = Path(temporary)
            source = "1" * 40
            self.assertEqual(host_test_outcome(evidence, source)["result"], "NOT RUN")
            log = b"test result: ok. 3 passed; 0 failed; 0 ignored\n"
            (evidence / "m02-host-tests.json").write_text(json.dumps({
                "source_sha": source, "command": ["m02-host-tests.exe"], "exit_code": 0,
                "log_sha256": hashlib.sha256(log).hexdigest(),
            }))
            self.assertEqual(host_test_outcome(evidence, source)["result"], "UNVERIFIED")
            (evidence / "m02-host-tests.log").write_bytes(log)
            self.assertEqual(host_test_outcome(evidence, source)["result"], "PASS")
            self.assertEqual(host_test_outcome(evidence, "2" * 40)["result"], "UNVERIFIED")
