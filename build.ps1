# Build everything the Studio installer carries, the way the release workflow
# (.github/workflows/release.yml) does:
#
#   1. the daemon, frozen with PyInstaller        -> dist\openrazer-win.exe
#   2. the Chroma stand-in DLL, 64- and 32-bit    -> studio\target\chroma\
#   3. OpenRazer Studio                           -> studio\target\release\openrazer-studio.exe
#   4. the installer, with 1 and 3 inside it      -> dist\openrazer-studio-setup.exe
#
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File build.ps1
# or double-click build.bat.
#
# Needs: Python 3.9+ (3.12 is what releases use), rustup, and the Visual Studio
# Build Tools with the "Desktop development with C++" workload (the MSVC
# linker and Windows SDK).
#
# Options:
#   -Python <path>   the Python to make the venv with (default: py -3, then python)
#   -SkipDaemon      reuse dist\openrazer-win.exe from an earlier run
#   -SkipChecks      do not run the built programs' self-tests
#   -CopyTo <folder> also put the installer there (default: your Desktop)
#   -NoCopy          leave the installer in dist\ only
#
# Kept ASCII-only: Windows PowerShell 5.1 reads a script without a BOM in the
# ANSI code page.

[CmdletBinding()]
param(
    [string]$Python = '',
    [switch]$SkipDaemon,
    [switch]$SkipChecks,
    [string]$CopyTo = '',
    [switch]$NoCopy
)

$ErrorActionPreference = 'Stop'
$Root = $PSScriptRoot
$Studio = Join-Path $Root 'studio'
$Dist = Join-Path $Root 'dist'
$Venv = Join-Path $Root '.venv'
$VenvPython = Join-Path $Venv 'Scripts\python.exe'
$Started = Get-Date

function Step([string]$Text) {
    Write-Host ''
    Write-Host "==> $Text" -ForegroundColor Cyan
}

# Run a program and stop the build if it fails: $ErrorActionPreference does
# not cover native programs' exit codes in Windows PowerShell.
function Run([string]$Exe, [string[]]$Arguments) {
    Write-Host "    $Exe $($Arguments -join ' ')" -ForegroundColor DarkGray
    & $Exe @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "'$Exe $($Arguments -join ' ')' failed with exit code $LASTEXITCODE"
    }
}

function Need([string]$Command, [string]$Hint) {
    if (-not (Get-Command $Command -ErrorAction SilentlyContinue)) {
        throw "$Command was not found. $Hint"
    }
}

try {
    Need 'cargo' 'Install Rust from https://rustup.rs and open a new terminal.'
    Need 'rustup' 'Install Rust from https://rustup.rs and open a new terminal.'
    New-Item -ItemType Directory -Force $Dist | Out-Null

    # -- 1. The daemon ----------------------------------------------------------
    $Daemon = Join-Path $Dist 'openrazer-win.exe'
    if ($SkipDaemon) {
        if (-not (Test-Path $Daemon)) { throw "-SkipDaemon given, but there is no $Daemon to reuse." }
        Step "Reusing the daemon in $Daemon"
    } else {
        if (-not (Test-Path $VenvPython)) {
            Step "Creating the Python environment in $Venv"
            # Not the bare "python" first: on a fresh Windows that can be the
            # Microsoft Store alias, which opens the Store instead.
            if ($Python) {
                Run $Python @('-m', 'venv', $Venv)
            } elseif (Get-Command 'py' -ErrorAction SilentlyContinue) {
                Run 'py' @('-3', '-m', 'venv', $Venv)
            } else {
                Need 'python' 'Install Python from https://www.python.org, or pass -Python <path to python.exe>.'
                Run 'python' @('-m', 'venv', $Venv)
            }
        }
        Step 'Installing openrazer-win and PyInstaller into the environment'
        Push-Location $Root
        try {
            Run $VenvPython @('-m', 'pip', 'install', '--upgrade', 'pip')
            # A regular install, not an editable one: PyInstaller cannot follow
            # imports through an editable install (see release.yml).
            Run $VenvPython @('-m', 'pip', 'install', '.[ble]', 'pyinstaller==6.22.3')
            Step 'Freezing the daemon with PyInstaller'
            Run $VenvPython @('-m', 'PyInstaller', '--clean', '--noconfirm', 'packaging/openrazer-win.spec')
        } finally {
            Pop-Location
        }
        if (-not $SkipChecks) {
            Step 'Checking the daemon starts'
            Run $Daemon @('--version')
        }
    }

    Push-Location $Studio
    try {
        # -- Rust toolchain -----------------------------------------------------
        Step 'Installing the pinned Rust toolchain (studio\rust-toolchain.toml)'
        # No self-update here: rustup goes on replacing its own files in
        # .cargo\bin after it returns, and the cargo started next collides with
        # it ("could not remove rustup-init.exe: Access is denied"). Update
        # rustup on its own with "rustup self update".
        Run 'rustup' @('toolchain', 'install', '--no-self-update')

        # -- 2. The Chroma stand-in DLL ------------------------------------------
        Step 'Building the Chroma DLL, 64-bit'
        Run 'cargo' @('build', '--release', '--locked', '-p', 'openrazer-chroma')
        Step 'Building the Chroma DLL, 32-bit'
        Run 'cargo' @('build', '--release', '--locked', '-p', 'openrazer-chroma', '--target', 'i686-pc-windows-msvc')
        $Chroma = Join-Path $Studio 'target\chroma'
        New-Item -ItemType Directory -Force $Chroma | Out-Null
        Copy-Item 'target\release\rzchromasdk.dll' (Join-Path $Chroma 'RzChromaSDK64.dll') -Force
        Copy-Item 'target\i686-pc-windows-msvc\release\rzchromasdk.dll' (Join-Path $Chroma 'RzChromaSDK.dll') -Force

        # -- 3. Studio -------------------------------------------------------------
        Step 'Building OpenRazer Studio'
        $env:OPENRAZER_STUDIO_CHROMA = $Chroma
        Run 'cargo' @('build', '--release', '--locked', '-p', 'openrazer-studio')

        # -- 4. The installer ------------------------------------------------------
        Step 'Building the installer'
        $Payload = Join-Path $Studio 'target\payload'
        New-Item -ItemType Directory -Force $Payload | Out-Null
        Copy-Item 'target\release\openrazer-studio.exe' $Payload -Force
        Copy-Item $Daemon $Payload -Force
        $env:OPENRAZER_STUDIO_PAYLOAD = $Payload
        Run 'cargo' @('build', '--release', '--locked', '-p', 'openrazer-studio-setup')
        $Setup = Join-Path $Studio 'target\release\openrazer-studio-setup.exe'

        if (-not $SkipChecks) {
            Step 'Checking the installer has the programs inside it'
            # Only the self-test: it does not install anything.
            $check = Start-Process -FilePath $Setup -ArgumentList '--self-test' -Wait -PassThru
            if ($check.ExitCode -ne 0) { throw 'The installer self-test failed: it has no programs inside it.' }
        }
        Copy-Item $Setup $Dist -Force
        if (-not $NoCopy) {
            # The Desktop as Windows has it, which may be in OneDrive.
            if (-not $CopyTo) { $CopyTo = [Environment]::GetFolderPath('Desktop') }
            Step "Copying the installer to $CopyTo"
            New-Item -ItemType Directory -Force $CopyTo | Out-Null
            Copy-Item $Setup $CopyTo -Force
        }
    } finally {
        Pop-Location
        Remove-Item Env:OPENRAZER_STUDIO_CHROMA -ErrorAction SilentlyContinue
        Remove-Item Env:OPENRAZER_STUDIO_PAYLOAD -ErrorAction SilentlyContinue
    }

    $minutes = [math]::Round(((Get-Date) - $Started).TotalMinutes, 1)
    Write-Host ''
    Write-Host "Done in $minutes min." -ForegroundColor Green
    Write-Host "  Installer: $(Join-Path $Dist 'openrazer-studio-setup.exe')"
    if (-not $NoCopy) { Write-Host "             $(Join-Path $CopyTo 'openrazer-studio-setup.exe')" }
    Write-Host "  Daemon:    $Daemon"
    Write-Host "  Studio:    $(Join-Path $Studio 'target\release\openrazer-studio.exe')"
    Write-Host "  Chroma:    $(Join-Path $Studio 'target\chroma')"
    exit 0
} catch {
    Write-Host ''
    Write-Host "Build failed: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
