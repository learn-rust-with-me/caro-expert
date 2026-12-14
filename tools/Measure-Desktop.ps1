[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[0-9a-fA-F]{40}$')]
    [string]$ExpectedCommit,
    [string]$RepoPath = (Split-Path -Parent $PSScriptRoot),
    [switch]$Launch
)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This operator harness requires Windows.' }
$repo = (Resolve-Path -LiteralPath $RepoPath).Path
$git = (Get-Command git -CommandType Application | Select-Object -First 1).Source
$cargo = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
$rustc = (Get-Command rustc -CommandType Application | Select-Object -First 1).Source

function Assert-CleanHead {
    $actual = (& $git -C $repo rev-parse HEAD | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $actual -ne $ExpectedCommit) {
        throw "Wrong HEAD: expected $ExpectedCommit, actual $actual"
    }
    $dirty = @(& $git -C $repo status --porcelain)
    if ($LASTEXITCODE -ne 0 -or $dirty.Count -ne 0) {
        throw 'Checkout must be clean, including untracked non-ignored files.'
    }
}

Assert-CleanHead
$lock = Join-Path $repo 'Cargo.lock'
$lockHash = (Get-FileHash -LiteralPath $lock -Algorithm SHA256).Hash
$stamp = (Get-Date).ToUniversalTime().ToString('yyyyMMdd-HHmmss')
$folder = Join-Path ([System.IO.Path]::GetTempPath()) ("Caro-P000-" + $stamp + "-" + [guid]::NewGuid().ToString('N').Substring(0,8))
New-Item -ItemType Directory -Path $folder | Out-Null
$report = [ordered]@{
    schema = 1
    expected_commit = $ExpectedCommit.ToLowerInvariant()
    started_utc = (Get-Date).ToUniversalTime().ToString('o')
    finished_utc = $null
    cargo_lock_sha256 = $lockHash
    executable_sha256 = $null
    steps = @()
    automated_status = 'IN_PROGRESS'
    desktop_uat_status = 'NOT_ASSESSED'
    frame_time_status = 'NOT_MEASURED'
    click_to_visible_status = 'NOT_MEASURED'
    gui_exit_code = $null
    error = $null
}

function Invoke-Recorded {
    param([string]$Name, [string]$Executable, [string[]]$Arguments)
    Write-Host "Running $Name ..."
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $Executable -ArgumentList $Arguments -WorkingDirectory $repo -NoNewWindow -Wait -PassThru -RedirectStandardOutput (Join-Path $folder "$Name.stdout.txt") -RedirectStandardError (Join-Path $folder "$Name.stderr.txt")
    $clock.Stop()
    $report.steps += [ordered]@{ name = $Name; exit_code = $process.ExitCode; wall_ms = $clock.ElapsedMilliseconds }
    if ($process.ExitCode -ne 0) { throw "$Name failed (exit $($process.ExitCode)); see recorded logs." }
}

try {
    $hardware = [ordered]@{ os = @(); cpu = @(); gpu = @(); memory_bytes = $null; collection_error = $null }
    try {
        $hardware.os = @(Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber, OSArchitecture)
        $hardware.cpu = @(Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors)
        $hardware.gpu = @(Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion)
        $hardware.memory_bytes = (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
    } catch { $hardware.collection_error = 'CIM hardware query incomplete' }
    $hardware | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $folder 'hardware.json') -Encoding UTF8
    Invoke-Recorded 'git-version' $git @('--version')
    Invoke-Recorded 'rustc-version' $rustc @('-Vv')
    Invoke-Recorded 'cargo-version' $cargo @('-V')
    Invoke-Recorded 'tests' $cargo @('test','--locked','--all-targets','--target-dir','target')
    Invoke-Recorded 'release-build' $cargo @('build','--locked','--release','--target-dir','target')
    $exe = Join-Path $repo 'target/release/caro-iced.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Expected native executable missing; check Cargo target configuration.' }
    $report.executable_sha256 = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    Invoke-Recorded 'expert-bench' $cargo @('run','--locked','--release','--target-dir','target','--example','expert_bench','--','--strict')
    Assert-CleanHead
    if ((Get-FileHash -LiteralPath $lock -Algorithm SHA256).Hash -ne $lockHash) { throw 'Cargo.lock changed.' }
    $report.automated_status = 'PASS'
    if ($Launch) {
        Write-Host 'Opening release app. Perform the manual checks; close the app to finish collecting evidence.'
        $gui = Start-Process -FilePath $exe -WorkingDirectory $repo -Wait -PassThru
        $report.gui_exit_code = $gui.ExitCode
        if ($gui.ExitCode -ne 0) { throw "GUI process exited with code $($gui.ExitCode)." }
    }
} catch {
    if ($report.automated_status -ne 'PASS') { $report.automated_status = 'FAIL' }
    $report.error = $_.Exception.Message
    throw
} finally {
    $report.finished_utc = (Get-Date).ToUniversalTime().ToString('o')
    $report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $folder 'report.json') -Encoding UTF8
    @'
# Operator observations (edit after testing)
Use PASS / FAIL / NOT_RUN for each check. A blank result is NOT_RUN.

- Baseline or candidate:
- Power mode and display refresh rate:
- Renderer: Tiny-Skia (CPU)
- Release executable SHA-256: see report.json
- Thirty or more midgame turns, note stutter and search time:
- Hover across empty/occupied cells; leave board:
- Resize and restore window:
- Undo during Expert search:
- Reset during Expert search:
- Swap side and change mode during pending search:
- Two-player mode:
- Ollama success / unavailable fallback (record separately):
- Winning highlights and coordinate entry:
- Frame-time capture tool / sample count / p50 / p95 / p99 (or NOT_MEASURED):
- Click-to-visible capture method / sample count / p95 (or NOT_MEASURED):
- Cold/warm Expert search and total reply latency:
- Reproduction steps and actual observations:
- Overall manual result: NOT_RUN
'@ | Set-Content -LiteralPath (Join-Path $folder 'operator.md') -Encoding UTF8
    Write-Host "Evidence directory: $folder"
    Write-Host 'No physical UAT verdict is generated by this harness. Review and fill operator.md before sharing.'
}
