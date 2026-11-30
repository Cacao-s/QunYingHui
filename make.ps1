# QunYingHui — the Windows counterpart of the Makefile: Windows ships without make,
# so the same targets live here under the same names. Keep the two in step; CI runs
# `make.ps1 test` on Windows, and LINT_RUST is read from the Makefile, not copied.
#
#   .\make.ps1 setup                 install the Tauri CLI and the pre-push hook
#   .\make.ps1 test                  run the tests
#   .\make.ps1 check                 everything CI gates on; run before push or tag
#   .\make.ps1 bump -Version x.y.z   set the app version
#
# Windows PowerShell blocks scripts by default; once per machine:
#   Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
# Written for Windows PowerShell 5.1, so no PowerShell 7-only syntax.

param(
    [Parameter(Position = 0)][string]$Target = 'help',
    [string]$Version = ''
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$Crate = Join-Path $PSScriptRoot 'src-tauri'
$LintRust = (Select-String -Path (Join-Path $PSScriptRoot 'Makefile') -Pattern '^LINT_RUST\s*:=\s*(\S+)').Matches[0].Groups[1].Value

# Same as the Makefile: local builds skip the shipping LTO in Cargo.toml.
if (-not $env:CARGO_PROFILE_RELEASE_LTO) { $env:CARGO_PROFILE_RELEASE_LTO = 'false' }
if (-not $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS) { $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16' }

$Targets = [ordered]@{
    help    = 'Show this help'
    setup   = 'Install the Tauri CLI and the pre-push hook'
    build   = 'Dev build'
    run     = 'Launch the app in dev mode'
    test    = 'Unit and integration tests (release profile, same as CI)'
    lint    = 'Format and lint checks (run here and in pre-push, not in CI)'
    fmt     = 'Format in place, with the same rustfmt lint checks against'
    check   = 'Everything CI gates on'
    clean   = 'Remove build output'
    release = 'Local portable exe; needs -Version x.y.z'
    bump    = 'Set the version in tauri.conf.json and Cargo.toml (-Version x.y.z)'
}

# Native commands do not throw on failure; stop on the first non-zero exit like make.
function Step {
    $exe, $rest = $args
    & $exe @rest
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

function In-Crate([scriptblock]$Body) {
    Push-Location $Crate
    try { & $Body } finally { Pop-Location }
}

# Write-Error under 'Stop' throws and always exits 1; print and pick the code instead.
function Fail([string]$Message, [int]$Code) {
    [Console]::Error.WriteLine($Message)
    exit $Code
}

function Need-Version([string]$Usage) {
    if (-not $Version) { Fail "Version is required: .\make.ps1 $Usage -Version x.y.z" 2 }
}

function Do-Test { In-Crate { Step cargo test --release --no-fail-fast } }

function Do-Lint {
    In-Crate {
        Step cargo "+$LintRust" fmt --check
        Step cargo "+$LintRust" clippy --all-targets -- -D warnings
    }
    # Lets .githooks/pre-push skip a tree that already passed.
    git diff --quiet HEAD
    if ($LASTEXITCODE -eq 0) {
        $stamp = git rev-parse --git-path lint-ok
        git rev-parse 'HEAD^{tree}' | Set-Content -NoNewline -Encoding Ascii $stamp
    }
}

switch ($Target) {
    'help' {
        foreach ($k in $Targets.Keys) { Write-Host ('  {0,-12} {1}' -f $k, $Targets[$k]) }
    }
    'setup' {
        Step cargo install tauri-cli --version '^2' --locked
        Step git config core.hooksPath .githooks
    }
    'build' { In-Crate { Step cargo build } }
    'run'   { In-Crate { Step cargo tauri dev } }
    'test'  { Do-Test }
    'lint'  { Do-Lint }
    'fmt'   { In-Crate { Step cargo "+$LintRust" fmt } }
    'check' { Do-Lint; Do-Test }
    'clean' {
        if (Test-Path build) { Remove-Item -Recurse -Force build }
        In-Crate { Step cargo clean }
    }
    # Runs check first so every regression test (docs/regressions.md) passes before
    # anything ships. Published builds come from the release workflow.
    'release' {
        Need-Version 'release'
        $app = (Get-Content -Raw (Join-Path $Crate 'tauri.conf.json') | ConvertFrom-Json).version
        if ($app -ne $Version) { Fail "tauri.conf.json is $app, not $Version; run bump first" 1 }
        Do-Lint; Do-Test
        In-Crate { Step cargo tauri build --no-bundle }
        Write-Host "Built $Crate\target\release\qunyinghui.exe"
    }
    # The release workflow refuses a tag that differs from either file, so both move together.
    'bump' {
        Need-Version 'bump'
        $utf8 = New-Object System.Text.UTF8Encoding $false   # no BOM, unlike 5.1's -Encoding UTF8
        $edits = @(
            @{ Path = 'tauri.conf.json'; Pattern = '(?m)^(  "version": )"[^"]+"'; With = "`$1`"$Version`"" },
            @{ Path = 'Cargo.toml';      Pattern = '(?m)^version = "[^"]+"';      With = "version = `"$Version`"" }
        )
        foreach ($e in $edits) {
            $file = Join-Path $Crate $e.Path
            $text = [IO.File]::ReadAllText($file)
            [IO.File]::WriteAllText($file, ([regex]$e.Pattern).Replace($text, $e.With, 1), $utf8)
        }
        In-Crate { Step cargo update --workspace --offline }
    }
    default {
        Fail "Unknown target '$Target'. Run .\make.ps1 help" 2
    }
}
