$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $dir = New-Item -ItemType Directory -Force target/depth-match-1.2
    $baseline = git show v1.0:src/engine.rs
    if ($LASTEXITCODE) { throw 'Cannot read v1.0 engine' }
    [IO.File]::WriteAllLines((Join-Path $dir previous.rs), [string[]]$baseline)
    Copy-Item crates/caro-expert-core/src/engine.rs (Join-Path $dir current.rs)
    Copy-Item crates/caro-expert-core/src/board.rs,tools/depth-match.rs $dir
    rustc --edition 2024 -O (Join-Path $dir depth-match.rs) -o (Join-Path $dir match.exe)
    if ($LASTEXITCODE) { throw 'Benchmark compilation failed' }
    & (Join-Path $dir match.exe) | Tee-Object -FilePath (Join-Path $dir results.csv)
    if ($LASTEXITCODE) { throw 'Tournament failed' }
} finally { Pop-Location }
