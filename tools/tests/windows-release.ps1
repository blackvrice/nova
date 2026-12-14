param([string]$EvidenceDirectory)
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$smokeRoot = Join-Path $repoRoot ('target/windows-release-' + [Guid]::NewGuid().ToString('N'))
$installRoot = Join-Path $smokeRoot 'install'
$releaseRoot = Join-Path $smokeRoot 'release'
New-Item -ItemType Directory -Path $releaseRoot | Out-Null
$archiveName = 'nova-windows-x64-msvc.zip'
$archivePath = Join-Path $smokeRoot $archiveName
$archiveChecksum = "$archivePath.sha256"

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
    Set-Content -LiteralPath $checksumFile -Value (($checkEntries -join "`n") + "`n") -Encoding ascii -NoNewline

    function New-NovaReleaseZip([string]$sourceDirectory, [string]$destination) {
        $zip = [System.IO.Compression.ZipFile]::Open($destination, [System.IO.Compression.ZipArchiveMode]::Update)
        try {
            foreach ($name in @('SHA256SUMS', 'nova.exe', 'version.json')) {
                $entry = $zip.CreateEntry($name)
                $entry.LastWriteTime = [DateTimeOffset]::new(1980, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
                $inputStream = [System.IO.File]::OpenRead((Join-Path $sourceDirectory $name))
                try {
                    $outputStream = $entry.Open()
                    try {
                        $inputStream.CopyTo($outputStream)
                    } finally {
                        $outputStream.Dispose()
                    }
                } finally {
                    $inputStream.Dispose()
                }
            }
        } finally {
            $zip.Dispose()
        }
    }
    New-NovaReleaseZip $releaseRoot $archivePath
    $repeatRoot = Join-Path $smokeRoot 'repeat'
    $repeatPath = Join-Path $smokeRoot 'repeat.zip'
    New-Item -ItemType Directory -Path $repeatRoot | Out-Null
    foreach ($name in @('version.json', 'nova.exe', 'SHA256SUMS')) {
        $copy = Join-Path $repeatRoot $name
        Copy-Item -LiteralPath (Join-Path $releaseRoot $name) -Destination $copy
        [IO.File]::SetLastWriteTimeUtc($copy, [DateTime]::UnixEpoch.AddYears(30))
    }
    New-NovaReleaseZip $repeatRoot $repeatPath
    $archiveDigest = (Get-FileHash -Algorithm SHA256 -LiteralPath $archivePath).Hash.ToLowerInvariant()
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $repeatPath).Hash -ne $archiveDigest) {
        throw 'Windows archive is not reproducible from identical release files'
    }
    Set-Content -LiteralPath $archiveChecksum -Value "$archiveDigest  $archiveName`n" -Encoding ascii -NoNewline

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
    $unpacked = Join-Path $smokeRoot 'unpacked'
    Expand-Archive -LiteralPath $archivePath -DestinationPath $unpacked
    foreach ($entry in (Get-Content -LiteralPath (Join-Path $unpacked 'SHA256SUMS'))) {
        $expected, $name = $entry -split '  ', 2
        $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $unpacked $name)).Hash.ToLowerInvariant()
        if ($digest -ne $expected) { throw "Checksum mismatch for $name" }
    }
    $unpackedBinary = Join-Path $unpacked 'nova.exe'
    Copy-Item -LiteralPath $hello -Destination (Join-Path $unpacked 'hello.nova')
    Push-Location -LiteralPath $unpacked
    try {
        $version = & $unpackedBinary version --format json
        if ($LASTEXITCODE -ne 0 -or $version -ne (Get-Content -LiteralPath 'version.json')) {
            throw 'Packaged Nova version does not match the archive metadata'
        }
        $output = & $unpackedBinary run hello.nova --profile release
        if ($LASTEXITCODE -ne 0 -or $output -ne 'Hello, Nova') {
            throw "Packaged Nova smoke test failed with output '$output'"
        }
    } finally {
        Pop-Location
    }
    if ($EvidenceDirectory) {
        New-Item -ItemType Directory -Path $EvidenceDirectory -ErrorAction Stop | Out-Null
        Copy-Item -LiteralPath $archivePath, $archiveChecksum, (Join-Path $unpacked 'version.json') -Destination $EvidenceDirectory
    }
    Write-Output "Verified Windows release archive at $archivePath"
} finally {
    Pop-Location
}
