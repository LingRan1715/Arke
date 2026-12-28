#requires -Version 7.2
# Offline evidence reader. Its input is redacted by the independent observer in the test VM.
# It does not start tracing or touch shell configuration. A clean trace alone is NOT UI acceptance.
Set-StrictMode -Version Latest

function Test-LimenTraceNumber($Value, [long]$Minimum = 0) {
    ($Value -is [long] -or $Value -is [int]) -and $Value -ge $Minimum
}

# Bind an actual test run to an earlier native control. Never accept
# control booleans supplied in the trial itself. Dates are UTC FILETIME ticks.
function Compare-LimenSession {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][Collections.IDictionary]$Control,
        [Parameter(Mandatory)][Collections.IDictionary]$Trial,
        [Parameter(Mandatory)][Collections.IDictionary]$Witness
    )
    $baseline = @{} + $Control
    $current = @{} + $Trial
    $baseline.mode = 'recovery'
    $baseline.logon = $Witness['controlLogon']
    $baseline.logoff = $Witness['controlLogoff']
    $baseline.controlShortProcess = $false
    $baseline.controlExplorer = $false
    $pulses = @{}
    foreach ($ev in $baseline['events']) {
        if ($ev -isnot [Collections.IDictionary] -or $ev['session'] -ne $baseline['session'] -or
            $ev['verified'] -isnot [bool] -or !$ev['verified'] -or
            !(Test-LimenTraceNumber $ev['tick']) -or
            !(Test-LimenTraceNumber $baseline.logon) -or !(Test-LimenTraceNumber $baseline.logoff) -or
            $ev['tick'] -lt $baseline.logon -or $ev['tick'] -gt $baseline.logoff) { continue }
        if ($ev['image'] -eq 'explorer.exe' -and $ev['kind'] -eq 'start') {
            $baseline.controlExplorer = $true
        }
        if ($ev['image'] -ne 'LimenPulse.exe') { continue }
        $key = "$($ev['pid'])-$($ev['created'])"
        if ($ev['kind'] -eq 'start') { $pulses[$key] = $ev['tick'] }
        if ($ev['kind'] -eq 'stop' -and $pulses.ContainsKey($key) -and
            $ev['tick'] -ge $pulses[$key] -and $ev['tick'] - $pulses[$key] -le [TimeSpan]::TicksPerSecond) {
            $baseline.controlShortProcess = $true
        }
    }
    $reference = Measure-LimenSession $baseline
    $ordered = (Test-LimenTraceNumber $baseline['end']) -and
        (Test-LimenTraceNumber $current['begin']) -and $baseline['end'] -lt $current['begin']
    # An ineligible account also produces pulse process events before the guard exits.
    $bound = $reference.State -eq 'recovery-observed' -and $ordered -and
        (Test-LimenTraceNumber $Witness['pulseExitCode']) -and $Witness['pulseExitCode'] -eq 0 -and
        $Control['sessionOwnerObserved'] -is [bool] -and $Control['sessionOwnerObserved'] -and
        $Trial['sessionOwnerObserved'] -is [bool] -and $Trial['sessionOwnerObserved'] -and
        $Witness['sameGuestAndBuild'] -is [bool] -and $Witness['sameGuestAndBuild']
    $current.mode = $Witness['mode']
    $current.logon = $Witness['logon']
    $current.logoff = $Witness['logoff']
    $current.controlExplorer = $bound -and $baseline.controlExplorer
    $current.controlShortProcess = $bound -and $baseline.controlShortProcess
    foreach ($kind in 'delegate','rescue') {
        if ($Witness[$kind] -isnot [bool]) {
            $current.observerHealthy = $false
        } elseif ($Witness[$kind]) {
            $current.events = @($current['events']) + @(@{
                kind = $kind; tick = $current['end']; owner = $current['owner']; session = $current['session']
            })
        }
    }
    $result = Measure-LimenSession $current
    [pscustomobject]@{
        State = $result.State
        Control = if ($bound) { 'verified' } else { 'unverified' }
        Failures = $result.Failures
        Missing = $result.Missing
        Starts = $result.Starts
        Stops = $result.Stops
    }
}

function Measure-LimenSession {
    [CmdletBinding()]
    param([Parameter(Mandatory)][hashtable]$Record)

    $issues = [Collections.Generic.List[string]]::new()
    $failures = [Collections.Generic.List[string]]::new()
    $open = @{}
    $starts = 0
    $stops = 0
    $recovered = $false
    $hostStarted = $false
    $session = $Record['session']
    $owner = $Record['owner']
    $from = $Record['logon']
    $to = $Record['logoff']
    $mode = $Record['mode']
    if ($mode -isnot [string] -or $mode -notin 'normal', 'recovery') { $issues.Add('mode') }
    if ($session -isnot [int] -and $session -isnot [long] -or $session -le 0 -or
        $owner -isnot [string] -or !$owner.Trim()) { $issues.Add('identity') }
    if (!(Test-LimenTraceNumber $Record['observerSession']) -or $Record['observerSession'] -eq $session) {
        $issues.Add('observer')
    }
    $ticks = @($Record['begin'], $from, $to, $Record['end'])
    $timeline = !@($ticks | Where-Object { !(Test-LimenTraceNumber $_) }).Count
    if (!$timeline -or
        $Record['begin'] -ge $from -or $from -ge $to -or $to -ge $Record['end']) {
        $issues.Add('coverage')
    }
    foreach ($key in 'eventsLost', 'buffersLost') {
        if (($Record[$key] -isnot [int] -and $Record[$key] -isnot [long]) -or $Record[$key] -ne 0) {
            $issues.Add($key)
        }
    }
    foreach ($key in 'controlExplorer', 'controlShortProcess', 'snapshotComplete', 'observerHealthy') {
        if ($Record[$key] -isnot [bool] -or !$Record[$key]) { $issues.Add($key) }
    }
    if ($Record['events'] -isnot [array]) { $issues.Add('events') }
    $last = $Record['begin']
    foreach ($event in $Record['events']) {
        if ($event -isnot [Collections.IDictionary]) {
            $issues.Add('event-format')
            continue
        }
        $tick = $event['tick']
        if (!$timeline -or !(Test-LimenTraceNumber $tick) -or $tick -lt $last -or $tick -gt $Record['end']) {
            $issues.Add('event-time')
        } else {
            $last = $tick
        }
        if ($event['kind'] -isnot [string] -or $event['kind'] -notin 'snapshot', 'start', 'stop', 'delegate', 'rescue') {
            $issues.Add('event-kind')
            continue
        }
        if (!(Test-LimenTraceNumber $event['session'])) {
            $issues.Add('event-session')
            continue
        }
        if ($event['session'] -ne $session) { continue }
        if ($event['owner'] -isnot [string] -or $event['owner'] -cne $owner) { $issues.Add('event-owner') }
        $kind = $event['kind']
        if ($kind -in 'delegate', 'rescue') {
            if ($mode -eq 'normal') { $failures.Add($kind) }
            continue
        }
        $image = $event['image']
        if ($image -isnot [string] -or $image -notmatch '^[^\\/:*?"<>\x00-\x1f|]+\.exe\z') {
            $issues.Add('image')
            continue
        }
        if ($event['verified'] -isnot [bool] -or !$event['verified']) {
            $issues.Add('unverified-image')
        } elseif ($image -eq 'explorer.exe') {
            if ($mode -eq 'normal') { $failures.Add('explorer') }
            elseif ($kind -eq 'start' -and $event['owner'] -eq $owner -and $timeline -and
                $tick -ge $from -and $tick -le $to) { $recovered = $true }
        } elseif ($kind -eq 'start' -and $image -in 'LimenLab.exe', 'limen-session.exe' -and
            $timeline -and $tick -ge $from -and $tick -le $to) {
            $hostStarted = $true
        }
        $created = $event['created']
        if (!(Test-LimenTraceNumber $event['pid'] 1) -or !(Test-LimenTraceNumber $event['parent']) -or
            !(Test-LimenTraceNumber $created) -or !(Test-LimenTraceNumber $tick) -or $created -gt $tick) {
            $issues.Add('process-id')
            continue
        }
        $pidKey = [string]$event['pid']
        if ($kind -eq 'stop') {
            $stops++
            if (!$open.ContainsKey($pidKey) -or $open[$pidKey].image -ne $image -or
                $open[$pidKey].created -ne $created -or $open[$pidKey].parent -ne $event['parent']) {
                $issues.Add('unpaired-stop')
            }
            $open.Remove($pidKey)
        } else {
            if ($kind -eq 'snapshot' -and (!$timeline -or $tick -gt $from)) { $issues.Add('late-snapshot') }
            if ($kind -eq 'start') { $starts++ }
            if ($open.ContainsKey($pidKey)) { $issues.Add('duplicate-pid') }
            $open[$pidKey] = @{ image = $image; created = $created; parent = $event['parent'] }
        }
    }
    if ($starts -eq 0 -or $stops -eq 0 -or $open.Count -ne 0) { $issues.Add('incomplete-processes') }
    if ($mode -eq 'normal' -and !$hostStarted) { $issues.Add('no-host-in-logon') }
    if ($mode -eq 'recovery' -and !$recovered -and !$issues.Count) { $failures.Add('no-restoration') }
    $state = if ($failures.Count) { 'failed' } elseif ($issues.Count) { 'unverified' }
             elseif ($mode -eq 'recovery') { 'recovery-observed' } else { 'trace-clear' }
    [pscustomobject]@{
        State = $state
        Starts = $starts
        Stops = $stops
        Failures = @($failures | Sort-Object -Unique)
        Missing = @($issues | Sort-Object -Unique)
    }
}
