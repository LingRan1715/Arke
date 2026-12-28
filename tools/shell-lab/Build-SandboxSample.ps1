#requires -Version 7.2
# Retain the old command name so existing callers cannot silently generate a standalone copy.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$SourceExe,
    [Parameter(Mandatory)][string]$OutputDirectory
)
throw 'Limen uses the Windows installer only. Run the complete setup in the offline Limen test VM. See docs/installation.md.'
