# Starts the app in dev mode (npm run tauri dev) without a visible console.
# Used by the desktop shortcut (see create-desktop-shortcut.ps1).
# Output goes to target\dev-launch.log; failures are shown in a message box, never silently.

$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $root 'target\dev-launch.log'
Add-Type -AssemblyName System.Windows.Forms

function Show-Message([string]$text, [string]$icon) {
    [System.Windows.Forms.MessageBox]::Show($text, 'bandicroc.traffic (dev)', 'OK', $icon) | Out-Null
}

if (Get-Process -Name 'bandicroc-traffic' -ErrorAction SilentlyContinue) {
    Show-Message "Aplikacja już działa.`nThe app is already running." 'Information'
    exit 0
}

New-Item -ItemType Directory -Force (Split-Path $log) | Out-Null
Set-Location $root
"=== $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') dev launch ===" | Out-File -Encoding utf8 $log

# cmd.exe does the redirection: in Windows PowerShell 5.1, redirecting stderr of a
# native program (cargo writes progress there) would be reported as an error.
if (-not (Test-Path (Join-Path $root 'node_modules'))) {
    cmd.exe /c "npm install --no-fund --no-audit >> `"$log`" 2>&1"
}
if ($LASTEXITCODE -eq 0 -or $null -eq $LASTEXITCODE) {
    cmd.exe /c "npm run tauri dev >> `"$log`" 2>&1"
}
$code = $LASTEXITCODE

if ($code -ne 0) {
    Show-Message ("Nie udało się uruchomić aplikacji (kod $code). Szczegóły w logu:`n" +
        "The app failed to start (code $code). Details in the log:`n`n$log") 'Error'
    Start-Process notepad.exe $log
}
