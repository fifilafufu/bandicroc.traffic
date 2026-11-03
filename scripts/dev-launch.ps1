# Starts the app in dev mode (npm run tauri dev) without a visible console.
# Used by the desktop shortcut (see create-desktop-shortcut.ps1).
# Output goes to target\dev-launch.log; failures are shown in a message box, never silently.
#
# Before starting, the Vite port (1420) is checked: a leftover dev server of this project (Vite
# or another bandicroc dev process, e.g. from an earlier launch or a browser preview) is stopped;
# anything else holding the port is named in a message instead of a failed launch.
#
# -PortCheckOnly: only free the port and print the result (no message boxes, no launch); used to
# test this script.

param([switch]$PortCheckOnly)

$port = 1420
$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $root 'target\dev-launch.log'
Add-Type -AssemblyName System.Windows.Forms

function Show-Message([string]$text, [string]$icon) {
    if ($PortCheckOnly) { Write-Output "[$icon] $text"; return }
    [System.Windows.Forms.MessageBox]::Show($text, 'bandicroc.traffic (dev)', 'OK', $icon) | Out-Null
}

# Process ids listening on the port (Get-NetTCPConnection, with netstat as a fallback).
function Get-PortOwners([int]$p) {
    $ids = @()
    try {
        $ids = @(Get-NetTCPConnection -LocalPort $p -State Listen -ErrorAction Stop | Select-Object -ExpandProperty OwningProcess)
    } catch {
        foreach ($line in (netstat -ano -p TCP)) {
            if ($line -match "^\s*TCP\s+\S+:$p\s+\S+\s+LISTENING\s+(\d+)") { $ids += [int]$Matches[1] }
        }
    }
    $ids | Where-Object { $_ -gt 0 } | Sort-Object -Unique
}

# A dev process of this project: Vite / npm / node started from this folder, or the app itself.
function Test-OurDevProcess($proc) {
    if ($null -eq $proc) { return $false }
    if ($proc.Name -like 'bandicroc-traffic*') { return $true }
    $cmd = [string]$proc.CommandLine
    $isNode = $proc.Name -match '^(node|npm|cmd|esbuild)(\.exe)?$'
    $mentionsVite = $cmd -match 'vite|tauri'
    if (-not ($isNode -and $mentionsVite)) { return $false }
    # Vite's command line normally holds this project's node_modules path; if it was started
    # with a relative path, its parent (npm) holds the project folder instead.
    if ($cmd -like "*$root*") { return $true }
    $parent = Get-CimInstance Win32_Process -Filter "ProcessId = $($proc.ParentProcessId)" -ErrorAction SilentlyContinue
    return ($null -ne $parent -and [string]$parent.CommandLine -like "*$root*")
}

# Returns $true when the port is free (possibly after stopping our own leftovers).
function Clear-DevPort {
    $owners = @(Get-PortOwners $port)
    if ($owners.Count -eq 0) { return $true }
    $foreign = @()
    foreach ($procId in $owners) {
        $proc = Get-CimInstance Win32_Process -Filter "ProcessId = $procId" -ErrorAction SilentlyContinue
        if (Test-OurDevProcess $proc) {
            Write-Output "Stopping leftover dev server: $($proc.Name) (PID $procId)"
            # /T stops the whole tree (npm → node → esbuild), so nothing is left behind.
            taskkill.exe /PID $procId /T /F | Out-Null
        } else {
            $name = if ($proc) { $proc.Name } else { '?' }
            $path = if ($proc -and $proc.ExecutablePath) { $proc.ExecutablePath } else { '' }
            $foreign += "$name (PID $procId) $path".Trim()
        }
    }
    if ($foreign.Count -gt 0) {
        $list = $foreign -join "`n"
        Show-Message ("Port $port jest zajęty przez inny program, więc aplikacja nie może wystartować:`n$list`n" +
            "Zamknij ten program albo zwolnij port $port i spróbuj ponownie.`n`n" +
            "Port $port is used by another program, so the app cannot start:`n$list`n" +
            "Close that program or free port $port and try again.") 'Warning'
        return $false
    }
    # Wait until Windows has released the port (normally well under a second).
    for ($i = 0; $i -lt 20; $i++) {
        if (@(Get-PortOwners $port).Count -eq 0) { return $true }
        Start-Sleep -Milliseconds 250
    }
    Show-Message ("Nie udało się zwolnić portu $port.`nCould not free port $port.") 'Error'
    return $false
}

# Only one launch at a time. The first start can take a while with no window (Vite, then cargo);
# a second click used to see that launch's Vite on the port, stop it as a "leftover" and so make
# the first launch fail with code 1. Now the second click only says the app is starting.
$mutex = New-Object System.Threading.Mutex($false, 'Local\bandicroc.traffic.dev-launch')
$owned = $false
try { $owned = $mutex.WaitOne(0) } catch [System.Threading.AbandonedMutexException] { $owned = $true }
if (-not $owned) {
    if ($PortCheckOnly) { Write-Output 'A launch is in progress; port left alone.'; exit 0 }
    Show-Message ("Aplikacja już się uruchamia, poczekaj chwilę.`nThe app is already starting, please wait a moment.") 'Information'
    exit 0
}

if (Get-Process -Name 'bandicroc-traffic' -ErrorAction SilentlyContinue) {
    if ($PortCheckOnly) { Write-Output 'The app window is running; port left alone.'; exit 0 }
    Show-Message "Aplikacja już działa.`nThe app is already running." 'Information'
    exit 0
}

if (-not (Clear-DevPort)) { exit 1 }
if ($PortCheckOnly) { Write-Output "Port $port is free."; exit 0 }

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
