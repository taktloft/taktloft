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
# Each step prints one line (name, result, seconds); its full output goes to
# target\check\<step>.log. When a step fails, the lines that matter from its log are printed,
# then the log's path. --verbose (or CI=true) prints everything as it happens instead.
#
# If scripts are blocked: powershell -ExecutionPolicy Bypass -File build.ps1 desktop

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
Set-Location $root

function Show-Usage {
    @'
Usage: .\build.ps1 [OPTIONS] TARGET...

Targets (each builds what it needs first):
  ui          npm dependencies, type check, import rules and build of ui\ (ui\dist)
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
  sizecheck   file size limits (size-limits.toml); files over a limit may only shrink
  deny        cargo deny check: licences and security advisories
  reuse       reuse lint: every file has a copyright and licence (REUSE.toml; plan 4.2).
              Needs the reuse tool: pipx install reuse (or pip install --user reuse)
  uitest      browser tests against tools\devserver: keyboard layouts, the
              page view and downloads (needs Chrome or Edge)                needs: ui

Groups:
  all         ui handbook desktop
  check       fmt sizecheck clippy test docgen deny reuse uitest: what must pass before a merge
  ci          what the Linux CI job runs: check and handbook, without deny and reuse

Options:
  --debug           debug instead of release build (desktop, installer, tools, sounds)
  --ci              always run npm ci, and only check formatting (default when CI=true)
  --bundles LIST    installer formats (default: nsis)
  --version X.Y.Z   version number of the installers (default: tauri.conf.json)
  --no-kit          leave out the drum kit (sounds, installer)
  --base REF        compare against REF for the Docs: trailer check (default: origin/main)
  -v, --verbose     print each step's full output instead of one line per step (default
                    when CI=true); otherwise it goes to target\check\<step>.log
  -h, --help        this help

Options also work with one dash (-debug, -bundles nsis).
'@ | Write-Host
}

# --- Options ---------------------------------------------------------------------------

$profileName = 'release'
$ci = $env:CI -eq 'true'
$verbose = $ci
$bundles = 'nsis'
$version = ''
$noKit = $false
$base = 'origin/main'
$targets = @()

$known = @('ui', 'handbook', 'sounds', 'desktop', 'installer', 'tools', 'fmt', 'clippy', 'test',
    'docgen', 'sizecheck', 'deny', 'reuse', 'uitest', 'all', 'check', 'ci')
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
        '^(-v|--?verbose)$' { $verbose = $true; break }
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
$logDir = Join-Path $root 'target\check'
# Without --verbose: the log of the step that is running, and its notes.
$script:logFile = $null
$script:notes = New-Object System.Collections.Generic.List[string]

function Write-Step([string]$text) {
    Write-Host ''
    Write-Host "== $text" -ForegroundColor Cyan
}

# A line of a step's output: into its log, or with --verbose on the screen.
function Write-Info([string]$text) {
    if ($script:logFile) { [IO.File]::AppendAllText($script:logFile, "$text`r`n") }
    else { Write-Host $text }
}

# A result worth seeing without --verbose (where the app or installers are): printed below
# the step's line.
function Write-Note([string]$text) {
    if ($script:logFile) { $script:notes.Add($text) }
    Write-Info $text
}

# Runs a program and stops the build when it fails (Windows PowerShell doesn't on its own).
# Without --verbose its output (stdout and stderr) goes to the step's log.
function Invoke-Native([string]$exe, [string[]]$arguments) {
    if ($script:logFile) {
        # 'Continue': Windows PowerShell would otherwise stop at the first line on stderr.
        $ErrorActionPreference = 'Continue'
        $writer = New-Object System.IO.StreamWriter($script:logFile, $true)
        try {
            # Windows PowerShell turns an empty line on stderr into the exception's type name;
            # the excerpts need the empty line (it ends a diagnostic).
            & $exe @arguments 2>&1 | ForEach-Object {
                $line = "$_"
                if ($line -eq 'System.Management.Automation.RemoteException') { $line = '' }
                $writer.WriteLine($line)
            }
        } finally {
            $writer.Close()
            $ErrorActionPreference = 'Stop'
        }
    } else {
        & $exe @arguments
    }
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
        Write-Info "$dir\node_modules is up to date (npm ci skipped)"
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
    Write-Info "-- browser test $script"
    $start = @{
        FilePath = (Join-Path $root 'target\debug\devserver.exe')
        ArgumentList = $serverArgs
        WorkingDirectory = $root
        NoNewWindow = $true
        PassThru = $true
    }
    # Start-Process can't send both streams to one file; they go to the log afterwards.
    $serverLogs = @()
    if ($script:logFile) {
        $serverLogs = @("$($script:logFile).devserver.out", "$($script:logFile).devserver.err")
        $start.RedirectStandardOutput = $serverLogs[0]
        $start.RedirectStandardError = $serverLogs[1]
    }
    $server = Start-Process @start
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
        try {
            Invoke-NativeIn 'ui' 'node' @("scripts/$script", "http://127.0.0.1:$port/")
        } catch {
            Write-Info "build.ps1: browser test $script failed"
            throw
        }
    } finally {
        Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue
        $server.WaitForExit(5000) | Out-Null
        foreach ($f in $serverLogs) {
            if (Test-Path $f) {
                Get-Content $f -Encoding UTF8 | ForEach-Object { Write-Info $_ }
                Remove-Item $f -ErrorAction SilentlyContinue
            }
        }
    }
}

# --- Targets -----------------------------------------------------------------------------

function Get-Deps([string]$t) {
    switch ($t) {
        { @('clippy', 'test', 'uitest') -contains $_ } { return @('ui') }
        { @('desktop', 'installer') -contains $_ } { return @('ui', 'sounds') }
        'all' { return @('ui', 'handbook', 'desktop') }
        'check' { return @('fmt', 'sizecheck', 'clippy', 'test', 'docgen', 'deny', 'reuse', 'uitest') }
        'ci' { return @('ui', 'handbook', 'fmt', 'sizecheck', 'clippy', 'test', 'docgen', 'uitest') }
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
            Write-Note 'To view it locally, run: npm --prefix handbook run preview (do not open handbook/dist/index.html directly)'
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
            Write-Note "Sounds next to the app: $dest"
        }
        'desktop' {
            Invoke-Native 'cargo' (@('build') + $cargoProfile + @('-p', 'taktloft-desktop'))
            Write-Note "App: $out\taktloft-desktop.exe"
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
            Write-Note "Installers in $out\bundle\"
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
        # --no-fail-fast: one run lists every failing test, not just those of the first binary.
        'test' { Invoke-Native 'cargo' @('test', '--workspace', '--no-fail-fast') }
        'docgen' {
            Invoke-Native 'cargo' @('run', '-q', '-p', 'docgen', '--', 'check')
            Invoke-Native 'cargo' @('run', '-q', '-p', 'docgen', '--', 'trailers', $base, 'HEAD')
        }
        'sizecheck' { Invoke-Native 'cargo' @('run', '-q', '-p', 'sizecheck') }
        'deny' { Invoke-Native 'cargo' @('deny', 'check') }
        'reuse' {
            if (-not (Get-Command 'reuse' -ErrorAction SilentlyContinue)) {
                throw 'reuse is not installed: pipx install reuse (or pip install --user reuse)'
            }
            Invoke-Native 'reuse' @('lint')
        }
        'uitest' {
            $chromium = Find-Chromium
            Invoke-Native 'cargo' @('build', '-p', 'devserver')
            Invoke-BrowserTest 'keyboard.mjs' 8317 $chromium
            Invoke-BrowserTest 'pageview.mjs' 8326 $chromium
            Invoke-BrowserTest 'downloads.mjs' 8327 $chromium @('--demo', '--fake-downloads')
            Invoke-BrowserTest 'audioexport.mjs' 8328 $chromium @('--demo')
            Invoke-BrowserTest 'nowebgl.mjs' 8329 $chromium
            Invoke-BrowserTest 'blankscore.mjs' 8330 $chromium
            Invoke-BrowserTest 'help.mjs' 8331 $chromium @('--demo')
            Invoke-BrowserTest 'updates.mjs' 8332 $chromium @('--demo', '--fake-updates')
            Invoke-BrowserTest 'songtime.mjs' 8333 $chromium @('--demo')
        }
    }
}

# --- Failure excerpts --------------------------------------------------------------------

# A log without its Rust backtraces (RUST_BACKTRACE): one line stands for each.
function Remove-Backtraces([string[]]$lines) {
    $trace = $false
    foreach ($l in $lines) {
        if ($l -cmatch '^[Ss]tack backtrace:$') {
            '(backtrace in the log)'
            $trace = $true
            continue
        }
        if ($trace -and $l -match '^ *[0-9]+: |^ +at |^note: Some details are omitted') { continue }
        $trace = $false
        $l
    }
}

# Compiler, clippy and cargo-deny errors (each up to its blank line) and cargo test's
# failures section (each failed test's output, then the list).
function Get-CargoExcerpt([string[]]$lines) {
    $inList = $false
    $para = $false
    foreach ($l in (Remove-Backtraces $lines)) {
        if (-not $inList -and $l -eq 'failures:') { $inList = $true }
        if ($inList) {
            $l
            if ($l -like 'test result: FAILED*') { $inList = $false }
            continue
        }
        if ($l -cmatch '^error(\[[^\]]*\])?: ') { $para = $true }
        if ($para) {
            $l
            if ($l -eq '') { $para = $false }
        }
    }
}

# The lines of a failed step's log that matter, at most 80: compiler, clippy and cargo-deny
# errors, failed tests with their messages, the failing browser test; otherwise the log's end.
function Show-Excerpt([string]$t, [string]$log) {
    $all = @(Get-Content $log -Encoding UTF8)
    $lines = @()
    $cargo = @('clippy', 'test', 'deny', 'desktop', 'tools') -contains $t
    if ($t -eq 'uitest') {
        # From the last browser test's header on (the failing one), without its passed checks
        # and the devserver's start-up chatter.
        $last = -1
        for ($k = 0; $k -lt $all.Count; $k++) {
            if ($all[$k] -like '-- browser test *') { $last = $k }
        }
        if ($last -ge 0) {
            $lines = @($all[$last..($all.Count - 1)] | Where-Object { $_ -notmatch '^(ok |ALSA lib |report |serving |opened in )' })
        } else {
            $cargo = $true
        }
    }
    if ($cargo) { $lines = @(Get-CargoExcerpt $all) }
    # sizecheck's output is the message: file, size, limit, what to do.
    if ($t -eq 'sizecheck') { $lines = @($all) }
    if ($lines.Count -eq 0) { $lines = @(Remove-Backtraces $all | Select-Object -Last 40) }
    $lines | Select-Object -First 80 | ForEach-Object { Write-Host $_ }
    if ($lines.Count -gt 80) { Write-Host "... $($lines.Count - 80) more lines" }
}

# --- Run ---------------------------------------------------------------------------------

$done = @{}
function Invoke-Visit([string]$t) {
    if ($done.ContainsKey($t)) { return }
    $done[$t] = $true
    foreach ($d in (Get-Deps $t)) { Invoke-Visit $d }
    if ($groups -contains $t) { return }
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    if ($verbose) {
        Write-Step $t
        Invoke-Target $t
        $summary.Add(('{0,-10} {1,4}s' -f $t, [int]$watch.Elapsed.TotalSeconds))
        return
    }
    $log = Join-Path $logDir "$t.log"
    Write-Host -NoNewline ('{0,-10} ' -f $t)
    [IO.File]::WriteAllText($log, '')
    $script:notes.Clear()
    $script:logFile = $log
    $failure = $null
    try {
        Invoke-Target $t
    } catch {
        $failure = $_.Exception.Message
    } finally {
        $script:logFile = $null
    }
    $seconds = [int]$watch.Elapsed.TotalSeconds
    if (-not $failure) {
        Write-Host ('ok   {0,4}s' -f $seconds)
        $script:notes | ForEach-Object { Write-Host "           $_" }
        return
    }
    [IO.File]::AppendAllText($log, "build.ps1: $failure`r`n")
    Write-Host ('FAILED {0,2}s' -f $seconds) -ForegroundColor Red
    Write-Host ''
    Show-Excerpt $t $log
    Write-Host ''
    Write-Host "Full output: target\check\$t.log"
    exit 1
}

if (-not $verbose) { New-Item -ItemType Directory -Force $logDir | Out-Null }
$total = [System.Diagnostics.Stopwatch]::StartNew()
try {
    foreach ($t in $targets) { Invoke-Visit $t }
} catch {
    Write-Host ''
    Write-Host "build.ps1: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

if ($verbose) {
    Write-Step 'done'
    $summary | ForEach-Object { Write-Host $_ }
} else {
    Write-Host ('done in {0}s; full output in target\check\' -f [int]$total.Elapsed.TotalSeconds)
}
