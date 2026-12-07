# Measures idle RAM (private bytes) and idle CPU of the whole process tree of a release build:
# first with the window shown, then minimized.
#
# Usage (repo root, after `pnpm build`):
#   powershell -File scripts/perf/idle.ps1 [-Exe path\to\ow-meta.exe] [-SettleSec 60] [-CpuSec 60]
#
# The app runs with a throwaway WebView2 profile. Without one, a second instance shares the
# browser process of an app that is already running and shows only its own ~5 MB.
param(
    [string]$Exe = 'apps\desktop\src-tauri\target\release\ow-meta.exe',
    [int]$SettleSec = 60,
    [int]$CpuSec = 60
)

Add-Type @'
using System; using System.Runtime.InteropServices;
public static class PerfWindow {
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
}
'@
$SW_MINIMIZE = 6

function Get-ProcessTree([int]$RootId) {
    $all = Get-CimInstance Win32_Process
    $ids = @($RootId); $i = 0
    while ($i -lt $ids.Count) {
        $ids += @($all | Where-Object { $_.ParentProcessId -eq $ids[$i] } | ForEach-Object { $_.ProcessId })
        $i++
    }
    $all | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object {
        $process = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
        if ($process) {
            $type = if ($_.CommandLine -match '--type=([a-z-]+)') { $Matches[1] } else { $_.Name }
            [pscustomobject]@{
                Id = $_.ProcessId; Type = $type
                PrivateMB = $process.PrivateMemorySize64 / 1MB
                CpuMs = $process.TotalProcessorTime.TotalMilliseconds
            }
        }
    }
}

function Write-IdleReport([int]$RootId, [string]$Label) {
    $before = @{}; Get-ProcessTree $RootId | ForEach-Object { $before[$_.Id] = $_.CpuMs }
    Start-Sleep -Seconds $CpuSec
    $after = @(Get-ProcessTree $RootId)
    $cpu = ($after | ForEach-Object { $_.CpuMs - $before[$_.Id] } | Measure-Object -Sum).Sum
    $privateMB = ($after | Measure-Object -Property PrivateMB -Sum).Sum
    '{0}: private {1:N1} MB, CPU {2:N0} ms per {3} s, {4} processes' -f $Label, $privateMB, $cpu, $CpuSec, $after.Count
    $after | Sort-Object PrivateMB -Descending | ForEach-Object {
        '    {0,-18} {1,7:N1} MB {2,7:N0} ms CPU' -f $_.Type, $_.PrivateMB, ($_.CpuMs - $before[$_.Id])
    }
}

$webviewProfile = Join-Path $env:TEMP ('ow-meta-perf-' + [guid]::NewGuid())
$env:WEBVIEW2_USER_DATA_FOLDER = $webviewProfile
$app = Start-Process -FilePath $Exe -PassThru
try {
    Start-Sleep -Seconds $SettleSec
    Write-IdleReport $app.Id 'Idle, window shown'
    $app.Refresh()
    [void][PerfWindow]::ShowWindow($app.MainWindowHandle, $SW_MINIMIZE)
    Start-Sleep -Seconds 5
    Write-IdleReport $app.Id 'Idle, minimized'
} finally {
    taskkill /PID $app.Id /T /F | Out-Null
    Start-Sleep -Seconds 1
    Remove-Item -Recurse -Force $webviewProfile -ErrorAction SilentlyContinue
}
