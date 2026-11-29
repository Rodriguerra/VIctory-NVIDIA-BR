# Build Super-Foxhound (victory.exe) with Profile-Guided Optimization (PGO) + Fat LTO + native CPU tuning.
# Usage:
#   .\scripts\build-pgo.ps1 -Phase all -Exe "C:\path\to\game_scarlett_master.exe"
#   .\scripts\build-pgo.ps1 -Phase gen     # Step 1 only: build instrumented victory.exe
#   .\scripts\build-pgo.ps1 -Phase use     # Step 2 only: merge .profraw from last run and build final PGO victory.exe
param(
    [ValidateSet('all', 'gen', 'use')][string]$Phase = 'all',
    [string]$Exe = $env:VICTORY_EXE,
    [string]$Cpu = 'native'
)
# Do NOT use 'Stop' globally in Windows PowerShell 5.1: native stderr (cargo/tracing via 2>&1)
# turns into a terminating NativeCommandError. We check $LASTEXITCODE explicitly instead.
$ErrorActionPreference = 'Continue'
$repo = Split-Path $PSScriptRoot -Parent
$pgoDir = Join-Path $repo 'target\pgo-data'
$merged = Join-Path $pgoDir 'merged.profdata'

function Find-LlvmProfdata {
    $sysroot = (& rustc --print sysroot).Trim()
    $hostTriple = (& rustc -vV | Select-String '^host:').ToString().Split(':')[1].Trim()
    $candidate = Join-Path $sysroot "lib\rustlib\$hostTriple\bin\llvm-profdata.exe"
    if (-not (Test-Path $candidate)) {
        Write-Host 'Installing rustup component llvm-tools...'
        & rustup component add llvm-tools | Out-Host
    }
    if (-not (Test-Path $candidate)) { throw "llvm-profdata.exe not found at $candidate" }
    return $candidate
}

if ($Phase -in 'all', 'gen') {
    New-Item -ItemType Directory -Force $pgoDir | Out-Null
    Get-ChildItem $pgoDir -Filter '*.profraw' -ErrorAction SilentlyContinue | Remove-Item -Force
    Write-Host "[PGO 1/3] Building instrumented victory.exe (-C target-cpu=$Cpu -Cprofile-generate + pgo-gen flush)..."
    Push-Location $repo
    try {
        $env:RUSTFLAGS = "-C target-cpu=$Cpu -Cprofile-generate=$pgoDir"
        # Thin LTO + 16 CGUs only for the temporary instrumented binary (5x faster build; Step 3 uses full Fat LTO + CGU=1).
        $env:CARGO_PROFILE_RELEASE_LTO = 'thin'
        $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
        & cargo build --release --locked -p victory --features pgo-gen
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } finally {
        Remove-Item Env:RUSTFLAGS, Env:CARGO_PROFILE_RELEASE_LTO, Env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS -ErrorAction SilentlyContinue
        Pop-Location
    }
    if ($Phase -eq 'all') {
        if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) {
            throw "Provide -Exe 'C:\path\to\game_scarlett_master.exe' (or set `$env:VICTORY_EXE) when using -Phase all."
        }
        Write-Host ''
        Write-Host '[PGO 2/3] Launching title for profiling.'
        Write-Host '          Play for 1-2 minutes, then CLOSE the game window normally.'
        Write-Host ''
        & (Join-Path $PSScriptRoot 'play-foxhound.ps1') -Exe $Exe -Build release -SeriesS -Dlss quality -NoFrameGenReady -Fps 60 -IgnoreMenu
    }
}

if ($Phase -in 'all', 'use') {
    $raw = Get-ChildItem $pgoDir -Filter '*.profraw' -ErrorAction SilentlyContinue
    if ($raw -and $raw.Count -gt 0) {
        $profdata = Find-LlvmProfdata
        Write-Host "[PGO 3/3] Merging $($raw.Count) profile file(s) with llvm-profdata..."
        & $profdata merge -o $merged $pgoDir
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } elseif (Test-Path $merged) {
        Write-Host "[PGO 3/3] Reusing existing $merged..."
    } else {
        throw "No .profraw or merged.profdata found in $pgoDir. Run with -Phase gen and play for 1-2 minutes first."
    }

    Write-Host "[PGO 3/3] Building final PGO + Fat LTO + $Cpu victory.exe..."
    Push-Location $repo
    try {
        $env:RUSTFLAGS = "-C target-cpu=$Cpu -Cprofile-use=$merged"
        & cargo build --release --locked -p victory
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    } finally {
        Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
        Pop-Location
    }
    Write-Host ''
    Write-Host "DONE! Final PGO + Fat LTO + $Cpu binary ready at: $(Join-Path $repo 'target\release\victory.exe')"
}
