# Creates a desktop shortcut "bandicroc.traffic (dev)" that runs dev-launch.ps1 with a hidden console.
# Run once:  powershell -ExecutionPolicy Bypass -File scripts\create-desktop-shortcut.ps1

$root = Split-Path -Parent $PSScriptRoot
$launcher = Join-Path $PSScriptRoot 'dev-launch.ps1'
$desktop = [Environment]::GetFolderPath('Desktop')   # also correct when the desktop is redirected to OneDrive
$lnkPath = Join-Path $desktop 'bandicroc.traffic (dev).lnk'

$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut($lnkPath)
$lnk.TargetPath = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
$lnk.Arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$launcher`""
$lnk.WorkingDirectory = $root
$lnk.IconLocation = (Join-Path $root 'src-tauri\icons\icon.ico') + ',0'
$lnk.WindowStyle = 7   # start minimised, so the console does not flash before -WindowStyle Hidden applies
$lnk.Description = 'bandicroc.traffic: start in dev mode (npm run tauri dev)'
$lnk.Save()

"Shortcut created: $lnkPath"
