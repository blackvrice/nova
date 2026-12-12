$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$smokeRoot = Join-Path $repoRoot ('target/windows-release-' + [Guid]::NewGuid().ToString('N'))
$installRoot = Join-Path $smokeRoot 'install'
$releaseRoot = Join-Path $smokeRoot 'release'
New-Item -ItemType Directory -Path $releaseRoot | Out-Null

Push-Location -LiteralPath $repoRoot
try {
    cargo install --locked --offline --path crates/nova-cli --root $installRoot --target-dir target
    if ($LASTEXITCODE -ne 0) { throw 'Offline Nova installation failed' }

    $novaBinary = Join-Path $installRoot 'bin/nova.exe'
    $releaseBinary = Join-Path $releaseRoot 'nova.exe'
    $versionPath = Join-Path $releaseRoot 'version.json'
    Copy-Item -LiteralPath $novaBinary -Destination $releaseBinary
    & $novaBinary version --format json | Set-Content -LiteralPath $versionPath -Encoding utf8NoBOM
    if ($LASTEXITCODE -ne 0) { throw 'Installed Nova version query failed' }
    $installedVersion = Get-Content -LiteralPath $versionPath -Raw | ConvertFrom-Json
    if ($installedVersion.native_host -ne 'x86_64-pc-windows-msvc') {
        throw "Unexpected installed native host $($installedVersion.native_host)"
    }
    $checkEntries = foreach ($name in @('nova.exe', 'version.json')) {
        $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $releaseRoot $name)).Hash.ToLowerInvariant()
        "$digest  $name"
    }
    $checksumFile = Join-Path $releaseRoot 'SHA256SUMS'
    $checkEntries | Set-Content -LiteralPath $checksumFile -Encoding ascii

    $hello = Join-Path $repoRoot 'examples/hello.nova'
    Push-Location -LiteralPath $smokeRoot
    try {
        $output = & $novaBinary run $hello --profile release
        if ($LASTEXITCODE -ne 0 -or $output -ne 'Hello, Nova') {
            throw "Installed Nova smoke test failed with output '$output'"
        }
    } finally {
        Pop-Location
    }

    cargo uninstall --offline --root $installRoot nova-cli
    if ($LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath $novaBinary)) {
        throw 'Offline Nova uninstall did not remove the installed executable'
    }
    foreach ($entry in (Get-Content -LiteralPath $checksumFile)) {
        $expected, $name = $entry -split '  ', 2
        $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $releaseRoot $name)).Hash.ToLowerInvariant()
        if ($digest -ne $expected) { throw "Checksum mismatch for $name" }
    }
    Write-Output "Verified Windows release files at $releaseRoot"
} finally {
    Pop-Location
}
