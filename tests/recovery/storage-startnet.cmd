@echo off
X:\Windows\System32\SysCtrl\worker.exe probe-qemu-context
if errorlevel 1 goto failed
wpeinit -unattend:X:\Windows\System32\SysCtrl\offline-all.xml
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File X:\Windows\System32\SysCtrl\storage.ps1
if errorlevel 1 goto failed
echo REAL_NTFS_STORAGE_FIXTURE_PASSED
wpeutil shutdown
exit /b 0
:failed
echo STORAGE_FIXTURE_STOPPED: Preserve the disposable images and recorded evidence.
pause
goto failed
