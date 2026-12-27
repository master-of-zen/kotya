# Run with pwsh on a fresh Windows runner after extracting the portable ZIP.
param([Parameter(Mandatory, Position = 0)][string] $Exe)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).ProviderPath

function Start-Kotya([string] $Flags, [switch] $Capture) {
    $info = [Diagnostics.ProcessStartInfo]::new($Exe, $Flags)
    $info.UseShellExecute = $false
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
        if (!$child.HasExited) { $child.Kill() }
        $child.Dispose()
    }
}

function Wait-KotyaMode($App, [string] $Prefix, [string] $Expected) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        if ($App.HasExited) { throw "Kotya exited early with $($App.ExitCode)" }
        $status = Invoke-Kotya "${Prefix}--status"
        if ($status -match $Expected) {
            Write-Host $status
            return
        }
    } while ($timer.Elapsed.TotalSeconds -lt 30)
    throw "Expected $Expected, last status was '$status'"
}

function Test-Kotya([string] $Prefix) {
    if ((Invoke-Kotya "${Prefix}--status") -ne 'Kotya is stopped.') {
        throw "Expected a stopped instance before launching kotya $Prefix"
    }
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
            if (!$app.WaitForExit(5000)) { $app.Kill() }
        }
        $app.Dispose()
    }
}

Test-Kotya ''
Test-Kotya '--preview '
