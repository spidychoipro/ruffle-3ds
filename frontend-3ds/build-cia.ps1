param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if (-not $env:DEVKITPRO) { $env:DEVKITPRO = 'C:/devkitPro' }
if (-not $env:DEVKITARM) { $env:DEVKITARM = Join-Path $env:DEVKITPRO 'devkitARM' }
$env:PATH = (Join-Path $env:DEVKITARM 'bin') + ';' + (Join-Path $env:DEVKITPRO 'tools/bin') + ';' + $env:PATH
$release = Join-Path $repo 'target/armv6k-nintendo-3ds/release'
$dist = Join-Path $PSScriptRoot 'dist'
$tools = Join-Path $env:DEVKITPRO 'tools/bin'
Push-Location $repo
try {
    if (-not $SkipBuild) {
        & cargo +nightly 3ds build --release -p ruffle_3ds
        if ($LASTEXITCODE -ne 0) { throw '3DS compilation failed' }
    }
    $elf = Get-Item -LiteralPath (Join-Path $release 'ruffle_3ds.elf')
    $latest = Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'src') -File |
        Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
    if ($latest.LastWriteTimeUtc -gt $elf.LastWriteTimeUtc) {
        throw 'ELF is older than frontend source. Build again without -SkipBuild.'
    }
    & (Join-Path $tools 'bannertool.exe') makesmdh -s 'Ruffle 3DS' -l 'Ruffle 3DS (unofficial port)' -p 'Ruffle contributors' -i (Join-Path $dist 'icon.png') -o (Join-Path $dist 'ruffle_3ds.smdh')
    if ($LASTEXITCODE -ne 0) { throw 'SMDH generation failed' }
    & (Join-Path $tools 'bannertool.exe') makebanner -i (Join-Path $dist 'banner.png') -a (Join-Path $dist 'silence.wav') -o (Join-Path $dist 'banner.bnr')
    if ($LASTEXITCODE -ne 0) { throw 'Banner generation failed' }
# Patch generated RSF to unlock New 3DS 124MB RAM instead of 64MB Legacy limit
$genRsf = "C:\Users\swpar\Projects\ruffle\target\armv6k-nintendo-3ds\release\ruffle_3ds.generated.rsf"
if (Test-Path $genRsf) {
    (Get-Content $genRsf -Raw) -replace 'SystemModeExt\s*:\s*Legacy', 'SystemModeExt                 : 124MB' | Set-Content $genRsf -Encoding UTF8
    Write-Host "[OK] RSF 메모리 한도를 Legacy(64MB) -> 124MB로 확장했습니다." -ForegroundColor Green
}
    # makerom builds the complete IVFC container from a directory. The devkitPro
    # mkromfs3ds output is only its inner level, not a valid -romfs input.
    $romfsDir = (Join-Path $PSScriptRoot 'romfs').Replace('\', '/')
    $runtimeRsf = Join-Path $release 'ruffle_3ds.generated.rsf'
    $settings = Get-Content -LiteralPath (Join-Path $dist 'ruffle_3ds.rsf') -Raw
    $settings += "`nRomFs:`n  RootPath: `"$romfsDir`"`n"
    [System.IO.File]::WriteAllText($runtimeRsf, $settings, [System.Text.UTF8Encoding]::new($false))
    $pending = Join-Path $release 'ruffle_3ds.building.cia'
    & (Join-Path $tools 'makerom.exe') -f cia -o $pending -elf $elf.FullName -rsf $runtimeRsf -icon (Join-Path $dist 'ruffle_3ds.smdh') -banner (Join-Path $dist 'banner.bnr') -target t
    if ($LASTEXITCODE -ne 0) { throw 'CIA packaging failed' }
    Move-Item -LiteralPath $pending -Destination (Join-Path $release 'ruffle_3ds.cia') -Force
    Get-FileHash -LiteralPath (Join-Path $release 'ruffle_3ds.elf'), (Join-Path $release 'ruffle_3ds.3dsx'), (Join-Path $release 'ruffle_3ds.cia')
} finally { Pop-Location }
