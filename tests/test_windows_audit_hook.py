"""Audit automation stays opt-in and stops before storage access on bad input."""
import os
from pathlib import Path
import subprocess
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent


class AuditConfiguration(unittest.TestCase):
    def test_default_fixture_has_no_automatic_commands(self):
        ns = {'u': 'urn:schemas-microsoft-com:unattend'}
        manual = ET.parse(ROOT / 'tests/recovery/audit-unattend.xml')
        automatic = ET.parse(ROOT / 'tests/recovery/audit-roundtrip-unattend.xml')
        self.assertEqual(manual.findall('.//u:RunSynchronousCommand', ns), [])
        commands = automatic.findall('.//u:RunSynchronousCommand', ns)
        self.assertEqual(len(commands), 1)
        self.assertEqual(commands[0].find('u:WillReboot', ns).text, 'OnRequest')
        self.assertIn('%SystemDrive%\\SysCtrlLab\\audit-roundtrip.ps1 -ConfirmDisposableFixture', commands[0].find('u:Path', ns).text)
        self.assertEqual(automatic.findall('.//u:Credentials', ns), [])
        self.assertEqual(automatic.findall('.//u:AutoLogon', ns), [])


@unittest.skipUnless(os.name == 'nt', 'Windows PowerShell boundary checks')
class AuditGuards(unittest.TestCase):
    def test_automation_without_confirmation_is_a_failure_not_a_reboot(self):
        result = subprocess.run([
            'powershell', '-NoProfile', '-File', str(ROOT / 'tests/recovery/audit-roundtrip.ps1'),
        ], capture_output=True, text=True, timeout=20)
        self.assertEqual(result.returncode, 3)
        self.assertIn('explicit ConfirmDisposableFixture', result.stderr)

    def test_verify_cannot_use_deferred_preparation(self):
        result = subprocess.run([
            'powershell', '-NoProfile', '-File', str(ROOT / 'tests/recovery/windows-roundtrip.ps1'),
            '-Verify', '-ConfirmDisposableFixture', '-DeferRestart',
        ], capture_output=True, text=True, timeout=20)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('DeferRestart applies only to preparation', result.stderr)


if __name__ == '__main__':
    unittest.main()
