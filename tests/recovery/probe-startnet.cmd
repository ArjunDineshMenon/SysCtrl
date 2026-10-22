@echo off
X:\Windows\System32\SysCtrl\worker.exe probe-qemu-context
if errorlevel 1 goto failed
wpeinit -unattend:X:\Windows\System32\SysCtrl\offline-all.xml
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File X:\Windows\System32\SysCtrl\probe.ps1
if errorlevel 1 goto failed
echo RECOVERY_ENVIRONMENT_PROBE_PASSED
wpeutil shutdown
exit /b 0
:failed
echo RECOVERY_ENVIRONMENT_PROBE_FAILED
pause
goto failed
