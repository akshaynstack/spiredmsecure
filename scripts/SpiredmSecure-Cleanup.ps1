<#
.SYNOPSIS
    SpiredmSecure Daily Cleanup - removes known malware persistence and artifacts.

.DESCRIPTION
    Targeted, idempotent cleanup for the infection found on this machine:
      * Active RegAsm.exe LOLBin processes (#system32) and their C2 link
      * Scheduled tasks masquerading as Adobe / BitLocker / Windows / CCleaner
      * OneDriveCloud, DiagnosisSync, ODIx, ODMy, ODI5 folders and loaders
      * NodeCacheValidator Run key and npm-cache validate.vbs
      * Fake Runtime Broker "Updater.exe" in Startup
      * Blocks C2 IP 130.12.183.48 in Windows Firewall
      * Optional Defender Quick Scan (-Scan)

    Designed to be safe to run daily. Only targets known IOCs and
    high-confidence suspicious patterns, never random user files.

.PARAMETER DryRun
    Show what would be done without changing anything. Works without admin.

.PARAMETER InstallTask
    Register a daily scheduled task "SpiredmSecure Daily Cleanup"
    (runs as current user with highest privileges, at -TaskTime).

.PARAMETER UninstallTask
    Remove the "SpiredmSecure Daily Cleanup" scheduled task and exit.

.PARAMETER Scan
    Run a Microsoft Defender Quick Scan after cleanup.

.PARAMETER TaskTime
    Time for the daily task in 24h HH:mm format. Default 03:30.

.PARAMETER Scheduled
    Used by the scheduled task internally (suppresses the final pause).

.EXAMPLE
    # Preview only (no admin needed)
    powershell -ExecutionPolicy Bypass -File .\SpiredmSecure-Cleanup.ps1 -DryRun

.EXAMPLE
    # Run cleanup now (right-click PowerShell > Run as Administrator)
    powershell -ExecutionPolicy Bypass -File .\SpiredmSecure-Cleanup.ps1

.EXAMPLE
    # Clean now, run Defender quick scan, and install daily task at 03:30
    powershell -ExecutionPolicy Bypass -File .\SpiredmSecure-Cleanup.ps1 -Scan -InstallTask

.NOTES
    Exit codes:
      0 = clean / completed
      2 = cleanup completed but suspicious items still remain
      1 = fatal error or elevation required
#>

[CmdletBinding()]
param(
    [switch]$DryRun,
    [switch]$InstallTask,
    [switch]$UninstallTask,
    [switch]$Scan,
    [string]$TaskTime = '03:30',
    [switch]$Scheduled
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Continue'

# ---------------------------------------------------------------------------
# Constants / IOC definitions
# ---------------------------------------------------------------------------
$TaskDisplayName = 'SpiredmSecure Daily Cleanup'
$C2Ip            = '130.12.183.48'

$IocTaskNames = @(
    'Adobe-Genuine-Software-Integrity-Scheduler-1.0_ODIx',
    'BitLocker Encrypt All Drives',
    'CloudDrive_ODMy',
    'TaskScheduler_ODI5',
    'WindowsActionsDialog'
)

# Task actions containing these fragments are also treated as malicious
$IocTaskActionPatterns = @(
    '\\ODIx\\',
    '\\ODMy\\',
    '\\ODI5\\',
    '\\OneDriveCloud\\',
    '\\DiagnosisSync\\',
    '\\Diagnosis Sync\\',
    'npm-cache\\validate\.vbs'
)

# Stale CCleaner tasks pointing to a deleted Desktop\tron folder (harmless leftovers)
$StaleCcleanerTasks = @(
    'CCleanerCrashReporting',
    'CCleanerSkipUAC - AKSHAYNCEO'
)

$IocDirectories = @(
    (Join-Path $env:LOCALAPPDATA 'ODIx'),
    (Join-Path $env:LOCALAPPDATA 'ODMy'),
    (Join-Path $env:LOCALAPPDATA 'ODI5'),
    (Join-Path $env:LOCALAPPDATA 'Programs\Common\OneDriveCloud'),
    (Join-Path $env:ProgramData 'DiagnosisSync'),
    (Join-Path $env:ProgramData 'Diagnosis Sync')
)

$IocFiles = @(
    (Join-Path $env:LOCALAPPDATA 'npm-cache\validate.vbs'),
    (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup\Updater.exe')
)

$IocRunValueNames = @(
    'NodeCacheValidator'
)

$IocRunValuePatterns = @(
    'npm-cache\\validate\.vbs',
    '\\ODIx\\',
    '\\ODMy\\',
    '\\ODI5\\',
    '\\OneDriveCloud\\',
    '\\DiagnosisSync\\',
    '\\Diagnosis Sync\\'
)

$IocPathRegex = '\\ODIx\\|\\ODMy\\|\\ODI5\\|\\OneDriveCloud\\|\\DiagnosisSync\\|\\Diagnosis Sync\\'

$RunKeyPaths = @(
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run',
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce',
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run',
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\RunOnce',
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run',
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\RunOnce'
)

# ---------------------------------------------------------------------------
# Logging / elevation
# ---------------------------------------------------------------------------
$script:IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)

# Self-elevate when changes are requested from a non-elevated shell
if (-not $DryRun -and -not $script:IsAdmin -and -not $Scheduled) {
    Write-Host ''
    Write-Host 'SpiredmSecure needs Administrator rights. Launching elevated...' -ForegroundColor Yellow

    $forward = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"{0}"' -f $PSCommandPath))
    foreach ($kv in $PSBoundParameters.GetEnumerator()) {
        if ($kv.Value -is [switch]) {
            if ($kv.Value.IsPresent) { $forward += ('-{0}' -f $kv.Key) }
        }
        else {
            $forward += ('-{0}' -f $kv.Key)
            $forward += ('"{0}"' -f $kv.Value)
        }
    }

    try {
        Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList ($forward -join ' ') | Out-Null
        exit 0
    }
    catch {
        Write-Host 'Elevation was cancelled or failed. Re-run PowerShell as Administrator.' -ForegroundColor Red
        exit 1
    }
}

if ($DryRun) {
    $logRoot = Join-Path $env:TEMP 'SpiredmSecure'
}
else {
    $logRoot = Join-Path $env:ProgramData 'SpiredmSecure'
}

$logDir = Join-Path $logRoot 'logs'
if (-not (Test-Path -LiteralPath $logDir)) {
    try { New-Item -ItemType Directory -Path $logDir -Force -ErrorAction Stop | Out-Null }
    catch {
        $logDir = Join-Path $env:TEMP 'SpiredmSecure\logs'
        if (-not (Test-Path -LiteralPath $logDir)) {
            New-Item -ItemType Directory -Path $logDir -Force | Out-Null
        }
    }
}

$script:LogFile = Join-Path $logDir ("cleanup-{0}.log" -f (Get-Date -Format 'yyyy-MM-dd'))
$script:Findings = 0
$script:Remaining = 0

function Write-Log {
    param(
        [Parameter(Mandatory = $true)][string]$Message,
        [ValidateSet('INFO', 'OK', 'WARN', 'ERROR', 'ACTION')][string]$Level = 'INFO'
    )

    $ts = Get-Date -Format 'yyyy-MM-dd HH:mm:ss'
    $line = "[{0}] [{1}] {2}" -f $ts, $Level, $Message

    $color = switch ($Level) {
        'OK'     { 'Green' }
        'WARN'   { 'Yellow' }
        'ERROR'  { 'Red' }
        'ACTION' { 'Cyan' }
        default  { 'Gray' }
    }
    if (-not $Scheduled) { Write-Host $line -ForegroundColor $color }

    try { Add-Content -LiteralPath $script:LogFile -Value $line -Encoding UTF8 -ErrorAction SilentlyContinue } catch { }
}

function Test-IsAdmin {
    return $script:IsAdmin
}

function Get-TaskActionText {
    param([Parameter(Mandatory = $true)]$Task)

    $parts = @()
    foreach ($a in @($Task.Actions)) {
        $exe = ''
        $arg = ''
        $exeProp = $a.PSObject.Properties['Execute']
        $argProp = $a.PSObject.Properties['Arguments']
        if ($null -ne $exeProp) { $exe = [string]$exeProp.Value }
        if ($null -ne $argProp) { $arg = [string]$argProp.Value }
        $parts += ("{0} {1}" -f $exe, $arg)
    }
    return ($parts -join ' ')
}

function Invoke-RemoveItem {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [switch]$Recurse
    )

    if (-not (Test-Path -LiteralPath $Path)) { return $false }

    $script:Findings++
    $sizeInfo = ''
    try {
        if (-not $Recurse) {
            $item = Get-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
            if ($item -and -not $item.PSIsContainer) {
                $sizeInfo = ' ({0:N1} MB)' -f ($item.Length / 1MB)
            }
        }
    }
    catch { }

    if ($DryRun) {
        Write-Log ("WOULD DELETE: {0}{1}" -f $Path, $sizeInfo) 'ACTION'
        return $true
    }

    if (-not (Test-IsAdmin)) {
        Write-Log ("SKIP (not admin) DELETE: {0}" -f $Path) 'WARN'
        return $false
    }

    try {
        # Strip read-only / hidden / system attributes recursively
        Get-ChildItem -LiteralPath $Path -Force -Recurse -ErrorAction SilentlyContinue | ForEach-Object {
            try { $_.Attributes = 'Normal' } catch { }
        }
        if ($Recurse) {
            Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction Stop
        }
        else {
            $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
            try { $item.Attributes = 'Normal' } catch { }
            Remove-Item -LiteralPath $Path -Force -ErrorAction Stop
        }
        Write-Log ("DELETED: {0}{1}" -f $Path, $sizeInfo) 'OK'
        return $true
    }
    catch {
        Write-Log ("FAILED TO DELETE: {0} -> {1}" -f $Path, $_.Exception.Message) 'ERROR'
        return $false
    }
}

# ---------------------------------------------------------------------------
# Uninstall task mode
# ---------------------------------------------------------------------------
if ($UninstallTask) {
    Write-Log ("Removing scheduled task '{0}'..." -f $TaskDisplayName) 'INFO'
    $existing = Get-ScheduledTask -TaskName $TaskDisplayName -ErrorAction SilentlyContinue
    if ($existing) {
        if ($DryRun) {
            Write-Log ("WOULD UNREGISTER TASK: {0}" -f $TaskDisplayName) 'ACTION'
        }
        elseif (Test-IsAdmin) {
            try {
                Unregister-ScheduledTask -TaskName $TaskDisplayName -Confirm:$false -ErrorAction Stop
                Write-Log ("UNREGISTERED TASK: {0}" -f $TaskDisplayName) 'OK'
            }
            catch {
                Write-Log ("FAILED TO UNREGISTER TASK: {0}" -f $_.Exception.Message) 'ERROR'
            }
        }
    }
    else {
        Write-Log ("Scheduled task '{0}' is not installed." -f $TaskDisplayName) 'INFO'
    }
    if (-not $Scheduled -and -not $DryRun) { Read-Host 'Press Enter to close' | Out-Null }
    exit 0
}

# ---------------------------------------------------------------------------
# Header
# ---------------------------------------------------------------------------
Write-Log '============================================================' 'INFO'
Write-Log ' SpiredmSecure Daily Cleanup' 'INFO'
Write-Log (" Mode: {0} | Admin: {1} | Log: {2}" -f @(
    $(if ($DryRun) { 'DRY RUN (no changes)' } else { 'LIVE CLEANUP' }),
    $script:IsAdmin,
    $script:LogFile
)) 'INFO'
Write-Log '============================================================' 'INFO'

# ---------------------------------------------------------------------------
# 1. Kill malicious / masquerading processes
# ---------------------------------------------------------------------------
Write-Log '--- [1/7] Checking running processes ---' 'INFO'

$suspiciousProcesses = New-Object System.Collections.Generic.List[object]
try {
    $allProcs = Get-CimInstance Win32_Process -ErrorAction Stop

    foreach ($p in $allProcs) {
        $name = [string]$p.Name
        $cmd  = [string]$p.CommandLine
        $exe  = [string]$p.ExecutablePath
        $isBad = $false
        $reason = ''

        if ($name -ieq 'RegAsm.exe' -and ($cmd -match '#system32|^\s*$|^(?!.*\.dll).*$')) {
            $isBad = $true
            $reason = 'RegAsm LOLBin with suspicious command line'
        }

        if ($exe -and $exe -match $IocPathRegex) {
            $isBad = $true
            $reason = 'Runs from known malicious directory'
        }

        if ($name -ieq 'wscript.exe' -and $cmd -match 'npm-cache\\validate\.vbs') {
            $isBad = $true
            $reason = 'Runs malicious npm-cache validate.vbs'
        }

        if ($exe -and $exe -match '\\Start Menu\\Programs\\Startup\\Updater\.exe$') {
            $isBad = $true
            $reason = 'Fake Runtime Broker Updater.exe from Startup'
        }

        if ($isBad) {
            $suspiciousProcesses.Add([pscustomobject]@{
                Pid    = [int]$p.ProcessId
                Name   = $name
                Reason = $reason
                Exe    = $exe
                Cmd    = $cmd
            })
        }
    }
}
catch {
    Write-Log ("Could not enumerate processes: {0}" -f $_.Exception.Message) 'ERROR'
}

if ($suspiciousProcesses.Count -eq 0) {
    Write-Log 'No malicious processes found running.' 'OK'
}
else {
    foreach ($sp in $suspiciousProcesses) {
        $script:Findings++
        $desc = "{0} (PID {1}) - {2} | {3}" -f $sp.Name, $sp.Pid, $sp.Reason, $sp.Exe
        if ($DryRun) {
            Write-Log ("WOULD KILL: {0}" -f $desc) 'ACTION'
        }
        elseif (Test-IsAdmin) {
            try {
                Stop-Process -Id $sp.Pid -Force -ErrorAction Stop
                Write-Log ("KILLED: {0}" -f $desc) 'OK'
            }
            catch {
                # Access denied might mean it is protected; log and continue
                Write-Log ("FAILED TO KILL: {0} -> {1}" -f $desc, $_.Exception.Message) 'ERROR'
            }
        }
        else {
            Write-Log ("SKIP (not admin) KILL: {0}" -f $desc) 'WARN'
        }
    }
}

# Also terminate lingering cmd.exe parents only if they still carry suspicious args
try {
    if (Test-IsAdmin -and -not $DryRun) {
        Get-CimInstance Win32_Process -Filter "Name='cmd.exe'" -ErrorAction SilentlyContinue |
            Where-Object { $_.CommandLine -match $IocPathRegex -or $_.CommandLine -match 'RegAsm\.exe' } |
            ForEach-Object {
                Write-Log ("KILLING suspicious cmd.exe PID {0}" -f $_.ProcessId) 'ACTION'
                Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
            }
    }
}
catch { }

# ---------------------------------------------------------------------------
# 2. Remove malicious scheduled tasks
# ---------------------------------------------------------------------------
Write-Log '--- [2/7] Checking scheduled tasks ---' 'INFO'

$tasksToRemove = New-Object System.Collections.Generic.List[string]

foreach ($n in $IocTaskNames) {
    if (Get-ScheduledTask -TaskName $n -ErrorAction SilentlyContinue) {
        $tasksToRemove.Add($n)
    }
}

foreach ($n in $StaleCcleanerTasks) {
    $t = Get-ScheduledTask -TaskName $n -ErrorAction SilentlyContinue
    if ($t) {
        $a = Get-TaskActionText -Task $t
        if ($a -match '\\Desktop\\tron\\') { $tasksToRemove.Add($n) }
    }
}

# Scan every non-Microsoft task action for IOC paths
try {
    Get-ScheduledTask -ErrorAction SilentlyContinue | ForEach-Object {
        $t = $_
        $actionText = Get-TaskActionText -Task $t
        if ($actionText -match $IocPathRegex -or $actionText -match 'npm-cache\\validate\.vbs') {
            if (-not $tasksToRemove.Contains($t.TaskName)) {
                $tasksToRemove.Add($t.TaskName)
            }
        }
    }
}
catch {
    Write-Log ("Task scan warning: {0}" -f $_.Exception.Message) 'WARN'
}

if ($tasksToRemove.Count -eq 0) {
    Write-Log 'No malicious scheduled tasks found.' 'OK'
}
else {
    foreach ($tn in ($tasksToRemove | Select-Object -Unique)) {
        $script:Findings++
        if ($DryRun) {
            Write-Log ("WOULD REMOVE TASK: {0}" -f $tn) 'ACTION'
        }
        elseif (Test-IsAdmin) {
            try {
                Unregister-ScheduledTask -TaskName $tn -Confirm:$false -ErrorAction Stop
                Write-Log ("REMOVED TASK: {0}" -f $tn) 'OK'
            }
            catch {
                Write-Log ("FAILED TO REMOVE TASK: {0} -> {1}" -f $tn, $_.Exception.Message) 'ERROR'
            }
        }
        else {
            Write-Log ("SKIP (not admin) REMOVE TASK: {0}" -f $tn) 'WARN'
        }
    }
}

# ---------------------------------------------------------------------------
# 3. Remove malicious Run / RunOnce registry entries
# ---------------------------------------------------------------------------
Write-Log '--- [3/7] Checking Run / RunOnce keys ---' 'INFO'

$runValuesRemoved = 0

foreach ($k in $RunKeyPaths) {
    if (-not (Test-Path -LiteralPath $k)) { continue }

    try {
        $props = Get-ItemProperty -LiteralPath $k -ErrorAction Stop
        $names = @($props.PSObject.Properties | Where-Object {
            $_.Name -notmatch '^(PSPath|PSParentPath|PSChildName|PSDrive|PSProvider)$'
        } | ForEach-Object { $_.Name })

        foreach ($vn in $names) {
            $vv = [string]$props.$vn
            $remove = $false

            if ($IocRunValueNames -contains $vn) { $remove = $true }
            foreach ($pat in $IocRunValuePatterns) {
                if ($vv -match $pat) { $remove = $true }
            }

            if ($remove) {
                $script:Findings++
                $runValuesRemoved++
                if ($DryRun) {
                    Write-Log ("WOULD REMOVE RUN VALUE: {0} -> {1} ({2})" -f $k, $vn, $vv) 'ACTION'
                }
                elseif (Test-IsAdmin) {
                    try {
                        Remove-ItemProperty -LiteralPath $k -Name $vn -Force -ErrorAction Stop
                        Write-Log ("REMOVED RUN VALUE: {0} -> {1}" -f $k, $vn) 'OK'
                    }
                    catch {
                        Write-Log ("FAILED TO REMOVE RUN VALUE: {0} -> {1} -> {2}" -f $k, $vn, $_.Exception.Message) 'ERROR'
                    }
                }
                else {
                    Write-Log ("SKIP (not admin) REMOVE RUN VALUE: {0} -> {1}" -f $k, $vn) 'WARN'
                }
            }
        }
    }
    catch {
        Write-Log ("Run key read warning {0}: {1}" -f $k, $_.Exception.Message) 'WARN'
    }
}

if ($runValuesRemoved -eq 0) {
    Write-Log 'No malicious Run/RunOnce values found.' 'OK'
}

# ---------------------------------------------------------------------------
# 4. Check suspicious services pointing at IOC directories
# ---------------------------------------------------------------------------
Write-Log '--- [4/7] Checking services ---' 'INFO'

$svcFound = 0
try {
    Get-CimInstance Win32_Service -ErrorAction Stop |
        Where-Object { $_.PathName -and $_.PathName -match $IocPathRegex } |
        ForEach-Object {
            $svcFound++
            $script:Findings++
            if ($DryRun) {
                Write-Log ("WOULD DELETE SERVICE: {0} -> {1}" -f $_.Name, $_.PathName) 'ACTION'
            }
            elseif (Test-IsAdmin) {
                try {
                    Stop-Service -Name $_.Name -Force -ErrorAction SilentlyContinue
                    & sc.exe delete $_.Name | Out-Null
                    Write-Log ("DELETED SERVICE: {0}" -f $_.Name) 'OK'
                }
                catch {
                    Write-Log ("FAILED TO DELETE SERVICE: {0} -> {1}" -f $_.Name, $_.Exception.Message) 'ERROR'
                }
            }
            else {
                Write-Log ("SKIP (not admin) DELETE SERVICE: {0}" -f $_.Name) 'WARN'
            }
        }
}
catch {
    Write-Log ("Service scan warning: {0}" -f $_.Exception.Message) 'WARN'
}
if ($svcFound -eq 0) { Write-Log 'No malicious services found.' 'OK' }

# ---------------------------------------------------------------------------
# 5. Delete malicious folders / files
# ---------------------------------------------------------------------------
Write-Log '--- [5/7] Removing malicious files and folders ---' 'INFO'

# Hard-coded absolute paths (resolved for the current user) plus common fixed paths
$directoriesToDelete = @($IocDirectories)
$filesToDelete       = @($IocFiles)

# Add explicit profile paths from investigation in case elevated account differs
$userProfile = 'C:\Users\AKSHAYNCEO'
if (Test-Path -LiteralPath $userProfile) {
    $directoriesToDelete += @(
        (Join-Path $userProfile 'AppData\Local\ODIx'),
        (Join-Path $userProfile 'AppData\Local\ODMy'),
        (Join-Path $userProfile 'AppData\Local\ODI5'),
        (Join-Path $userProfile 'AppData\Local\Programs\Common\OneDriveCloud')
    )
    $filesToDelete += @(
        (Join-Path $userProfile 'AppData\Local\npm-cache\validate.vbs'),
        (Join-Path $userProfile 'AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\Updater.exe')
    )
}

$anyDeleted = $false
foreach ($d in ($directoriesToDelete | Select-Object -Unique)) {
    if (Test-Path -LiteralPath $d) {
        $anyDeleted = $true
        Invoke-RemoveItem -Path $d -Recurse | Out-Null
    }
}
foreach ($f in ($filesToDelete | Select-Object -Unique)) {
    if (Test-Path -LiteralPath $f) {
        $anyDeleted = $true
        Invoke-RemoveItem -Path $f | Out-Null
    }
}
if (-not $anyDeleted) {
    Write-Log 'No malicious folders or files remain.' 'OK'
}

# ---------------------------------------------------------------------------
# 6. Firewall block + DNS cache flush
# ---------------------------------------------------------------------------
Write-Log '--- [6/7] Network containment ---' 'INFO'

if ($DryRun) {
    Write-Log ("WOULD ENSURE FIREWALL BLOCK for {0} (in + out)" -f $C2Ip) 'ACTION'
    Write-Log 'WOULD FLUSH DNS CACHE' 'ACTION'
}
elseif (Test-IsAdmin) {
    try {
        $existingRules = @(Get-NetFirewallRule -DisplayName "SpiredmSecure Block C2 $C2Ip" -ErrorAction SilentlyContinue)
        if ($existingRules.Count -lt 2) {
            $script:Findings++
            foreach ($dir in 'Outbound', 'Inbound') {
                $ruleName = "SpiredmSecure Block C2 $C2Ip ($dir)"
                if (-not (Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue)) {
                    New-NetFirewallRule -DisplayName $ruleName -Direction $dir -Action Block `
                        -RemoteAddress $C2Ip -Profile Any -Enabled True -Description 'SpiredmSecure C2 block' | Out-Null
                    Write-Log ("FIREWALL RULE CREATED: {0} -> {1}" -f $dir, $C2Ip) 'OK'
                }
            }
        }
        else {
            Write-Log ("Firewall block for {0} already exists." -f $C2Ip) 'OK'
        }
    }
    catch {
        Write-Log ("Firewall rule warning: {0}" -f $_.Exception.Message) 'WARN'
    }

    try {
        Clear-DnsClientCache -ErrorAction Stop
        Write-Log 'DNS cache flushed.' 'OK'
    }
    catch {
        Write-Log ("DNS flush warning: {0}" -f $_.Exception.Message) 'WARN'
    }
}
else {
    Write-Log 'Skipping firewall/DNS changes (not admin).' 'WARN'
}

# ---------------------------------------------------------------------------
# 7. Optional Defender Quick Scan + post-check
# ---------------------------------------------------------------------------
Write-Log '--- [7/7] Verification ---' 'INFO'

if ($Scan -and -not $DryRun) {
    if (Test-IsAdmin) {
        try {
            Write-Log 'Starting Microsoft Defender Quick Scan...' 'INFO'
            Start-MpScan -ScanType QuickScan -ErrorAction Stop
            Write-Log 'Defender Quick Scan finished.' 'OK'
        }
        catch {
            Write-Log ("Defender scan warning: {0}" -f $_.Exception.Message) 'WARN'
        }
    }
    else {
        Write-Log 'Skipping Defender scan (not admin).' 'WARN'
    }
}

# Post-check: count anything still matching IOCs
$remainingItems = New-Object System.Collections.Generic.List[string]

try {
    Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | ForEach-Object {
        $name = [string]$_.Name
        $cmd  = [string]$_.CommandLine
        $exe  = [string]$_.ExecutablePath
        if (($name -ieq 'RegAsm.exe' -and $cmd -match '#system32') -or
            ($exe -and $exe -match $IocPathRegex)) {
            $remainingItems.Add("process:$($_.Name)($($_.ProcessId))")
        }
    }
} catch { }

try {
    Get-ScheduledTask -ErrorAction SilentlyContinue | ForEach-Object {
        $actionText = Get-TaskActionText -Task $_
        if (($IocTaskNames -contains $_.TaskName) -or ($actionText -match $IocPathRegex)) {
            $remainingItems.Add("task:$($_.TaskName)")
        }
    }
} catch { }

foreach ($d in ($directoriesToDelete | Select-Object -Unique)) {
    if (Test-Path -LiteralPath $d) { $remainingItems.Add("dir:$d") }
}
foreach ($f in ($filesToDelete | Select-Object -Unique)) {
    if (Test-Path -LiteralPath $f) { $remainingItems.Add("file:$f") }
}

$remainingUnique = @($remainingItems | Select-Object -Unique)
$script:Remaining = $remainingUnique.Count

Write-Log '------------------------------------------------------------' 'INFO'
Write-Log (" Summary: {0} finding(s) handled | {1} suspicious item(s) remaining" -f $script:Findings, $script:Remaining) 'INFO'

if ($script:Remaining -gt 0) {
    foreach ($r in $remainingUnique) { Write-Log (" STILL PRESENT: {0}" -f $r) 'WARN' }
    Write-Log ' If items remain, run this script elevated or boot into Safe Mode and re-run.' 'WARN'
}
else {
    Write-Log ' No known malicious items remain.' 'OK'
}
Write-Log '------------------------------------------------------------' 'INFO'

# ---------------------------------------------------------------------------
# Optional: install daily scheduled task
# ---------------------------------------------------------------------------
if ($InstallTask) {
    Write-Log ("Registering daily scheduled task '{0}' for {1}..." -f $TaskDisplayName, $TaskTime) 'INFO'

    if ($DryRun) {
        Write-Log ("WOULD REGISTER TASK: {0} daily at {1} running as {2}\{3} (highest privileges)" -f $TaskDisplayName, $TaskTime, $env:USERDOMAIN, $env:USERNAME) 'ACTION'
    }
    elseif (Test-IsAdmin) {
        try {
            $argLine = '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "{0}" -Scheduled' -f $PSCommandPath
            if ($Scan) { $argLine += ' -Scan' }

            $action    = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $argLine
            $trigger   = New-ScheduledTaskTrigger -Daily -At $TaskTime
            $principal = New-ScheduledTaskPrincipal -UserId ("{0}\{1}" -f $env:USERDOMAIN, $env:USERNAME) -LogonType Interactive -RunLevel Highest
            $settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
                            -StartWhenAvailable -MultipleInstances IgnoreNew -ExecutionTimeLimit (New-TimeSpan -Minutes 30)

            Register-ScheduledTask -TaskName $TaskDisplayName -Action $action -Trigger $trigger `
                -Principal $principal -Settings $settings -Force `
                -Description 'SpiredmSecure daily cleanup of known malware persistence and artifacts.' | Out-Null

            Write-Log ("INSTALLED TASK: {0} (daily at {1}, current user, highest privileges)" -f $TaskDisplayName, $TaskTime) 'OK'
        }
        catch {
            Write-Log ("FAILED TO INSTALL TASK: {0}" -f $_.Exception.Message) 'ERROR'
        }
    }
    else {
        Write-Log 'Skipping task installation (not admin).' 'WARN'
    }
}

if (-not $Scheduled -and -not $DryRun) { Read-Host 'Press Enter to close' | Out-Null }

if ($DryRun) { exit 0 }
if ($script:Remaining -gt 0) { exit 2 }
exit 0
