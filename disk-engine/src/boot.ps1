$ErrorActionPreference='Stop'
Set-StrictMode -Version 3.0
$ProgressPreference='SilentlyContinue'
$PSModuleAutoLoadingPreference='None'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
Import-Module ($PSHOME+'\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')
Import-Module ($PSHOME+'\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')
Import-Module ($PSHOME+'\Modules\CimCmdlets\CimCmdlets.psd1')
Import-Module ($PSHOME+'\Modules\Storage\Storage.psd1')
$r=[Console]::In.ReadToEnd()|ConvertFrom-Json
function Guid-Text($v){([Guid]::Parse([string]$v)).ToString('D').ToLowerInvariant()}
function Recovery {Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Control\MiniNT'}
function Qemu {$b=Get-ItemProperty -LiteralPath 'HKLM:\HARDWARE\DESCRIPTION\System\BIOS';([string]$b.SystemManufacturer -match '^(QEMU|Bochs)$') -and ([string]$b.SystemProductName -match '(QEMU|Standard PC|Bochs)')}
function Require-Qemu {if(-not(Qemu)){throw 'Recovery boot writes are restricted to the disposable QEMU VM.'};if(-not([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){throw 'Administrator permission is required.'}}
function Bcd($arguments){& "$env:SystemRoot\System32\bcdedit.exe" @arguments | Out-Null;if($LASTEXITCODE-ne 0){throw 'Boot configuration command failed.'}}
function Delete-OwnedEntry($id){& "$env:SystemRoot\System32\bcdedit.exe" /enum $id 2>$null | Out-Null;if($LASTEXITCODE-eq 0){Bcd @('/delete',$id)}}
function Checked-Process($exe,$arguments){& $exe @arguments | Out-Null;if($LASTEXITCODE-ne 0){throw ('Recovery preparation command failed: '+[IO.Path]::GetFileName($exe))}}
function Bcd-PathString([string]$value){'"'+$value.Replace('\','\\').Replace('"','\"')+'"'}
function Bcd-Scope {
    # The provider needs enabled privileges and impersonation. Returned embedded
    # BcdObject values have no invocable instance path; resolve keyed instances.
    Add-Type -AssemblyName System.Management
    $options=[System.Management.ConnectionOptions]::new()
    $options.Impersonation=[System.Management.ImpersonationLevel]::Impersonate
    $options.EnablePrivileges=$true
    $scope=[System.Management.ManagementScope]::new('root\WMI',$options)
    $scope.Connect();return $scope
}
function Bcd-Object($scope,[string]$store,[string]$id){
    $path=[System.Management.ManagementPath]::new(('BcdObject.Id='+(Bcd-PathString $id)+',StoreFilePath='+(Bcd-PathString $store)))
    return [System.Management.ManagementObject]::new($scope,$path,$null)
}
function Bcd-Element($object,[uint32]$type){
    $input=$object.GetMethodParameters('GetElement');$input.Type=$type
    $out=$object.InvokeMethod('GetElement',$input,$null)
    if(-not $out.ReturnValue){throw ('BCD element unavailable: '+$type)}
    return $out.Element
}
function Describe-Boot([string]$store='') {
    $scope=Bcd-Scope
    $class=[System.Management.ManagementClass]::new($scope,[System.Management.ManagementPath]::new('BcdStore'),$null)
    $input=$class.GetMethodParameters('OpenStore');$input.File=$store
    $open=$class.InvokeMethod('OpenStore',$input,$null)
    if(-not $open.ReturnValue){throw 'BCD store could not be opened'}
    $manager=Bcd-Object $scope $store '{9dea862c-5cdd-4e70-acc1-f32b344d4795}'
    $default=Bcd-Element $manager 0x23000003
    $timeout=Bcd-Element $manager 0x25000004
    $current=$null
    if(-not(Recovery)-and -not $store){
        $opened=[System.Management.ManagementObject]::new($scope,[System.Management.ManagementPath]::new(('BcdStore.File='+(Bcd-PathString $store))),$null)
        $input=$opened.GetMethodParameters('OpenObject');$input.Id='{fa926493-6f1c-4193-a414-58f0b2456d1e}'
        $resolved=$opened.InvokeMethod('OpenObject',$input,$null)
        if(-not $resolved.ReturnValue){throw 'Running Windows boot entry cannot be verified'}
        $current=Guid-Text $resolved.Object.Id
    }
    return @{qemu=(Qemu);recovery=(Recovery);default_entry=(Guid-Text $default.Id);timeout=[uint32]$timeout.Integer;current_entry=$current}
}
function Storage-Root($job) {
    if([string]$job.job_id -cnotmatch '^[a-fA-F0-9]{32}$'){throw 'Invalid recovery job identifier'}
    $disks=@(Storage\Get-Disk|Where-Object {$_.PartitionStyle-eq 'GPT' -and (Guid-Text $_.Guid)-eq (Guid-Text $job.storage.disk_guid)})
    if($disks.Count-ne 1){throw 'Recovery storage disk missing or ambiguous'}
    $parts=@(Storage\Get-Partition -DiskNumber $disks[0].Number|Where-Object {(Guid-Text $_.Guid)-eq (Guid-Text $job.storage.partition_guid)})
    if($parts.Count-ne 1){throw 'Recovery storage partition missing or ambiguous'}
    $p=$parts[0];if([uint64]$p.Offset-ne [uint64]$job.storage.range.offset -or [uint64]$p.Size-ne [uint64]$job.storage.range.length){throw 'Recovery storage geometry changed'}
    $v=$p|Storage\Get-Volume;if($v.FileSystem-ne 'NTFS' -or $v.HealthStatus-ne 'Healthy'){throw 'Recovery storage must be a healthy NTFS volume'}
    if(-not $p.DriveLetter){Require-Qemu;$used=@(Storage\Get-Partition|Where-Object{$_.DriveLetter}|ForEach-Object{[string]$_.DriveLetter});$letter=@('S','T','U','V','W','R','Q','P')|Where-Object{$_-notin $used}|Select-Object -First 1;if(-not $letter){throw 'No temporary recovery storage letter is free'};$p|Storage\Add-PartitionAccessPath -AccessPath ($letter+':\') | Out-Null;$p=Storage\Get-Partition -DiskNumber $p.DiskNumber -PartitionNumber $p.PartitionNumber}
    $root=([string]$p.DriveLetter)+':\.SysCtrl\RecoveryJobs\'+[string]$job.job_id
    if(Test-Path -LiteralPath $root){$item=Get-Item -LiteralPath $root -Force;if($item.Attributes-band [IO.FileAttributes]::ReparsePoint){throw 'Recovery directories cannot be reparse points'}}
    return $root
}
function Windows-Root($job) {
    $parts=@(Storage\Get-Partition|Where-Object{$_.Guid -and (Guid-Text $_.Guid)-eq (Guid-Text $job.boot.windows_partition_guid)})
    if($parts.Count-ne 1){throw 'Windows partition missing or ambiguous'};$p=$parts[0]
    if(-not $p.DriveLetter){$used=@(Storage\Get-Partition|ForEach-Object{[string]$_.DriveLetter});$letter=@('W','V','U','T')|Where-Object{$_-notin $used}|Select-Object -First 1;if(-not $letter){throw 'No temporary Windows letter is free'};$p|Storage\Add-PartitionAccessPath -AccessPath ($letter+':\') | Out-Null;$p=Storage\Get-Partition -DiskNumber $p.DiskNumber -PartitionNumber $p.PartitionNumber}
    return ([string]$p.DriveLetter)+':\Windows'
}
function Find-BootFiles($job) {
    $windows=Windows-Root $job
    if(-not [IO.File]::Exists($windows+'\System32\winload.efi') -or -not [IO.File]::Exists($windows+'\System32\Config\SYSTEM')){throw 'Windows boot files are missing'}
    $windowsVolume=Storage\Get-Partition -DriveLetter ([char]$windows[0])|Storage\Get-Volume
    $registered=@(Storage\Get-Partition|Where-Object{$_.GptType -and (Guid-Text $_.GptType)-eq 'de94bba4-06d1-4d40-a16a-bfd50179d6ac'})
    $locations=@()
    foreach($p in $registered){$v=$p|Storage\Get-Volume -ErrorAction SilentlyContinue;if($v -and [IO.File]::Exists(([string]$v.Path).TrimEnd('\')+'\Recovery\WindowsRE\Winre.wim')){$locations+=@{folder=([string]$v.Path).TrimEnd('\')+'\Recovery\WindowsRE';volume=[string]$v.Path}}}
    if($locations.Count-ne 1){throw 'WinRE image location is missing or ambiguous; normal boot remains blocked'}
    return @{windows=$windows;windows_volume_path=[string]$windowsVolume.Path;recovery_folder=$locations[0].folder;recovery_volume_path=$locations[0].volume}
}
function Verify-BcdVolumes($job,$expected,$winreId){
    $scope=Bcd-Scope;$loader=Bcd-Object $scope '' ('{'+(Guid-Text $job.boot.original_default)+'}')
    foreach($type in @([uint32]0x11000001,[uint32]0x21000001)){
        $device=(Bcd-Element $loader $type).Device
        if([uint32]$device.DeviceType-ne 2){throw 'SysCtrl has no verifier for this Windows loader device type; normal boot remains blocked'}
        if([string]$device.Path-cne [string]$expected.windows_nt_device){throw 'Windows loader device does not match the observed Windows volume; normal boot remains blocked'}
    }
    $enabled=Bcd-Element $loader 0x16000009;$sequence=Bcd-Element $loader 0x14000008
    $ids=@($sequence.Ids|ForEach-Object{Guid-Text $_})
    if(-not $enabled.Boolean-or (Guid-Text $winreId)-notin $ids){throw 'WinRE is not enabled in the approved Windows loader recovery sequence'}
    $recovery=Bcd-Object $scope '' ('{'+(Guid-Text $winreId)+'}')
    foreach($type in @([uint32]0x11000001,[uint32]0x21000001)){
        $device=(Bcd-Element $recovery $type).Device
        if([uint32]$device.DeviceType-ne 4-or [uint32]$device.Parent.DeviceType-ne 2){throw 'SysCtrl has no verifier for this WinRE ramdisk device type; normal boot remains blocked'}
        if([string]$device.Parent.Path-cne [string]$expected.recovery_nt_device-or [string]$device.Path-ine '\Recovery\WindowsRE\Winre.wim'){throw 'WinRE ramdisk does not reference the observed recovery volume and image'}
    }
}
function Verify-Windows($job,$expected,[bool]$repair) {
    $files=Find-BootFiles $job;$windows=$files.windows
    if($repair){
    # Partition GUIDs survive movement. Rebind the existing Windows loader to
    # its observed volume instead of recreating every boot-manager setting.
    Bcd @('/set',('{'+(Guid-Text $job.boot.original_default)+'}'),'device',('partition='+$windows.Substring(0,2)))
    Bcd @('/set',('{'+(Guid-Text $job.boot.original_default)+'}'),'osdevice',('partition='+$windows.Substring(0,2)))
    $reagent=$windows+'\System32\reagentc.exe'
    Checked-Process $reagent @('/setreimage','/path',$files.recovery_folder,'/target',$windows)
    # Microsoft documents /osguid for enabling the offline installation from
    # WinPE after BCDBoot. Verify provider bindings, not just command exit codes.
    Checked-Process $reagent @('/enable','/osguid',('{'+(Guid-Text $job.boot.original_default)+'}'))
    Checked-Process $reagent @('/info','/target',$windows)
    }
    $configuration=$windows+'\System32\Recovery\ReAgent.xml'
    if(-not [IO.File]::Exists($configuration)){throw 'WinRE registration readback is absent'}
    [xml]$registration=[IO.File]::ReadAllText($configuration)
    if(-not $registration.WindowsRE.WinreLocation.path -or [string]$registration.WindowsRE.WinreLocation.path -notmatch 'Recovery\\WindowsRE'){throw 'WinRE registration does not reference its recovery folder'}
    $winreId=Guid-Text $registration.WindowsRE.WinreBCD.id
    if($winreId-eq '00000000-0000-0000-0000-000000000000'){throw 'WinRE registration has no verified BCD identifier'}
    Verify-BcdVolumes $job $expected $winreId
}
if($r.mode-eq 'describe'){Describe-Boot|ConvertTo-Json -Compress;exit 0}
if($r.mode-eq 'describe_fixture'){
    Require-Qemu;if(-not(Recovery)){throw 'BCD fixture inspection requires the disposable recovery VM'}
    $fixture=[IO.Path]::GetFullPath([string]$r.store)
    if(-not [IO.File]::Exists($fixture)){throw 'BCD fixture file is absent'}
    Describe-Boot $fixture|ConvertTo-Json -Compress;exit 0
}
Require-Qemu
$job=$r.job;$entry='{'+(Guid-Text $job.boot.recovery_entry)+'}';$original='{'+(Guid-Text $job.boot.original_default)+'}'
$root=Storage-Root $job
switch([string]$r.mode) {
 'locate_storage' {$root|ConvertTo-Json -Compress;exit 0}
 'locate_boot' {$files=Find-BootFiles $job;@{windows_volume_path=$files.windows_volume_path;recovery_volume_path=$files.recovery_volume_path}|ConvertTo-Json -Compress;exit 0}
 'prepare' {
    if(Recovery){throw 'Prepare the recovery image from the running disposable Windows VM'}
    $before=Describe-Boot;if($before.default_entry-ne (Guid-Text $job.boot.original_default)-or $before.timeout-ne [uint32]$job.boot.original_timeout){throw 'Boot preferences changed since review'}
    if($before.current_entry-ne $before.default_entry){throw 'The default boot entry differs from the running Windows installation; this layout is not supported yet'}
    if(Test-Path -LiteralPath ($root+'\boot.wim')){throw 'A new recovery job directory is required'}
    $base=[IO.Path]::GetFullPath([string]$r.base_directory);$worker=[IO.Path]::GetFullPath([string]$r.worker_path)
    foreach($file in @(($base+'\sources\boot.wim'),($base+'\Boot\boot.sdi'),$worker)){if(-not [IO.File]::Exists($file)){throw 'Prepared Microsoft recovery image or native worker is missing'}}
    New-Item -ItemType Directory -Path $root -Force|Out-Null
    Checked-Process "$env:SystemRoot\System32\icacls.exe" @($root,'/inheritance:r','/grant:r','*S-1-5-18:(OI)(CI)F','*S-1-5-32-544:(OI)(CI)F')
    Copy-Item -LiteralPath ($base+'\sources\boot.wim') -Destination ($root+'\boot.wim');Copy-Item -LiteralPath ($base+'\Boot\boot.sdi') -Destination ($root+'\boot.sdi')
    $mount=$root+'\mount';New-Item -ItemType Directory -Path $mount -Force|Out-Null;$mounted=$false
    try {
      Checked-Process "$env:SystemRoot\System32\dism.exe" @('/Mount-Image',('/ImageFile:'+$root+'\boot.wim'),'/Index:1',('/MountDir:'+$mount));$mounted=$true
      $bin=$mount+'\Windows\System32\SysCtrl';New-Item -ItemType Directory -Path $bin -Force|Out-Null;Copy-Item -LiteralPath $worker -Destination ($bin+'\worker.exe')
      [IO.File]::WriteAllText($bin+'\trust.json',($r.trust|ConvertTo-Json -Depth 12 -Compress),[Text.UTF8Encoding]::new($false))
      if(-not [IO.File]::Exists($bin+'\offline-all.xml')){throw 'Prepared base image lacks verified OfflineAll startup policy'}
      [IO.File]::WriteAllText($bin+'\launch-recovery.cmd',"@echo off`r`n%SYSTEMROOT%\System32\SysCtrl\worker.exe probe-qemu-context`r`nif errorlevel 1 goto failed`r`nwpeinit -unattend:%SYSTEMROOT%\System32\SysCtrl\offline-all.xml`r`n%SYSTEMROOT%\System32\SysCtrl\worker.exe run-recovery`r`n:failed`r`necho Recovery execution stopped. Keep this environment open to preserve recovery.`r`npause`r`ngoto failed`r`n",[Text.Encoding]::ASCII)
      [IO.File]::WriteAllText($mount+'\Windows\System32\winpeshl.ini',"[LaunchApps]`r`n%SYSTEMROOT%\System32\cmd.exe, /c %SYSTEMROOT%\System32\SysCtrl\launch-recovery.cmd`r`n",[Text.Encoding]::ASCII)
      Checked-Process "$env:SystemRoot\System32\dism.exe" @('/Unmount-Image',('/MountDir:'+$mount),'/Commit');$mounted=$false
    } finally {if($mounted){& "$env:SystemRoot\System32\dism.exe" /Unmount-Image (('/MountDir:')+$mount) /Discard | Out-Null}}
    Bcd @('/export',($root+'\original-bcd.backup'))
    $options='{'+([Guid]::NewGuid().ToString('D'))+'}'
    $optionsCreated=$false;$entryCreated=$false
    try {
    Bcd @('/create',$options,'/d','SysCtrl recovery storage','/device');$optionsCreated=$true
    Bcd @('/set',$options,'ramdisksdidevice',('partition='+$root.Substring(0,2)))
    Bcd @('/set',$options,'ramdisksdipath',($root.Substring(2)+'\boot.sdi'))
    Bcd @('/create',$entry,'/d','SysCtrl disk recovery','/application','osloader');$entryCreated=$true
    $device='ramdisk=['+$root.Substring(0,2)+']'+$root.Substring(2)+'\boot.wim,'+$options
    foreach($element in @('device','osdevice')){Bcd @('/set',$entry,$element,$device)}
    Bcd @('/set',$entry,'path','\Windows\System32\winload.efi');Bcd @('/set',$entry,'systemroot','\Windows');Bcd @('/set',$entry,'winpe','yes');Bcd @('/set',$entry,'detecthal','yes');Bcd @('/displayorder',$entry,'/addlast')
    } catch {
        $failure=$_.Exception.Message;$cleanup=@()
        # Only delete objects whose creation succeeded in this invocation. A
        # colliding existing entry must never be treated as our disposable one.
        if($entryCreated){try{Delete-OwnedEntry $entry}catch{$cleanup+=$_.Exception.Message}}
        if($optionsCreated){try{Delete-OwnedEntry $options}catch{$cleanup+=$_.Exception.Message}}
        [IO.File]::WriteAllText($root+'\preparation-failure.json',(@{error=$failure;cleanup_errors=$cleanup;recovery_entry=$entry;ramdisk_options=$options}|ConvertTo-Json -Depth 4),[Text.UTF8Encoding]::new($false))
        if($cleanup.Count){throw ('Recovery preparation failed: '+$failure+'; owned-entry cleanup also failed. Preserve preparation-failure.json for recovery.')}
        throw ('Recovery preparation failed before scheduling: '+$failure)
    }
    @{root=$root;boot_wim_sha256=(Get-FileHash -LiteralPath ($root+'\boot.wim') -Algorithm SHA256).Hash.ToLowerInvariant();worker_sha256=(Get-FileHash -LiteralPath $worker -Algorithm SHA256).Hash.ToLowerInvariant();recovery_entry=(Guid-Text $job.boot.recovery_entry);ramdisk_options=(Guid-Text $options)}|ConvertTo-Json -Compress;exit 0
 }
 'schedule' {
    if(Recovery){throw 'Scheduling requires the running Windows VM'}
    if([string]$r.prepared.root-cne $root -or (Get-FileHash -LiteralPath ($root+'\boot.wim') -Algorithm SHA256).Hash.ToLowerInvariant()-cne [string]$r.prepared.boot_wim_sha256){throw 'Prepared recovery image changed'}
    $before=Describe-Boot;if($before.default_entry-ne (Guid-Text $job.boot.original_default)-or $before.current_entry-ne (Guid-Text $job.boot.original_default)){throw 'Running Windows or boot default changed before scheduling'}
    Bcd @('/default',$entry);Bcd @('/timeout','0');$after=Describe-Boot;if($after.default_entry-ne (Guid-Text $job.boot.recovery_entry)){throw 'Persistent recovery boot readback failed'}
    $true|ConvertTo-Json -Compress;exit 0
 }
 'verify' {if(-not(Recovery)){throw 'Offline boot verification requires recovery'};Verify-Windows $job $r.expected $true;$true|ConvertTo-Json -Compress;exit 0}
 'verify_online' {if(Recovery){throw 'Windows startup verification requires the running installed Windows VM'};Verify-Windows $job $r.expected $false;$true|ConvertTo-Json -Compress;exit 0}
 'restore' {if(-not(Recovery)){throw 'Automatic boot restoration requires recovery'};Verify-Windows $job $r.expected $true;Bcd @('/default',$original);Bcd @('/timeout',([string]$job.boot.original_timeout));$after=Describe-Boot;if($after.default_entry-ne (Guid-Text $job.boot.original_default)-or $after.timeout-ne [uint32]$job.boot.original_timeout){throw 'Normal boot readback failed'};$true|ConvertTo-Json -Compress;exit 0}
 'cancel' {if(Recovery){throw 'Cancel before recovery execution from Windows'};$before=Describe-Boot;if($before.default_entry -notin @((Guid-Text $job.boot.original_default),(Guid-Text $job.boot.recovery_entry))){throw 'Boot default changed externally; automatic cancellation cannot overwrite it'};& "$env:SystemRoot\System32\shutdown.exe" /a 2>$null | Out-Null;Bcd @('/default',$original);Bcd @('/timeout',([string]$job.boot.original_timeout));Delete-OwnedEntry $entry;Delete-OwnedEntry ('{'+(Guid-Text $r.prepared.ramdisk_options)+'}');$true|ConvertTo-Json -Compress;exit 0}
 'complete' {if(Recovery){throw 'Retire recovery boot only after verified Windows startup'};$before=Describe-Boot;if($before.default_entry-ne (Guid-Text $job.boot.original_default)){throw 'Normal boot default changed before recovery retirement'};Delete-OwnedEntry $entry;Delete-OwnedEntry ('{'+(Guid-Text $r.prepared.ramdisk_options)+'}');$true|ConvertTo-Json -Compress;exit 0}
 default {throw 'Unsupported recovery boot request'}
}
