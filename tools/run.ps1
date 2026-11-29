[CmdletBinding()]
param(
    [ValidateNotNullOrEmpty()]
    [string]$Filter = '::audit_timeline_tl',
    [string]$MisePath,
    [string]$RepoPath,
    [string]$WorkDirectory
)

$ErrorActionPreference = 'Stop'
$revision = '6b3e0c6c3686c8ea3ec617f2558720a54fd17543'
$workspace = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).ProviderPath
if (!$RepoPath) { $RepoPath = Join-Path $workspace 'wfsim' }
if (!$WorkDirectory) { $WorkDirectory = Join-Path $workspace '.wfsim-audit-tools' }
$repo = (Resolve-Path -LiteralPath $RepoPath).ProviderPath
$runtime = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($WorkDirectory)
$worktree = Join-Path $runtime 'worktree'

if (!$MisePath) {
    $portableMise = Join-Path $runtime 'mise/bin/mise.exe'
    if (Test-Path -LiteralPath $portableMise -PathType Leaf) {
        $MisePath = $portableMise
    } else {
        $MisePath = (Get-Command mise -CommandType Application -ErrorAction Stop).Source
    }
}
$MisePath = (Resolve-Path -LiteralPath $MisePath).ProviderPath

# Windows can report a different owner for the clone made by this session.
# These Git options apply only to the two named checkouts for this invocation.
$gitOptions = @(
    '-c', ('safe.directory=' + $repo.Replace('\', '/')),
    '-c', ('safe.directory=' + $worktree.Replace('\', '/'))
)
$repository = & git @gitOptions -C $repo rev-parse --show-toplevel --path-format=absolute --git-common-dir
if ($LASTEXITCODE -ne 0 -or $repository.Count -ne 2 -or $repository[0] -ne $repo.Replace('\', '/')) {
    throw "Expected a WFSim checkout root at $repo."
}
if (!(Test-Path -LiteralPath $worktree)) {
    New-Item -ItemType Directory -Force -Path $runtime | Out-Null
    & git @gitOptions -C $repo worktree add --detach $worktree $revision
    if ($LASTEXITCODE -ne 0) { throw 'Could not create the audit worktree.' }
}

$checkout = & git @gitOptions -C $worktree rev-parse --show-toplevel HEAD --path-format=absolute --git-common-dir
if ($LASTEXITCODE -ne 0 -or $checkout.Count -ne 3 -or
        $checkout[0] -ne $worktree.Replace('\', '/') -or $checkout[1] -ne $revision -or
        $checkout[2] -ne $repository[1]) {
    throw "Expected an audit worktree at $worktree linked to $repo and pinned to $revision."
}

$testDir = Join-Path $worktree 'engine/src/fight/tests'
$testModule = Join-Path $testDir 'formation_and_spread.rs'
$modules = @'
#[path = "audit_timeline_electricity_window.rs"]
mod audit_timeline_electricity_window;
#[path = "audit_timeline_probes.rs"]
mod audit_timeline_probes;
'@
$utf8 = [Text.UTF8Encoding]::new($false)
$testSource = [IO.File]::ReadAllText($testModule)
$modulesLf = $modules.Replace("`r`n", "`n")
if (!$testSource.Replace("`r`n", "`n").Contains($modulesLf)) {
    if ($testSource.Contains('mod audit_timeline_')) {
        throw "The audit module declarations have changed in $testModule."
    }
    [IO.File]::AppendAllText($testModule, "`n`n$modulesLf`n", $utf8)
}
$fixtures = @{
    'electricity_window.rs' = 'audit_timeline_electricity_window.rs'
    'timeline_probes.rs' = 'audit_timeline_probes.rs'
}
foreach ($fixture in $fixtures.Keys) {
    $source = Join-Path $PSScriptRoot $fixture
    $destination = Join-Path $testDir $fixtures[$fixture]
    if (!(Test-Path -LiteralPath $destination) -or
            [IO.File]::ReadAllText($source) -cne [IO.File]::ReadAllText($destination)) {
        Copy-Item -LiteralPath $source -Destination $destination
    }
}

$settings = @{
    MISE_DATA_DIR = Join-Path $runtime 'data'
    MISE_CACHE_DIR = Join-Path $runtime 'cache'
    MISE_CONFIG_DIR = Join-Path $runtime 'config'
    MISE_STATE_DIR = Join-Path $runtime 'state'
    RUSTUP_HOME = Join-Path $runtime 'rustup'
    CARGO_HOME = Join-Path $runtime 'cargo'
    MISE_TRUSTED_CONFIG_PATHS = $worktree
    CARGO_PROFILE_TEST_OPT_LEVEL = '0'
}
$previous = @{}
Push-Location -LiteralPath $worktree
try {
    foreach ($name in $settings.Keys) {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $settings[$name], 'Process')
    }
    & $MisePath install
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    & $MisePath exec -- cargo test --locked -p wfsim-engine --lib $Filter -- --nocapture --test-threads=1
    $testExitCode = $LASTEXITCODE
} finally {
    Pop-Location
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
}

exit $testExitCode
