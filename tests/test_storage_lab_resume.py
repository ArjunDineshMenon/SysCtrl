"""Storage-fixture refusal checks; no VM or disk operation is launched."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
import sys

ROOT = Path(__file__).resolve().parent.parent


@unittest.skipUnless(os.name == 'nt', 'Windows PowerShell boundary checks')
class StorageResumeGuards(unittest.TestCase):
    def setUp(self):
        (ROOT / '.tools').mkdir(exist_ok=True)
        self.tmp = tempfile.TemporaryDirectory(prefix='storage-resume-guard-', dir=ROOT / '.tools')
        self.directory = Path(self.tmp.name)
        self.record = {
            'StorageLab': True,
            'VmName': 'SysCtrlLab-' + 'a' * 32,
            'Pid': 2147483647,
            'QmpPort': 4458,
            'Cpu': 'Nehalem',
            'MemoryMiB': 4096,
            'DataLogicalSector': 4096,
            'IsoSha256': 'a' * 64,
            'Disk': str(self.directory / 'scratch.qcow2'),
            'DataDisk': str(self.directory / 'data.qcow2'),
            'Vars': str(self.directory / 'uefi-vars.fd'),
            'Iso': str(self.directory / 'fixture.iso'),
        }

    def tearDown(self):
        self.tmp.cleanup()

    def reject(self, reason):
        (self.directory / 'vm.json').write_text(json.dumps(self.record))
        before = sorted(str(p) for p in self.directory.rglob('*'))
        result = subprocess.run([
            'powershell', '-NoProfile', '-File', str(ROOT / 'scripts/resume-storage-lab.ps1'),
            '-Directory', str(self.directory), '-ValidateOnly',
        ], capture_output=True, text=True, timeout=20)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(reason, result.stderr)
        self.assertEqual(before, sorted(str(p) for p in self.directory.rglob('*')))

    def test_refuses_unowned_or_live_vm(self):
        self.record['StorageLab'] = False
        self.reject('owned disposable storage lab')
        self.record['StorageLab'] = True
        self.record['Pid'] = os.getpid()
        self.reject('storage VM is still present')

    def test_refuses_configuration_and_device_path_injection(self):
        self.record['Cpu'] = 'max,host-phys-bits=on'
        self.reject('Unsupported storage VM configuration')
        self.record['Cpu'] = 'Nehalem'
        self.record['DataDisk'] = r'\\.\PhysicalDrive0'
        self.reject('inside workspace .tools')

    def test_refuses_unpinned_iso(self):
        self.record['IsoSha256'] = 'missing'
        self.reject('pinned recovery ISO hash')

    def test_refuses_changed_disk_coordinates(self):
        self.record['DataDisk'] = str(self.directory / 'different.qcow2')
        self.reject('escaped their owned VM directory')

    def test_refuses_missing_images_without_creating_them(self):
        self.reject('Required regular lab file missing')

    def test_power_cut_refuses_to_terminate_an_unrelated_live_process(self):
        self.record['Pid'] = os.getpid()
        (self.directory / 'vm.json').write_text(json.dumps(self.record))
        result = subprocess.run([
            'powershell', '-NoProfile', '-File', str(ROOT / 'scripts/cut-storage-lab-power.ps1'),
            '-Directory', str(self.directory), '-Python', sys.executable,
            '-ObservedCheckpoint', 'READY_FOR_VM_POWER_CUT',
        ], capture_output=True, text=True, timeout=20)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('not the owned QEMU executable', result.stderr)
        self.assertFalse((self.directory / 'power-cut-request.json').exists())
        # Reaching this assertion also proves this Python process survived.


if __name__ == '__main__':
    unittest.main()
