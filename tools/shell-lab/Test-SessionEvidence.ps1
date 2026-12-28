#requires -Version 7.2
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Measure-Session.ps1')

function New-LabEvent([string]$Kind, [long]$Tick, [string]$Image, [int]$Id, [int]$Session = 5) {
    @{ kind = $Kind; tick = $Tick; image = $Image; pid = $Id; parent = 1; session = $Session
       created = 0; owner = "subject-$Session"; verified = $true }
}
function New-LabRecord {
    @{ mode = 'normal'; session = 5; owner = 'subject-5'; observerSession = 1
       begin = 0; logon = 10; logoff = 90; end = 100; eventsLost = 0; buffersLost = 0
       controlShortProcess = $true; controlExplorer = $true
       observerHealthy = $true; snapshotComplete = $true
       events = @((New-LabEvent start 15 LimenLab.exe 12), (New-LabEvent stop 85 LimenLab.exe 12)) }
}
$cases = @(
    ,@('normal', 'trace-clear', {})
    ,@('other-account', 'trace-clear', { $r.events += New-LabEvent start 86 explorer.exe 20 3 })
    ,@('short-lived-shell', 'failed', {
        $r.events += New-LabEvent start 86 explorer.exe 20
        $r.events += New-LabEvent stop 86 EXPLORER.EXE 20
    })
    ,@('initial-shell', 'failed', { $r.events = @((New-LabEvent snapshot 0 explorer.exe 20)) + $r.events })
    ,@('lost-and-shell', 'failed', { $r.eventsLost = 1; $r.events += New-LabEvent start 86 explorer.exe 20 })
    ,@('delegate', 'failed', { $r.events += New-LabEvent delegate 86 bridge.exe 20 })
    ,@('rescue', 'failed', { $r.events += New-LabEvent rescue 86 recovery.exe 20 })
    ,@('no-snapshot', 'unverified', { $r.snapshotComplete = $false })
    ,@('bad-image', 'unverified', { $r.events[0].verified = $false })
    ,@('owner', 'unverified', { $r.events[0].owner = 'unknown' })
    ,@('observer', 'unverified', { $r.observerSession = 5 })
    ,@('control', 'unverified', { $r.controlShortProcess = $false })
    ,@('missing-identity', 'unverified', { $r.Remove('owner') })
    ,@('missing-end', 'unverified', { $r.Remove('end') })
    ,@('late-start', 'unverified', { $r.begin = 10 })
    ,@('dropped', 'unverified', { $r.buffersLost = 1 })
    ,@('missing-count', 'unverified', { $r.Remove('eventsLost') })
    ,@('incomplete', 'unverified', { $r.events = @($r.events[0]) })
    ,@('empty', 'unverified', { $r.events = @() })
    ,@('reverse', 'unverified', { $r.events[1].tick = 11 })
    ,@('invalid-id', 'unverified', { $r.events[0].pid = 0 })
    ,@('observer-as-text', 'unverified', { $r.observerSession = '05' })
    ,@('confusing-session', 'unverified', { $r.events[1].session = '05' })
    ,@('missing-creation', 'unverified', { $r.events[1].Remove('created') })
    ,@('reused-pid', 'unverified', { $r.events[1].created = 5 })
    ,@('changed-parent', 'unverified', { $r.events[1].parent = 42 })
    ,@('postdated-creation', 'unverified', { $r.events[0].created = 20 })
    ,@('bad-time', 'unverified', { $r.end = 'invalid' })
    ,@('bad-owner-type', 'unverified', { $r.events[0].owner = @('subject-5') })
    ,@('bad-image-name', 'unverified', { $r.events[0].image = "explorer.exe`n" })
    ,@('not-a-session-host', 'unverified', {
        $r.events[0].image = $r.events[1].image = 'other.exe'
    })
    ,@('no-host-at-logon', 'unverified', { $r.events[0].tick = 5 })
    ,@('reuse-after-exit', 'trace-clear', {
        $r.events += New-LabEvent start 86 LimenLab.exe 12
        $r.events += New-LabEvent stop 89 LimenLab.exe 12
        $r.events[2].created = $r.events[3].created = 86
    })
    ,@('recovery-failed', 'failed', { $r.mode = 'recovery' })
    ,@('recovery', 'recovery-observed', {
        $r.mode = 'recovery'
        $r.events += New-LabEvent start 86 explorer.exe 20
        $r.events += New-LabEvent stop 88 explorer.exe 20
    })
)
foreach ($case in $cases) {
    $r = New-LabRecord
    & $case[2]
    $actual = Measure-LimenSession $r
    if ($actual.State -ne $case[1]) {
        throw "$($case[0]) expected $($case[1]), got $($actual.State) $($actual.Missing -join ',')"
    }
}
Write-Output "$($cases.Count) synthetic trace cases passed. No live session was recorded."

$comparisons = @(
    ,@('valid-control', 'trace-clear', {})
    ,@('missing-pulse', 'unverified', { $control.events = $control.events[0,3] })
    ,@('ineligible-account', 'unverified', { $witness.pulseExitCode = 2 })
    ,@('missing-pulse-result', 'unverified', { $witness.Remove('pulseExitCode') })
    ,@('string-pulse-result', 'unverified', { $witness.pulseExitCode = '0' })
    ,@('bool-pulse-result', 'unverified', { $witness.pulseExitCode = $false })
    ,@('missing-native-shell', 'unverified', { $control.events = $control.events[1,2] })
    ,@('no-control-end', 'unverified', { $control.Remove('end') })
    ,@('lost-control-buffer', 'unverified', { $control.buffersLost = 1 })
    ,@('different-vm', 'unverified', { $witness.sameGuestAndBuild = $false })
    ,@('overlap', 'unverified', { $control.end = $trial.begin })
    ,@('lost-owner', 'unverified', { $trial.sessionOwnerObserved = $false })
    ,@('missing-witness', 'unverified', { $witness.Remove('delegate') })
    ,@('normal-rescue', 'failed', { $witness.rescue = $true })
    ,@('borrowed-shell', 'failed', { $witness.delegate = $true })
    ,@('short-explorer', 'failed', {
        $trial.events += New-LabEvent start 186 explorer.exe 92
        $trial.events += New-LabEvent stop 186 explorer.exe 92
    })
    ,@('recovery-separate', 'recovery-observed', {
        $witness.mode = 'recovery'
        $witness.rescue = $true
        $trial.events += New-LabEvent start 186 explorer.exe 92
        $trial.events += New-LabEvent stop 188 explorer.exe 92
    })
)
foreach ($sample in $comparisons) {
    $control = New-LabRecord
    $control.sessionOwnerObserved = $true
    $control.events = @(
        (New-LabEvent start 12 explorer.exe 24)
        (New-LabEvent start 14 LimenPulse.exe 25)
        (New-LabEvent stop 16 LimenPulse.exe 25)
        (New-LabEvent stop 88 explorer.exe 24)
    )
    $trial = New-LabRecord
    $trial.sessionOwnerObserved = $true
    $trial.begin = 101
    $trial.end = 200
    $trial.events[0].tick = 115
    $trial.events[1].tick = 185
    $witness = @{ mode = 'normal'; controlLogon = 10; controlLogoff = 90; logon = 110; logoff = 190
        pulseExitCode = 0; sameGuestAndBuild = $true; delegate = $false; rescue = $false }
    & $sample[2]
    $outcome = Compare-LimenSession -Control $control -Trial $trial -Witness $witness
    if ($outcome.State -ne $sample[1]) { throw "$($sample[0]) got $($outcome.State) $($outcome.Missing)" }
}
Write-Output "$($comparisons.Count) paired control cases passed. No live session was recorded."
