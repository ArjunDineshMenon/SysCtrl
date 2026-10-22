"""Exercise only the pure baseline decoder, without executing the storage fixture."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent


@unittest.skipUnless(os.name == 'nt', 'Windows PowerShell serialization regression')
class StreamBaselineTests(unittest.TestCase):
    def test_extended_strings_survive_a_saved_baseline_and_legacy_input_is_checked(self):
        with tempfile.TemporaryDirectory() as directory:
            script = Path(directory) / 'baseline.ps1'
            text = Path(directory) / 'stream.txt'
            text.write_text('SysCtrl NTFS alternate stream', encoding='utf-8')
            script.write_text(r'''
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
$taskTokens=$null;$taskErrors=$null
$taskAst=[Management.Automation.Language.Parser]::ParseFile($args[0],[ref]$taskTokens,[ref]$taskErrors)
if($taskErrors.Count){throw 'The fixture did not parse'}
$taskFunction=$taskAst.Find({param($node) $node-is [Management.Automation.Language.FunctionDefinitionAst]-and $node.Name-ceq 'Read-FixtureStreamBaseline'},$true)
if($null-eq $taskFunction){throw 'Pure baseline decoder missing'}
# Load only that function definition, never the disk/worker setup statements.
. ([ScriptBlock]::Create($taskFunction.Extent.Text))
$raw=Get-Content -LiteralPath $args[1] -Raw
$legacy=@{stream=$raw}|ConvertTo-Json|ConvertFrom-Json
if($legacy.stream-is [string]){throw 'This test must reproduce the Windows PowerShell extended-string representation'}
if((Read-FixtureStreamBaseline $legacy.stream)-cne 'SysCtrl NTFS alternate stream'){throw 'Legacy content changed'}
$plain=@{stream=[string](Read-FixtureStreamBaseline $raw)}|ConvertTo-Json|ConvertFrom-Json
if($plain.stream-isnot [string]-or $plain.stream-cne 'SysCtrl NTFS alternate stream'){throw 'New baselines must persist plain string content'}
foreach($bad in @($null,42,([pscustomobject]@{PSPath='T:\sentinel.bin'}),([pscustomobject]@{value=42}))){
    $rejected=$false
    try{$null=Read-FixtureStreamBaseline $bad}catch{$rejected=$true}
    if(-not $rejected){throw 'Malformed baseline was accepted'}
}
Write-Output 'BASELINE_ROUNDTRIP_VERIFIED'
''', encoding='utf-8')
            result = subprocess.run([
                'powershell', '-NoProfile', '-File', str(script),
                str(ROOT / 'tests/recovery/storage.ps1'), str(text),
            ], capture_output=True, text=True, timeout=20)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('BASELINE_ROUNDTRIP_VERIFIED', result.stdout)


if __name__ == '__main__':
    unittest.main()
