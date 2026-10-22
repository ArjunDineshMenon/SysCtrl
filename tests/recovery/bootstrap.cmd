@echo off
setlocal
X:\Windows\System32\SysCtrl\worker.exe probe-blank-lab-disk
if errorlevel 1 goto failed
wpeinit
set "LABDVD="
for %%D in (C D E F G H I J K L M N O P Q R S T U V W Y Z) do if exist "%%D:\SysCtrlLab\lab.marker" set "LABDVD=%%D:"
if not defined LABDVD goto failed
diskpart /s "%LABDVD%\SysCtrlLab\scratch-layout.txt"
if errorlevel 1 goto failed
md S:\mount
md S:\dism-scratch
copy "%LABDVD%\SysCtrlLab\original-winpe.wim" S:\custom.wim
dism /Mount-Image /ImageFile:S:\custom.wim /Index:1 /MountDir:S:\mount /ScratchDir:S:\dism-scratch
if errorlevel 1 goto failed
for %%P in (WinPE-WMI WinPE-NetFx WinPE-Scripting WinPE-PowerShell WinPE-StorageWMI WinPE-SecureStartup WinPE-WinReCfg) do (
  dism /Image:S:\mount /Add-Package /PackagePath:"%LABDVD%\SysCtrlLab\packages\%%P.cab" /ScratchDir:S:\dism-scratch
  if errorlevel 1 goto failed
  if exist "%LABDVD%\SysCtrlLab\packages\en-us\%%P_en-us.cab" dism /Image:S:\mount /Add-Package /PackagePath:"%LABDVD%\SysCtrlLab\packages\en-us\%%P_en-us.cab" /ScratchDir:S:\dism-scratch
  if errorlevel 1 goto failed
)
md S:\mount\Windows\System32\SysCtrl
copy "%LABDVD%\SysCtrlLab\worker.exe" S:\mount\Windows\System32\SysCtrl\worker.exe
copy "%LABDVD%\SysCtrlLab\probe.ps1" S:\mount\Windows\System32\SysCtrl\probe.ps1
copy "%LABDVD%\SysCtrlLab\probe-startnet.cmd" S:\mount\Windows\System32\startnet.cmd
copy "%LABDVD%\SysCtrlLab\offline-all.xml" S:\mount\Windows\System32\SysCtrl\offline-all.xml
reg load HKLM\SYSCTRL_PE_SYSTEM S:\mount\Windows\System32\Config\SYSTEM
if errorlevel 1 goto failed
reg add HKLM\SYSCTRL_PE_SYSTEM\ControlSet001\Services\partmgr\Parameters /v SanPolicy /t REG_DWORD /d 4 /f
reg add HKLM\SYSCTRL_PE_SYSTEM\ControlSet001\Services\mountmgr /v NoAutoMount /t REG_DWORD /d 1 /f
reg unload HKLM\SYSCTRL_PE_SYSTEM
if errorlevel 1 goto failed
dism /Unmount-Image /MountDir:S:\mount /Commit
if errorlevel 1 goto failed
md S:\media
xcopy "%LABDVD%\SysCtrlLab\media\*" S:\media\ /E /H /Y
md S:\media\sources
copy S:\custom.wim S:\media\sources\boot.wim
copy "%LABDVD%\SysCtrlLab\oscdimg.exe" S:\oscdimg.exe
copy "%LABDVD%\SysCtrlLab\efisys_noprompt.bin" S:\efisys_noprompt.bin
S:\oscdimg.exe -m -o -u2 -udfver102 -bootdata:1#pEF,e,bS:\efisys_noprompt.bin S:\media S:\sysctrl-recovery.iso
if errorlevel 1 goto failed
echo SysCtrl VM recovery media prepared successfully. > S:\bootstrap-complete.txt
echo RECOVERY_MEDIA_PREPARED
wpeutil shutdown
exit /b 0
:failed
echo BOOTSTRAP_FAILED: No physical disk should ever be attached to this VM.
echo Inspect the disposable virtual image and logs. Automatic retries do not format an existing disk.
pause
goto failed
