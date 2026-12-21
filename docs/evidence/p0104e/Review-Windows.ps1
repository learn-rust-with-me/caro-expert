# Read-only Windows x64 host snapshot. Neither package binary is executed.
param(
    [string]$Reference = (Join-Path $PSScriptRoot '../p0104d')
)
$ErrorActionPreference = 'Stop'
if (-not [Environment]::Is64BitProcess -or $env:OS -ne 'Windows_NT') {
    throw 'Use a 64-bit shell on Windows'
}
$manifest = Join-Path $PSScriptRoot '../../../tools/Cargo.toml'
$baseline = Join-Path $Reference 'native.json'
$inputHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $baseline).Hash
if ($inputHash -ne '85f4885defa83d3adde62a7e4c0a30c887733b56ffb8ab10936e367332578fb4') {
    throw 'Expected the original P010.4d native.json bytes, including LF endings'
}
$lines = & cargo run --quiet --locked --manifest-path $manifest --bin windows-static -- $baseline
if ($LASTEXITCODE -ne 0) { throw 'PE reader failed' }
$evidence = ($lines -join [Environment]::NewLine) | ConvertFrom-Json
$members = @(
    foreach ($entry in $evidence.sha256.PSObject.Properties) {
        if ($entry.Name -notmatch '^[a-z0-9_.-]+\.dll$') { throw 'Unexpected DLL name' }
        $path = Join-Path "$env:SystemRoot\System32" $entry.Name
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
        if ($hash -ne $entry.Value) { throw 'Provider changed during import walk' }
        $signature = Get-AuthenticodeSignature -LiteralPath $path
        $version = (Get-Item -LiteralPath $path).VersionInfo.FileVersion
        if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $hash) { throw 'Provider changed during verification' }
        [pscustomobject]@{
            name = $entry.Name
            version = $version
            sha256 = $hash.ToLowerInvariant()
            status = [string]$signature.Status
            microsoft = [bool]($signature.SignerCertificate.Subject -match 'O=Microsoft Corporation')
            type = [string]$signature.SignatureType
        }
    }
)
[pscustomobject]@{
    scope = 'Existing x64 review host only. Regular imports and forwarded exports. No CVE disposition.'
    checked_utc = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
    native_sha256 = $inputHash.ToLowerInvariant()
    providers = $members.Count
    valid_microsoft = @($members | Where-Object { $_.status -eq 'Valid' -and $_.microsoft }).Count
    catalog = @($members | Where-Object { $_.type -eq 'Catalog' }).Count
    authenticode = @($members | Where-Object { $_.type -eq 'Authenticode' }).Count
    direct = $evidence.direct
    forwarders = $evidence.forwarders
    requests = $evidence.requests
    unresolved = $evidence.unresolved_count
    api_hosts = $evidence.api_hosts
    vcruntime = $members | Where-Object { $_.name -eq 'vcruntime140.dll' }
    clean_runtime = 'NOT_RUN'
    host_advisories = 'NOT_ASSESSED'
} | ConvertTo-Json -Depth 6
