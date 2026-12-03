# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Taktloft on Windows from any folder: name what you want, and everything it needs is
# built first, each step once. build.sh is the same for Linux; keep the two in step. Takes the
# same targets and options. Works in Windows PowerShell 5.1 and PowerShell 7. CI calls these
# scripts too (.github/workflows/ci.yml, release.yml).
#
#   .\build.ps1 desktop               # UI, then the desktop app
#   .\build.ps1 installer             # UI and sounds, then the setup program (NSIS)
#   .\build.ps1 check                 # everything that must pass before a merge (CLAUDE.md)
#   .\build.ps1 --help                # all targets and options
#
# If scripts are blocked: powershell -ExecutionPolicy Bypass -File build.ps1 desktop

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
Set-Location $root

function Show-Usage {
    @'
Usage: .\build.ps1 [OPTIONS] TARGET...

Targets (each builds what it needs first):
  ui          npm dependencies, type check and build of ui\ (ui\dist)
  handbook    the user handbook (handbook\dist), with every link checked
  sounds      download the SoundFont and drum kit into apps\desktop\sounds when missing
              (checked against their SHA-256; needs Git Bash, the kit needs gh), and
              copy them next to the app in target\<profile>\sounds
  desktop     the desktop app, target\<profile>\taktloft-desktop.exe      needs: ui
  installer   the setup program for Windows (NSIS), with the SoundFont and
              drum kit inside                                               needs: ui, sounds
  tools       the developer tools in tools\ (gpstat, devserver, ...)
  fmt         cargo fmt (with --ci: only check)
  clippy      cargo clippy on the workspace, warnings are errors            needs: ui
  test        cargo test on the workspace (imports bench\corpus too)        needs: ui
  docgen      the handbook's generated pages are current, and app changes
              since --base come with handbook changes or a Docs: trailer
  deny        cargo deny check: licences and security advisories
  uitest      browser tests against tools\devserver: keyboard layouts, the
              page view and downloads (needs Chrome or Edge)                needs: ui

Groups:
  all         ui handbook desktop
  check       fmt clippy test docgen deny uitest: what must pass before a merge
  ci          what the Linux CI job runs: check and handbook, without deny

Options:
  --debug           debug instead of release build (desktop, installer, tools, sounds)
  --ci              always run npm ci, and only check formatting (default when CI=true)
  --bundles LIST    installer formats (default: nsis)
  --version X.Y.Z   version number of the installers (default: tauri.conf.json)
  --no-kit          leave out the drum kit (sounds, installer)
  --base REF        compare against REF for the Docs: trailer check (default: origin/main)
  -h, --help        this help

Options also work with one dash (-debug, -bundles nsis).
'@ | Write-Host
}

# --- Options ---------------------------------------------------------------------------

$profileName = 'release'
$ci = $env:CI -eq 'true'
$bundles = 'nsis'
$version = ''
$noKit = $false
$base = 'origin/main'
$targets = @()

$known = @('ui', 'handbook', 'sounds', 'desktop', 'installer', 'tools', 'fmt', 'clippy', 'test',
    'docgen', 'deny', 'uitest', 'all', 'check', 'ci')
$groups = @('all', 'check', 'ci')

function Get-OptionValue([int]$i, [string]$name) {
    if ($i + 1 -ge $script:argv.Count) {
        Write-Host "build.ps1: $name needs a value" -ForegroundColor Red
        exit 2
    }
    return $script:argv[$i + 1]
}

$script:argv = @($args)
for ($i = 0; $i -lt $argv.Count; $i++) {
    $a = [string]$argv[$i]
    switch -regex ($a) {
        '^--?debug$' { $profileName = 'debug'; break }
        '^--?ci$' { $ci = $true; break }
        '^--?bundles$' { $bundles = Get-OptionValue $i $a; $i++; break }
        '^--?version$' { $version = Get-OptionValue $i $a; $i++; break }
        '^--?no-kit$' { $noKit = $true; break }
        '^--?base$' { $base = Get-OptionValue $i $a; $i++; break }
        '^(-h|--help|-\?)$' { Show-Usage; exit 0 }
        '^-' { Write-Host "build.ps1: unknown option $a (see --help)" -ForegroundColor Red; exit 2 }
        default {
            if ($known -notcontains $a) {
                Write-Host "build.ps1: unknown target '$a' (see --help)" -ForegroundColor Red
                exit 2
            }
            $targets += $a
        }
    }
}

if ($targets.Count -eq 0) {
    Show-Usage
    exit 2
}

$cargoProfile = @()
if ($profileName -eq 'release') { $cargoProfile = @('--release') }
$out = Join-Path $root "target\$profileName"

# --- Helpers -----------------------------------------------------------------------------

$summary = New-Object System.Collections.Generic.List[string]

function Write-Step([string]$text) {
    Write-Host ''
    Write-Host "== $text" -ForegroundColor Cyan
}

# Runs a program and stops the build when it fails (Windows PowerShell doesn't on its own).
function Invoke-Native([string]$exe, [string[]]$arguments) {
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$exe $($arguments -join ' ') failed (exit code $LASTEXITCODE)"
    }
}

# Runs a program in a folder of the repository.
function Invoke-NativeIn([string]$dir, [string]$exe, [string[]]$arguments) {
    Push-Location (Join-Path $root $dir)
    try { Invoke-Native $exe $arguments } finally { Pop-Location }
}

# npm ci only when node_modules is missing or older than package-lock.json (npm writes
# node_modules\.package-lock.json on every install), or always with --ci.
function Install-NpmDeps([string]$dir) {
    $lock = Join-Path $root "$dir\package-lock.json"
    $installed = Join-Path $root "$dir\node_modules\.package-lock.json"
    $stale = (-not (Test-Path $installed)) -or
        ((Get-Item $lock).LastWriteTime -gt (Get-Item $installed).LastWriteTime)
    if ($ci -or $stale) {
        Invoke-NativeIn $dir 'npm.cmd' @('ci', '--no-audit', '--no-fund')
    } else {
        Write-Host "$dir\node_modules is up to date (npm ci skipped)"
    }
}

# Git's own bash, not WSL's (C:\Windows\System32\bash.exe), for apps\desktop\scripts\*.sh.
function Find-GitBash {
    $git = Get-Command git -ErrorAction SilentlyContinue
    $candidates = @()
    if ($git) {
        $dir = Split-Path $git.Source
        for ($k = 0; $k -lt 3; $k++) {
            $dir = Split-Path $dir
            if ($dir) { $candidates += (Join-Path $dir 'bin\bash.exe') }
        }
    }
    $candidates += "$env:ProgramFiles\Git\bin\bash.exe"
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) { return $c }
    }
    throw 'Git Bash not found (it comes with Git for Windows)'
}

function Find-Chromium {
    if ($env:CHROMIUM) { return $env:CHROMIUM }
    $candidates = @(
        "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
        "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
        "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe",
        "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
        "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { return $c }
    }
    throw 'No Chrome or Edge found; set CHROMIUM to its path'
}

# Starts a fresh devserver (each test changes the song), runs one browser test against it.
# $extra goes to the devserver.
function Invoke-BrowserTest([string]$script, [int]$port, [string]$chromium, [string[]]$extra = @()) {
    $serverArgs = @('--port', "$port", '--ui', 'ui/dist') + $extra
    if (Test-Path 'apps\desktop\sounds\MuseScore_General.sf3') {
        $serverArgs += @('--soundfont', 'apps/desktop/sounds/MuseScore_General.sf3')
    }
    $server = Start-Process -FilePath (Join-Path $root 'target\debug\devserver.exe') `
        -ArgumentList $serverArgs -WorkingDirectory $root -NoNewWindow -PassThru
    try {
        $up = $false
        for ($k = 0; $k -lt 60 -and -not $up; $k++) {
            try {
                Invoke-WebRequest "http://127.0.0.1:$port/" -UseBasicParsing -TimeoutSec 2 | Out-Null
                $up = $true
            } catch {
                Start-Sleep -Milliseconds 500
            }
        }
        if (-not $up) { throw "devserver did not start on port $port" }
        $env:CHROMIUM = $chromium
        Invoke-NativeIn 'ui' 'node' @("scripts/$script", "http://127.0.0.1:$port/")
    } finally {
        Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
    }
}

# --- Targets -----------------------------------------------------------------------------

function Get-Deps([string]$t) {
    switch ($t) {
        { @('clippy', 'test', 'uitest') -contains $_ } { return @('ui') }
        { @('desktop', 'installer') -contains $_ } { return @('ui', 'sounds') }
        'all' { return @('ui', 'handbook', 'desktop') }
        'check' { return @('fmt', 'clippy', 'test', 'docgen', 'deny', 'uitest') }
        'ci' { return @('ui', 'handbook', 'fmt', 'clippy', 'test', 'docgen', 'uitest') }
    }
    return @()
}

function Invoke-Target([string]$t) {
    switch ($t) {
        'ui' {
            Install-NpmDeps 'ui'
            Invoke-NativeIn 'ui' 'npm.cmd' @('run', 'build')
        }
        'handbook' {
            Install-NpmDeps 'handbook'
            Invoke-NativeIn 'handbook' 'npm.cmd' @('run', 'build')
        }
        'sounds' {
            $fetchArgs = @('apps/desktop/scripts/fetch-sounds.sh')
            if ($noKit) { $fetchArgs += '--no-kit' }
            Invoke-Native (Find-GitBash) $fetchArgs
            $dest = Join-Path $out 'sounds'
            New-Item -ItemType Directory -Force $dest | Out-Null
            Get-ChildItem 'apps\desktop\sounds' -File |
                Where-Object { $_.Extension -in '.sf3', '.zip' } |
                ForEach-Object {
                    $target = Join-Path $dest $_.Name
                    $same = (Test-Path $target) -and ((Get-Item $target).Length -eq $_.Length) -and
                        ((Get-FileHash $target).Hash -eq (Get-FileHash $_.FullName).Hash)
                    if (-not $same) { Copy-Item $_.FullName $target }
                }
            Write-Host "Sounds next to the app: $dest"
        }
        'desktop' {
            Invoke-Native 'cargo' (@('build') + $cargoProfile + @('-p', 'taktloft-desktop'))
            Write-Host "App: $out\taktloft-desktop.exe"
        }
        'installer' {
            Install-NpmDeps 'apps\desktop'
            $tauriArgs = @('tauri', 'build', '--config', 'tauri.bundle.json')
            if ($version) {
                # A file, not inline JSON: Windows PowerShell drops the quotes in arguments.
                $versionFile = Join-Path $root 'target\tauri.version.json'
                New-Item -ItemType Directory -Force (Split-Path $versionFile) | Out-Null
                Set-Content -Path $versionFile -Value "{`"version`": `"$version`"}" -Encoding ASCII
                $tauriArgs += @('--config', $versionFile)
            }
            $tauriArgs += @('--bundles', $bundles)
            if ($profileName -eq 'debug') { $tauriArgs += '--debug' }
            Invoke-NativeIn 'apps\desktop' 'npx.cmd' $tauriArgs
            Write-Host "Installers in $out\bundle\"
        }
        'tools' {
            $packages = @()
            Get-ChildItem 'tools' -Directory | ForEach-Object { $packages += @('-p', $_.Name) }
            Invoke-Native 'cargo' (@('build') + $cargoProfile + $packages)
        }
        'fmt' {
            if ($ci) { Invoke-Native 'cargo' @('fmt', '--all', '--check') }
            else { Invoke-Native 'cargo' @('fmt', '--all') }
        }
        'clippy' { Invoke-Native 'cargo' @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings') }
        'test' { Invoke-Native 'cargo' @('test', '--workspace') }
        'docgen' {
            Invoke-Native 'cargo' @('run', '-q', '-p', 'docgen', '--', 'check')
            Invoke-Native 'cargo' @('run', '-q', '-p', 'docgen', '--', 'trailers', $base, 'HEAD')
        }
        'deny' { Invoke-Native 'cargo' @('deny', 'check') }
        'uitest' {
            $chromium = Find-Chromium
            Invoke-Native 'cargo' @('build', '-p', 'devserver')
            Invoke-BrowserTest 'keyboard.mjs' 8317 $chromium
            Invoke-BrowserTest 'pageview.mjs' 8326 $chromium
            Invoke-BrowserTest 'downloads.mjs' 8327 $chromium @('--demo', '--fake-downloads')
            Invoke-BrowserTest 'audioexport.mjs' 8328 $chromium @('--demo')
        }
    }
}

# --- Run ---------------------------------------------------------------------------------

$done = @{}
function Invoke-Visit([string]$t) {
    if ($done.ContainsKey($t)) { return }
    $done[$t] = $true
    foreach ($d in (Get-Deps $t)) { Invoke-Visit $d }
    if ($groups -contains $t) { return }
    Write-Step $t
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    Invoke-Target $t
    $summary.Add(('{0,-10} {1,4}s' -f $t, [int]$watch.Elapsed.TotalSeconds))
}

try {
    foreach ($t in $targets) { Invoke-Visit $t }
} catch {
    Write-Host ''
    Write-Host "build.ps1: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

Write-Step 'done'
$summary | ForEach-Object { Write-Host $_ }
