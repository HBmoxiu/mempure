param(
    [string]$Version = "0.1.1",
    [string]$BinaryPath = "target\release\mempure.exe",
    [string]$OutDir = "dist"
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$verClean = $Version.TrimStart('v')

$absBinary = if ([System.IO.Path]::IsPathRooted($BinaryPath)) {
    (Resolve-Path $BinaryPath).Path
} else {
    (Resolve-Path (Join-Path $repoRoot $BinaryPath)).Path
}

$absOutDir = if ([System.IO.Path]::IsPathRooted($OutDir)) {
    $OutDir
} else {
    Join-Path $repoRoot $OutDir
}

New-Item -ItemType Directory -Force -Path $absOutDir | Out-Null
$absOutDir = (Resolve-Path $absOutDir).Path

$staging = Join-Path $absOutDir '_staging_portable'
if (Test-Path $staging) {
    Remove-Item -Recurse -Force $staging
}
New-Item -ItemType Directory -Force -Path $staging | Out-Null

try {
    Copy-Item $absBinary (Join-Path $staging 'mempure.exe') -Force
    Copy-Item (Join-Path $repoRoot 'README.md') (Join-Path $staging 'README.md') -Force
    Copy-Item (Join-Path $repoRoot 'README_en.md') (Join-Path $staging 'README_en.md') -Force
    Copy-Item (Join-Path $repoRoot 'LICENSE') (Join-Path $staging 'LICENSE') -Force

    $markerText = "# Delete this file to store MemPure config in %APPDATA%\MemPure instead of this folder.`n"
    [System.IO.File]::WriteAllText(
        (Join-Path $staging 'portable'),
        $markerText,
        [System.Text.UTF8Encoding]::new($false)
    )

    # Resolve 7z / NanaZip archiver
    $archiver = $null
    foreach ($candidate in @('7z', '7za', 'NanaZipC')) {
        $cmd = Get-Command $candidate -ErrorAction SilentlyContinue
        if ($cmd) {
            $archiver = $cmd.Source
            break
        }
    }
    if (-not $archiver -and (Test-Path 'C:\Program Files\7-Zip\7z.exe')) {
        $archiver = 'C:\Program Files\7-Zip\7z.exe'
    }
    if (-not $archiver) {
        throw "Could not find 7z, 7za, or NanaZipC."
    }

    $zipName = "MemPure-v$verClean-x64-portable.zip"
    $sevenZipName = "MemPure-v$verClean-x64-portable.7z"
    $setupName = "MemPure-v$verClean-x64-setup.exe"

    $zipPath = Join-Path $absOutDir $zipName
    $sevenZipPath = Join-Path $absOutDir $sevenZipName
    $setupPath = Join-Path $absOutDir $setupName

    foreach ($stale in @($zipPath, $sevenZipPath, $setupPath)) {
        if (Test-Path $stale) {
            Remove-Item -Force $stale
        }
    }

    Write-Host "Creating $zipName with $archiver..."
    & $archiver a -tzip -mx=9 $zipPath (Join-Path $staging '*')
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to create $zipName (exit code $LASTEXITCODE)."
    }

    Write-Host "Creating $sevenZipName with $archiver..."
    & $archiver a -t7z -mx=9 -ms=on $sevenZipPath (Join-Path $staging '*')
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to create $sevenZipName (exit code $LASTEXITCODE)."
    }

    # Resolve Inno Setup 6 compiler
    $iscc = $null
    $isccCmd = Get-Command 'iscc' -ErrorAction SilentlyContinue
    if ($isccCmd) {
        $iscc = $isccCmd.Source
    } else {
        foreach ($p in @(
            'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
            'C:\Program Files\Inno Setup 6\ISCC.exe',
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
        )) {
            if (Test-Path $p) {
                $iscc = $p
                break
            }
        }
    }
    if (-not $iscc) {
        throw "Could not find Inno Setup 6 (ISCC.exe)."
    }

    Write-Host "Creating $setupName with $iscc..."
    & $iscc "/DMyAppVersion=$verClean" "/DMySourceExe=$absBinary" "/DMyOutputDir=$absOutDir" (Join-Path $repoRoot 'installer\mempure.iss')
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to compile installer (exit code $LASTEXITCODE)."
    }

    # Generate SHA256SUMS.txt (UTF-8 no BOM, LF endings)
    $lines = foreach ($name in @($setupName, $zipName, $sevenZipName)) {
        $fullPath = Join-Path $absOutDir $name
        if (-not (Test-Path $fullPath)) {
            throw "Expected release artifact missing: $fullPath"
        }
        $hash = (Get-FileHash -Path $fullPath -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $name"
    }
    $sumsPath = Join-Path $absOutDir 'SHA256SUMS.txt'
    [System.IO.File]::WriteAllText(
        $sumsPath,
        ($lines -join "`n") + "`n",
        [System.Text.UTF8Encoding]::new($false)
    )

    Write-Host "Packaging complete:"
    Get-ChildItem -Path $absOutDir -File | Select-Object Name, Length | Format-Table -AutoSize
} finally {
    if (Test-Path $staging) {
        Remove-Item -Recurse -Force $staging
    }
}
