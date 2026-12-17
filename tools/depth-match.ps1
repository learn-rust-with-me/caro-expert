$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $dir = New-Item -ItemType Directory -Force target/depth-match
    $baseline = git show v1.0:src/engine.rs
    if ($LASTEXITCODE) { throw 'Cannot read v1.0 engine' }
    [IO.File]::WriteAllLines((Join-Path $dir previous.rs), [string[]]$baseline)
    Copy-Item src/engine.rs (Join-Path $dir current.rs)
    Copy-Item src/board.rs,tools/depth-match.rs $dir
    rustc --edition 2024 -O target/depth-match/depth-match.rs -o target/depth-match/match.exe
    if ($LASTEXITCODE) { throw 'Benchmark compilation failed' }
    & target/depth-match/match.exe | Tee-Object -FilePath target/depth-match/results.csv
    if ($LASTEXITCODE) { throw 'Tournament failed' }
} finally { Pop-Location }
