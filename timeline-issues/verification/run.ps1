[CmdletBinding()]
param(
    [string]$Filter,
    [string]$MisePath,
    [string]$RepoPath,
    [string]$WorkDirectory
)

& (Join-Path $PSScriptRoot '../../tools/run.ps1') @PSBoundParameters
exit $LASTEXITCODE
