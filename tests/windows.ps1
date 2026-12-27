# Run with pwsh on a fresh Windows runner with the release EXE alone in its folder.
param([Parameter(Mandatory, Position = 0)][string] $Exe)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).ProviderPath
$folder = Split-Path -LiteralPath $Exe
$runtime = Join-Path $env:LOCALAPPDATA 'kotya\runtime'
$gtk = Join-Path $runtime '*\libgtk-4-1.dll'

function Assert-Standalone {
    $items = @(Get-ChildItem -LiteralPath $folder -Force)
    if ($items.Count -ne 1 -or $items[0].FullName -ne $Exe) {
        throw "Expected only the release EXE in $folder"
    }
}

function Get-RuntimeStamp {
    $files = @(Get-Item -Path $gtk)
    if ($files.Count -ne 1) { throw "Expected one GTK runtime under $runtime" }
    "$($files[0].FullName) $($files[0].LastWriteTimeUtc.Ticks)"
}

function Start-Kotya([string] $Flags, [switch] $Capture) {
    $info = [Diagnostics.ProcessStartInfo]::new($Exe, $Flags)
    $info.UseShellExecute = $false
    $info.WorkingDirectory = $folder
    if ($Capture) {
        $info.RedirectStandardOutput = $true
        $info.StandardOutputEncoding = [Text.UTF8Encoding]::new($false, $true)
    }
    [Diagnostics.Process]::Start($info)
}

function Invoke-Kotya([string] $Flags) {
    $child = Start-Kotya $Flags -Capture
    try {
        $output = $child.StandardOutput.ReadToEndAsync()
        if (!$child.WaitForExit(10000) -or !$output.Wait(2000)) {
            throw "Timed out running kotya $Flags"
        }
        if ($child.ExitCode -ne 0) { throw "kotya $Flags exited with $($child.ExitCode)" }
        $output.Result.Trim()
    } finally {
        if (!$child.HasExited) { $child.Kill($true) }
        $child.Dispose()
    }
}

function Wait-KotyaMode($App, [string] $Prefix, [string] $Expected) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        if ($App.HasExited) { throw "Kotya exited early with $($App.ExitCode)" }
        # Let the first GUI launch stage GTK before any CLI call can do it.
        if (!(Test-Path -Path $gtk -PathType Leaf)) { continue }
        $status = Invoke-Kotya "${Prefix}--status"
        if ($status -match $Expected) {
            Assert-Standalone
            Write-Host $status
            return
        }
    } while ($timer.Elapsed.TotalSeconds -lt 60)
    throw "Expected $Expected, last status was '$status'"
}

function Test-Kotya([string] $Prefix) {
    $app = Start-Kotya ($Prefix.Trim())
    try {
        if ($Prefix) {
            Wait-KotyaMode $app $Prefix '^Preview · Playground · '
        } else {
            # The runner's pointer may already be inside the playground.
            $backend = '^Windows(?: \(companion\))? · '
            $running = $backend + '(Cat cursor|Companion|Playground) · '
            Wait-KotyaMode $app '' $running
            Invoke-Kotya '--pause'
            Wait-KotyaMode $app '' ($backend + 'Paused · ')
            Invoke-Kotya '--resume'
            Wait-KotyaMode $app '' $running
        }
        Invoke-Kotya "${Prefix}--quit"
        if (!$app.WaitForExit(10000) -or $app.ExitCode -ne 0) {
            throw "kotya $Prefix failed to quit cleanly"
        }
        if ((Invoke-Kotya "${Prefix}--status") -ne 'Kotya is stopped.') {
            throw "kotya $Prefix still running after quit"
        }
    } finally {
        if (!$app.HasExited) {
            try { Invoke-Kotya "${Prefix}--quit" } catch { Write-Warning $_ }
            if (!$app.WaitForExit(5000)) { $app.Kill($true) }
        }
        $app.Dispose()
    }
}

Assert-Standalone
if (Test-Path -LiteralPath $runtime) { throw "Cold launch requires a fresh runner without $runtime" }
Test-Kotya ''
$stamp = Get-RuntimeStamp
if ((Invoke-Kotya '--help') -notmatch '--preview') { throw 'Missing CLI help' }
Test-Kotya ''
Test-Kotya '--preview '
if ((Get-RuntimeStamp) -ne $stamp) { throw 'The cached GTK runtime changed on relaunch' }
Assert-Standalone
