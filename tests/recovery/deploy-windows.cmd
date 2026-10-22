@echo off
X:\Windows\System32\SysCtrl\worker.exe probe-blank-windows-lab-disk
if errorlevel 1 goto failed
wpeinit -unattend:X:\Windows\System32\SysCtrl\offline-all.xml
if errorlevel 1 goto failed
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File X:\Windows\System32\SysCtrl\deploy-windows.ps1
if errorlevel 1 goto failed
echo DISPOSABLE_WINDOWS_DEPLOYMENT_PREPARED
wpeutil shutdown
exit /b 0
:failed
echo DISPOSABLE_WINDOWS_DEPLOYMENT_FAILED. Preserve the virtual disks and logs.
pause
goto failed
