"""Exercise resume refusal before QEMU launch; never open a physical disk."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent


@unittest.skipUnless(os.name == 'nt', 'Windows PowerShell boundary checks')
class ResumeGuards(unittest.TestCase):
    def setUp(self):
        (ROOT / '.tools').mkdir(exist_ok=True)
        self.tmp = tempfile.TemporaryDirectory(prefix='resume-guard-', dir=ROOT / '.tools')
        self.directory = Path(self.tmp.name)
        self.record = {
            'EvaluationLicenseAccepted': True,
            'VmName': 'SysCtrlWindowsBootLab-' + 'a' * 32,
            'MemoryMiB': 4096,
            'Pid': 2147483647,
            'QmpPort': 4456,
            'Source': str(self.directory / 'source'),
            'Target': str(self.directory / 'windows.qcow2'),
            'Journal': str(self.directory / 'journal.qcow2'),
            'Vars': str(self.directory / 'uefi-vars.fd'),
            'ToolsIso': str(self.directory / 'tools.iso'),
        }
        self.source = self.directory / 'source'
        self.source.mkdir()
        (self.source / 'vm.json').write_text(json.dumps({
            'EvaluationLicenseAccepted': True,
            'VmName': 'SysCtrlWindowsLab-' + 'b' * 32,
            'Pid': 2147483646,
            'Target': str(self.source / 'windows.qcow2'),
            'Journal': str(self.source / 'journal.qcow2'),
            'Vars': str(self.source / 'uefi-vars.fd'),
        }))

    def tearDown(self):
        # tempfile owns this unique, fixed child of workspace .tools.
        self.tmp.cleanup()

    def reject(self, message):
        (self.directory / 'vm.json').write_text(json.dumps(self.record))
        before = sorted(str(p) for p in self.directory.rglob('*'))
        result = subprocess.run([
            'powershell', '-NoProfile', '-File', str(ROOT / 'scripts/resume-installed-windows-lab.ps1'),
            '-Directory', str(self.directory), '-ValidateOnly',
        ], capture_output=True, text=True, timeout=20)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(message, result.stderr)
        self.assertEqual(before, sorted(str(p) for p in self.directory.rglob('*')))

    def test_refuses_unaccepted_or_string_consent(self):
        for consent in [False, 'true']:
            with self.subTest(consent=consent):
                self.record['EvaluationLicenseAccepted'] = consent
                self.reject('authorized 4 GiB')

    def test_refuses_unowned_vm_and_memory(self):
        self.record['VmName'] = 'other-vm'
        self.reject('authorized 4 GiB')
        self.record['VmName'] = 'SysCtrlWindowsBootLab-' + 'a' * 32
        self.record['MemoryMiB'] = 16384
        self.reject('authorized 4 GiB')

    def test_refuses_live_or_invalid_process(self):
        self.record['Pid'] = os.getpid()
        self.reject('process is still present')
        self.record['Pid'] = '123'
        self.reject('Invalid recorded process identity')

    def test_refuses_invalid_qmp_endpoint(self):
        self.record['QmpPort'] = 80
        self.reject('Invalid local QMP port')

    def test_refuses_accelerator_options_in_record(self):
        self.record['Accelerator'] = 'whpx,ssd=off'
        self.reject('Unsupported recorded VM accelerator')

    def test_refuses_cpu_options_in_record(self):
        self.record['Cpu'] = 'Nehalem,host-phys-bits=on'
        self.reject('Unsupported recorded VM CPU')

    def test_refuses_outside_or_qemu_option_paths(self):
        self.record['Target'] = str(ROOT / 'outside.qcow2')
        self.reject('inside workspace .tools')
        self.record['Target'] = str(self.directory / 'windows.qcow2,readonly=off')
        self.reject('Invalid local lab path')

    def test_refuses_changed_overlay_coordinates(self):
        self.record['Target'] = str(self.source / 'windows.qcow2')
        self.reject('Recorded image paths do not match')

    def test_refuses_missing_images_without_creating_them(self):
        self.reject('Required regular lab file missing')


if __name__ == '__main__':
    unittest.main()
