param([string]$Iso='.tools/windows-deploy-media/recovery-probe.iso',[string]$EvaluationIso='.tools/recovery-downloads/windows11-enterprise-eval.iso',[string]$Output='.tools/windows-disk-lab',[int]$QmpPort=4456,[switch]$AcceptEvaluationLicense)
$ErrorActionPreference='Stop';Set-StrictMode -Version 3.0
if(-not $AcceptEvaluationLicense){throw 'Windows evaluation installation requires explicit acceptance of Microsoft evaluation licence terms. Image selection alone is not acceptance.'}
$workspaceTask=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
function Inside-Tools([string]$relative){$path=[IO.Path]::GetFullPath((Join-Path $workspaceTask $relative));if(-not $path.StartsWith($workspaceTask+'\.tools\',[StringComparison]::OrdinalIgnoreCase)-or $path.Contains(',')){throw 'Lab images must remain regular files inside workspace .tools'};return $path}
$isoPath=Inside-Tools $Iso;$evalPath=Inside-Tools $EvaluationIso;$outputPath=Inside-Tools $Output
foreach($file in @($isoPath,$evalPath)){if(-not(Test-Path -LiteralPath $file -PathType Leaf)-or (Get-Item -LiteralPath $file).Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Lab boot media missing or reparse point'}}
if(Test-Path -LiteralPath $outputPath){throw 'Use a fresh disposable Windows lab directory'}
if($QmpPort-lt 1024-or $QmpPort-gt 65535){throw 'Invalid QMP port'}
$osTask=Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
if([double]$osTask.FreePhysicalMemory/1024-lt 1024-or [double]$osTask.FreeVirtualMemory/1024-lt 5120){throw 'The 4 GiB Windows guest requires at least 1 GiB initially free physical memory and 5 GiB available virtual memory including host headroom'}
$driveTask=[IO.DriveInfo]::new([IO.Path]::GetPathRoot($workspaceTask))
if($driveTask.AvailableFreeSpace-lt 32GB){throw 'Preserve at least 32 GiB of free workspace storage before deploying the disposable Windows image'}
if((Get-FileHash -LiteralPath $evalPath -Algorithm SHA256).Hash-ne 'A61ADEAB895EF5A4DB436E0A7011C92A2FF17BB0357F58B13BBC4062E535E7B9'){throw 'Microsoft evaluation ISO checksum differs from the selected verified media'}
$qemuRoot=$workspaceTask+'\.tools\qemu';New-Item -ItemType Directory -Path $outputPath|Out-Null
$target=$outputPath+'\windows.qcow2';$journal=$outputPath+'\journal.qcow2';$vars=$outputPath+'\uefi-vars.fd'
& ($qemuRoot+'\qemu-img.exe') create -f qcow2 $target 64G;if($LASTEXITCODE-ne 0){throw 'Windows virtual disk creation failed'}
& ($qemuRoot+'\qemu-img.exe') create -f qcow2 $journal 8G;if($LASTEXITCODE-ne 0){throw 'Journal virtual disk creation failed'}
Copy-Item -LiteralPath ($qemuRoot+'\share\edk2-i386-vars.fd') -Destination $vars
$vmName='SysCtrlWindowsLab-'+[Guid]::NewGuid().ToString('N')
# Deliberately no arbitrary arguments, networking, shared folders or host devices.
$arguments=@('-name',$vmName,'-machine','q35','-accel','tcg,thread=multi','-cpu','max','-smp','2','-m','4096',
 '-drive',('if=pflash,format=raw,readonly=on,file="'+$qemuRoot+'\share\edk2-x86_64-code.fd"'),'-drive',('if=pflash,format=raw,file="'+$vars+'"'),
 '-device','ich9-ahci,id=labahci','-drive',('if=none,id=windows,format=qcow2,file="'+$target+'"'),'-device','ide-hd,drive=windows,bus=labahci.0,serial=SYSCTRL_LAB_WINDOWS',
 '-drive',('if=none,id=journal,format=qcow2,file="'+$journal+'"'),'-device','ide-hd,drive=journal,bus=labahci.1,serial=SYSCTRL_LAB_JOURNAL',
 '-drive',('if=none,id=bootcd,format=raw,media=cdrom,readonly=on,file="'+$isoPath+'"'),'-device','ide-cd,drive=bootcd,bus=labahci.2',
 '-drive',('if=none,id=evalcd,format=raw,media=cdrom,readonly=on,file="'+$evalPath+'"'),'-device','ide-cd,drive=evalcd,bus=labahci.3',
 '-boot','order=d','-smbios','"type=1,manufacturer=QEMU,product=Standard PC"','-nic','none','-display','none','-vga','std','-qmp',('tcp:127.0.0.1:'+$QmpPort+',server=on,wait=off'))
$process=Start-Process -FilePath ($qemuRoot+'\qemu-system-x86_64.exe') -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardOutput ($outputPath+'\stdout.log') -RedirectStandardError ($outputPath+'\stderr.log')
$record=[pscustomobject]@{Pid=$process.Id;QmpPort=$QmpPort;VmName=$vmName;MemoryMiB=4096;EvaluationLicenseAccepted=$true;Target=$target;Journal=$journal;Vars=$vars;Iso=$isoPath;EvaluationIso=$evalPath;StartedUtc=[DateTime]::UtcNow.ToString('o')}
$record|ConvertTo-Json|Set-Content -LiteralPath ($outputPath+'\vm.json');$record
if($process.WaitForExit(1000)){throw ('Windows lab exited during startup: '+(Get-Content -LiteralPath ($outputPath+'\stderr.log') -Raw))}
