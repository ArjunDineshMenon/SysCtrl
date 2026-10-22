"""One-shot VM handoff preflights must not launch a VM on rejected input."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent


@unittest.skipUnless(os.name == 'nt', 'Windows PowerShell boundary checks')
class QueueGuards(unittest.TestCase):
    def test_refuses_missing_license_unowned_pid_and_existing_output(self):
        (ROOT / '.tools').mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / '.tools', prefix='queue-guard-') as directory:
            source = Path(directory)
            output = source.with_name(source.name + '-first-boot')
            iso = source / 'tools.iso'
            iso.write_bytes(b'test-only')
            record = dict(EvaluationLicenseAccepted=False, VmName='SysCtrlWindowsLab-' + 'a' * 32, Pid=os.getpid(), QmpPort=4456)
            command = ['powershell', '-NoProfile', '-File', str(ROOT / 'scripts/queue-installed-windows-lab.ps1'), '-Source', str(source), '-Output', str(output), '-ToolsIso', str(iso), '-ValidateOnly']
            for accepted, reason in ((False, 'authorized disposable evaluation'), (True, 'not the owned QEMU')):
                record['EvaluationLicenseAccepted'] = accepted
                (source / 'vm.json').write_text(json.dumps(record))
                result = subprocess.run(command, capture_output=True, text=True, timeout=20)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(reason, result.stderr)
                self.assertFalse((source / 'first-boot-queue.json').exists())
                self.assertFalse(output.exists())
            # A pre-existing output is refused before reading any VM record.
            result = subprocess.run(command[:command.index('-Output') + 1] + [str(source)] + command[command.index('-ToolsIso'):], capture_output=True, text=True, timeout=20)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('fresh directory', result.stderr)


if __name__ == '__main__':
    unittest.main()
