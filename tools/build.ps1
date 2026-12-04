param(
    [ValidateSet('Build', 'Test', 'Validate')][string]$Action = 'Validate',
    [int]$Jobs = 1,
    [int]$NativeJobs = 4,
    [switch]$SkipFormatCheck,
    [string[]]$LocalTestFilter
)
$ErrorActionPreference = 'Stop'
$buildRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$buildOldPath = $env:PATH
$buildOldToolchain = $env:RUSTUP_TOOLCHAIN
Push-Location $buildRoot
try {
    # Native dependencies need the MSVC dev shell and
    # MSVC Rust target so cc-rs routes assembly to ml64 (psm/stacker).
    $buildVswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    $buildVs = & $buildVswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $buildVs) { throw 'Install Visual Studio C++ build tools.' }
    $buildVsDevShell = Join-Path $buildVs 'Common7\Tools\Launch-VsDevShell.ps1'
    if (-not (Test-Path $buildVsDevShell)) { throw "VS dev shell not found: $buildVsDevShell" }
    & $buildVsDevShell -Arch amd64 -HostArch amd64 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "VS dev shell failed (exit $LASTEXITCODE)." }
    # Pin the MSVC rustc toolchain so `target.env == "msvc"`. `rustup toolchain
    # list` (no `--installed` flag) lists installed toolchains; match by exact
    # name to avoid the "(default)" suffix tripping a plain -eq.
    $buildMsvcToolchain = '1.98.0-x86_64-pc-windows-msvc'
    $buildToolchains = rustup toolchain list 2>$null
    if (-not ($buildToolchains | Where-Object { $_ -match ('(?m)^\s*' + [regex]::Escape($buildMsvcToolchain) + '\b') })) {
        throw "MSVC rustc toolchain not installed: $buildMsvcToolchain (run: rustup toolchain install $buildMsvcToolchain)."
    }
    $env:RUSTUP_TOOLCHAIN = $buildMsvcToolchain
    $env:CC = 'cl.exe'
    $env:CXX = 'cl.exe'
    if ($Action -eq 'Validate') {
        if (-not $SkipFormatCheck) {
            & cargo fmt --all -- --check
            if ($LASTEXITCODE -ne 0) { throw 'Formatting failed.' }
        }
        & cargo clippy --locked --lib --bins --test local --test core --test anyseek `
            --test memory-consolidation --test skill-workflow -j $NativeJobs -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'Clippy failed.' }
    }
    if ($Action -eq 'Build') {
        & cargo build --locked -j $Jobs
    } elseif ($LocalTestFilter) {
        # Libtest filters apply to every selected executable. Run the local target separately.
        & cargo test --locked -j $Jobs --no-fail-fast --lib --bins --test anyseek --test core `
            --test identity-layout --test memory-consolidation --test skill-workflow
        $otherTestsExitCode = $LASTEXITCODE
        & cargo test --locked -j $Jobs --test local -- @LocalTestFilter
        if ($otherTestsExitCode -ne 0 -or $LASTEXITCODE -ne 0) { throw 'Cargo tests failed.' }
    } else {
        & cargo test --locked -j $Jobs --no-fail-fast
    }
    if ($LASTEXITCODE -ne 0) { throw "Cargo $Action failed." }
} finally {
    $env:PATH = $buildOldPath
    $env:RUSTUP_TOOLCHAIN = $buildOldToolchain
    Pop-Location
}
