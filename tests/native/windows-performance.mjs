// Short local observation, not a substitute for the release-gate soak test.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
const pid = Number(process.env.SYSCTRL_PROCESS_ID || readFileSync('.tools/native-app.pid', 'utf8').trim());
if (!Number.isSafeInteger(pid) || pid <= 0) throw new Error('Set SYSCTRL_PROCESS_ID to the owned SysCtrl test process');
const command = `$rootPid=${pid}; $all=Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId; $ids=[System.Collections.Generic.HashSet[int]]::new(); [void]$ids.Add($rootPid); do { $added=$false; foreach($p in $all) { if($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $added=$true } } } while($added); $running=@(Get-Process -Id @($ids) -ErrorAction SilentlyContinue); $privateResident=(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -ErrorAction Stop | Where-Object { $ids.Contains([int]$_.IDProcess) } | Measure-Object WorkingSetPrivate -Sum).Sum; [PSCustomObject]@{cpu_seconds=($running|Measure-Object CPU -Sum).Sum; working_set_bytes=($running|Measure-Object WorkingSet64 -Sum).Sum; private_resident_bytes=$privateResident; private_bytes=($running|Measure-Object PrivateMemorySize64 -Sum).Sum; process_count=$running.Count; logical_cpus=[Environment]::ProcessorCount; at_ms=[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()} | ConvertTo-Json -Compress`;
const sample = () => JSON.parse(execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', command], { encoding: 'utf8', windowsHide: true }));
const readings = [sample()];
for (let n = 0; n < 10; n++) { await new Promise(resolve => setTimeout(resolve, 2000)); readings.push(sample()); }
const median = values => values.sort((a, b) => a - b)[Math.floor(values.length / 2)];
const report = {
  scope: 'Short idle foreground observation of SysCtrl and its child processes; includes WebView2. Shared pages can be counted more than once in summed working sets. Private bytes measure committed memory, not resident RAM.',
  sample_count: readings.length,
  duration_seconds: (readings.at(-1).at_ms - readings[0].at_ms) / 1000,
  median_cpu_percent_of_machine: median(readings.slice(1).map((reading, n) => Math.max(0, reading.cpu_seconds - readings[n].cpu_seconds) / ((reading.at_ms - readings[n].at_ms) / 1000) / reading.logical_cpus * 100)),
  median_working_set_mb: median(readings.map(reading => reading.working_set_bytes / 1048576)),
  median_private_commit_mb: median(readings.map(reading => reading.private_bytes / 1048576)),
  median_private_resident_mb: median(readings.map(reading => reading.private_resident_bytes / 1048576)),
  process_count: readings.at(-1).process_count,
};
writeFileSync('.tools/windows-performance.json', JSON.stringify(report, null, 2) + '\n');
console.log(JSON.stringify(report, null, 2));
