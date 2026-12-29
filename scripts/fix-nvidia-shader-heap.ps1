# Xiaohu: 1-click NVIDIA shader heap fix (driver setting 0x001ABC0F): 2 GB, 1 GB on cards of 6 GB and less, or -MB.
# Prevents 0x887A0005 (-2005270523) Device Lost crashes caused by NVIDIA's default 512 MiB shader heap.
# Self-elevates via UAC when not running as Administrator, applies `victory.exe nv-profile --mb <MB>`,
# and confirms the updated profile with `victory.exe nv-profile`. Windows PowerShell 5.1 compatible. ASCII only.
param(
    [int]$MB = 2048,
    [string]$Exe = '',
    [switch]$AllowExistingProfile,
    # The second engine's program gets its room as well wherever it is in this folder. With this one it is Native that is about to be
    # played: then it is a failure (4) if only that part did not come off.
    [switch]$Native,
    [switch]$NoPause,
    # The folder for XIAOHU_NV_DXCACHE_DIR=auto, handed to the Administrator step by the one that asked for it.
    [string]$DxCacheDir = ''
)

$ErrorActionPreference = 'Continue'
$scripts = $PSScriptRoot
$repo = Split-Path $scripts -Parent

function Wait-ExitPause {
    if (-not $NoPause) {
        Write-Host ''
        try { Read-Host 'Press Enter to close' | Out-Null } catch { }
    }
}

function Test-IsAdministrator {
    try {
        $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
        $principal = New-Object Security.Principal.WindowsPrincipal($identity)
        return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    } catch {
        return $false
    }
}

if ($MB -ne 1024 -and $MB -ne 2048) {
    Write-Host "ERROR: -MB $MB is not supported. Use 1024 or 2048 (recommended)." -ForegroundColor Red
    Wait-ExitPause
    exit 1
}

$launchChecks = Join-Path $scripts 'launch-checks.ps1'
if (Test-Path -LiteralPath $launchChecks -PathType Leaf) {
    try { . $launchChecks } catch { }
}
if (-not $PSBoundParameters.ContainsKey('MB') -and (Get-Command Resolve-NvidiaShaderHeapMB -ErrorAction SilentlyContinue)) {
    try {
        $menu = Read-VictorySettingsMap (Join-Path $repo 'victory-settings.txt')
        $card = Get-SelectedCard (Get-NamedLine 'ADAPTER' $menu)
        $MB = Resolve-NvidiaShaderHeapMB $false $MB $card ((Get-SimulatedVramMB) -gt 0)
    } catch { }
}

$victory = ''
if ($Exe -and (Test-Path -LiteralPath $Exe -PathType Leaf)) {
    # Preserve junction / fixed launch paths (e.g. bench-junc or XIAOHU_STABLE_PATH) as given.
    $victory = $Exe
}
if (-not $victory -and (Get-Command Resolve-XiaohuExe -ErrorAction SilentlyContinue)) {
    $victory = Resolve-XiaohuExe $repo 'release'
}
if (-not $victory) {
    foreach ($cand in @(
        (Join-Path $repo 'target\release\victory.exe'),
        (Join-Path $repo 'target\release\xiaohu.exe'),
        (Join-Path $repo 'bin\victory.exe'),
        (Join-Path $repo 'bin\xiaohu.exe')
    )) {
        if (Test-Path -LiteralPath $cand -PathType Leaf) {
            $victory = $cand
            break
        }
    }
}
if ($victory -and -not $Exe -and (Get-Command Test-StablePathEnabled -ErrorAction SilentlyContinue) -and (Test-StablePathEnabled -Repo $repo) -and (Get-Command Get-StableExe -ErrorAction SilentlyContinue)) {
    $victory = Get-StableExe $victory $repo
}

# NVIDIA's own shader cache (DXCache) folder and size cap from victory-settings.txt
# (XIAOHU_NV_DXCACHE_DIR / XIAOHU_NV_DXCACHE_MB), applied in the same Administrator step.
$dxArgs = @()
if ((Get-Command Read-VictorySettingsMap -ErrorAction SilentlyContinue) -and (Get-Command Get-NvDxcacheProfileArgs -ErrorAction SilentlyContinue)) {
    try { $dxArgs = @(Get-NvDxcacheProfileArgs (Read-VictorySettingsMap (Join-Path $repo 'victory-settings.txt'))) } catch { $dxArgs = @() }
}
# auto: nv-dxcache in the cache folder of the user who plays, by its name. The Administrator step can run as another Windows
# user, and --isolate-dxcache would then name a folder the game can neither read nor write.
if ($dxArgs -contains '--isolate-dxcache') {
    if (-not $DxCacheDir) {
        try {
            $dxMap = Read-VictorySettingsMap (Join-Path $repo 'victory-settings.txt')
            $dxCache = Get-CacheDir (Get-NamedLine 'CACHE_DIR' $dxMap) $repo $dxMap
            if ($dxCache) { $DxCacheDir = Join-Path $dxCache 'nv-dxcache'; [void][IO.Directory]::CreateDirectory($DxCacheDir) }
        } catch { }
    }
    if ($DxCacheDir) { $dxArgs = @('--dxcache-dir', $DxCacheDir) + @($dxArgs | Where-Object { $_ -ne '--isolate-dxcache' }) }
}

$xiaohuBrand = if (Get-Command Get-XiaohuBrand -ErrorAction SilentlyContinue) { Get-XiaohuBrand $repo } else { 'Xiaohu' }

if (-not $victory -or -not (Test-Path -LiteralPath $victory -PathType Leaf)) {
    Write-Host 'ERROR: victory.exe was not found.' -ForegroundColor Red
    Write-Host "Looked in: $(Join-Path $repo 'target\release\victory.exe') and $(Join-Path $repo 'bin\victory.exe')."
    Write-Host "Build $xiaohuBrand first (run PLAY_FRAMEGEN.cmd once), or extract the full release zip before running this fix."
    Wait-ExitPause
    exit 1
}

$manualCmd = if (Get-Command Format-PowerShellNvHeapCommand -ErrorAction SilentlyContinue) {
    Format-PowerShellNvHeapCommand $victory $MB -AllowExistingProfile:$AllowExistingProfile -ExtraArgs $dxArgs
} else {
    "& '$($victory.Replace("'", "''"))' nv-profile --mb $MB$(if ($AllowExistingProfile) { ' --allow-existing-profile' })$(if ($dxArgs.Count) { ' ' + ($dxArgs -join ' ') })"
}

if (-not (Test-IsAdministrator)) {
    Write-Host "Requesting Administrator permission (UAC) to set NVIDIA shader heap to $MB MiB..."
    # Pass -Exe explicitly across UAC elevation: process-scoped XIAOHU_STABLE_PATH / junction paths do not
    # survive ShellExecuteEx("runas") unless forwarded on the command line.
    $elevArgs = @(
        '-NoProfile',
        '-ExecutionPolicy', 'Bypass',
        '-File', "`"$PSCommandPath`"",
        '-MB', "$MB",
        '-Exe', "`"$victory`""
    )
    if ($AllowExistingProfile) { $elevArgs += '-AllowExistingProfile' }
    if ($NoPause) { $elevArgs += '-NoPause' }
    if ($Native) { $elevArgs += '-Native' }
    if ($DxCacheDir) { $elevArgs += @('-DxCacheDir', "`"$DxCacheDir`"") }
    try {
        $proc = Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -PassThru -ArgumentList $elevArgs
        $rc = if ($null -ne $proc) { [int]$proc.ExitCode } else { 1 }
        if ($rc -eq 0) {
            Write-Host "NVIDIA shader heap fix finished (target: $MB MiB)." -ForegroundColor Green
        } elseif ($rc -eq 3) {
            Write-Host 'NVIDIA shader heap NOT changed: executable belongs to another program''s NVIDIA profile (exit code 3).' -ForegroundColor Yellow
        } elseif ($rc -eq 4) {
            Write-Host "NVIDIA shader heap set for Classic, but NOT for Native (nxiaohu.exe): set it to $MB MiB in NVIDIA Profile Inspector." -ForegroundColor Yellow
        } else {
            Write-Host "NVIDIA shader heap fix exited with code $rc." -ForegroundColor Yellow
        }
        exit $rc
    } catch {
        Write-Host "ERROR: Administrator elevation was canceled or failed: $($_.Exception.Message)" -ForegroundColor Red
        Write-Host 'To apply manually, open an Administrator PowerShell and run:'
        Write-Host "  $manualCmd"
        Wait-ExitPause
        exit 1
    }
}

Write-Host '============================================================'
Write-Host "  $xiaohuBrand - NVIDIA Shader Heap Fix ($MB MiB)"
Write-Host '============================================================'
Write-Host "Engine: $victory"
Write-Host ''
Write-Host "Applying NVIDIA driver profile (0x001ABC0F = $MB MiB)..."
if ($dxArgs.Count) { Write-Host "NVIDIA shader cache (DXCache) from victory-settings.txt: $($dxArgs -join ' ')" }
$nvApplyArgs = @('nv-profile', '--mb', "$MB") + @($dxArgs)
if ($AllowExistingProfile) {
    Write-Host 'Note: -AllowExistingProfile is set (existing non-Xiaohu NVIDIA profiles will also be updated).'
    $nvApplyArgs += '--allow-existing-profile'
}
& $victory @nvApplyArgs
$applyRc = $LASTEXITCODE
Write-Host ''

# The second engine's program (nxiaohu.exe), by itself, and only where nobody else's entry is touched. Where the driver finds its name
# under another program's, nothing is changed, and it is said how to do it by hand.
# $true: it has its room; $false: it has not.
function Set-NativeHeap([int]$ClassicRc = 0) {
    $byHand = { param($of) Write-Host ('Native: NOT changed{0}. To do it by hand: set the shader heap to {1} MiB for nxiaohu.exe in NVIDIA Profile Inspector.' -f $of, $MB) -ForegroundColor Yellow }
    if (-not (Get-Command Test-IsOwnNvidiaProfile -ErrorAction SilentlyContinue)) { return $false }
    # (The program writes UTF-8.)
    $was = $null
    try { $was = [Console]::OutputEncoding; [Console]::OutputEncoding = New-Object Text.UTF8Encoding($false) } catch { }
    try {
        . (Join-Path $scripts 'launcher-native.ps1')
        $ask = { ConvertFrom-NativeHeap ((& $victory nv-profile --exe nxiaohu.exe 2>&1 | ForEach-Object { "$_" }) -join "`n") }
        $heap = & $ask
        if ($heap.Checked -and $heap.HeapMB -ge $MB) { return $true }
        # (One call is for all our programs' names: where Classic's was refused, this one would be too.)
        if ($ClassicRc -ne 0) { & $byHand ''; return $false }
        if (-not $heap.Checked) { & $byHand ' (the driver did not say whose entry it is in)'; return $false }
        if (-not $heap.Ours) { & $byHand (', NVIDIA has it under "' + $heap.Profile + '"'); return $false }
        Write-Host 'Native: setting it for nxiaohu.exe...'
        & $victory nv-profile --mb "$MB" --exe nxiaohu.exe 2>&1 | ForEach-Object { Write-Host "$_" }
        # (Asked again: what counts is what the driver says now.)
        $now = & $ask
        if ($now.Checked -and $now.HeapMB -ge $MB) { Write-Host "Native: confirmed at $($now.HeapMB) MiB." -ForegroundColor Green; return $true }
        & $byHand ''
    } catch { & $byHand " ($($_.Exception.Message))" }
    finally { if ($was) { try { [Console]::OutputEncoding = $was } catch { } } }
    return $false
}
# (Not where nothing could be set at all, as without an NVIDIA card: that is said below, once.)
$nativeHas = if ($applyRc -in 0, 3 -and (Test-Path -LiteralPath (Join-Path $repo 'target\native\xiaohu-native.exe') -PathType Leaf)) { Set-NativeHeap $applyRc } else { $null }
if ($null -ne $nativeHas) { Write-Host '' }

if ($applyRc -eq 3) {
    $optInCmd = if (Get-Command Format-PowerShellNvHeapCommand -ErrorAction SilentlyContinue) {
        Format-PowerShellNvHeapCommand $victory $MB -AllowExistingProfile -ExtraArgs $dxArgs
    } else {
        "& '$($victory.Replace("'", "''"))' nv-profile --mb $MB --allow-existing-profile$(if ($dxArgs.Count) { ' ' + ($dxArgs -join ' ') })"
    }
    $optInHelper = if ($MB -eq 1024) { 'Fix-NVIDIA-ShaderHeap.cmd -MB 1024 -AllowExistingProfile' } else { 'Fix-NVIDIA-ShaderHeap.cmd -AllowExistingProfile' }
    Write-Host 'REFUSED: this executable belongs to another program''s NVIDIA profile (exit code 3).' -ForegroundColor Yellow
    Write-Host 'Nothing was changed. You have two choices:'
    Write-Host '  1. Remove the executable from that profile in NVIDIA Profile Inspector, then run Fix-NVIDIA-ShaderHeap.cmd again.'
    Write-Host '  2. Opt in to updating that existing profile (affects every program in it; nv-profile --remove will not undo it):'
    Write-Host "       $optInHelper"
    Write-Host '     or from an Administrator PowerShell:'
    Write-Host "       $optInCmd"
    Wait-ExitPause
    exit 3
}
if ($applyRc -ne 0) {
    Write-Host "FAILED: $([IO.Path]::GetFileName($victory)) nv-profile --mb $MB exited with code $applyRc." -ForegroundColor Red
    Write-Host 'Make sure an NVIDIA GPU and up-to-date NVIDIA driver (nvapi64.dll) are installed.'
    Wait-ExitPause
    exit $applyRc
}

Write-Host 'Verifying NVIDIA driver profile...'
$verifyOut = @(& $victory nv-profile 2>&1)
$verifyRc = $LASTEXITCODE
foreach ($line in $verifyOut) {
    Write-Host "$line"
}
Write-Host ''

$verifyText = ($verifyOut | ForEach-Object { "$_" }) -join "`n"
$parsed = if (Get-Command ConvertFrom-NvidiaShaderHeapOutput -ErrorAction SilentlyContinue) {
    ConvertFrom-NvidiaShaderHeapOutput -Text $verifyText -IsNvidiaHint:$true -ExeName ([IO.Path]::GetFileName($victory))
} else {
    $null
}
$gotMb = if ($parsed -and $parsed.Checked) { [int]$parsed.HeapMB } else { $null }
if ($null -eq $gotMb) {
    foreach ($line in $verifyOut) {
        $s = "$line".Trim()
        $h = if ($s -match '(?i)shader heap\s+([^,]*)') { $Matches[1] } else { $s }
        if ($s -match '(?i)\.exe:' -and $h -notmatch '(?i)not\s+set' -and $h -match '(?i)(\d+(?:\.\d+)?)\s*MiB') {
            $v = [int][Math]::Round([double]$Matches[1])
            if ($null -eq $gotMb -or $v -lt $gotMb) { $gotMb = $v }
        }
    }
}

if ($parsed -and $parsed.HeapTarget -eq 'ByPath' -and ($null -eq $gotMb -or $gotMb -lt $MB)) {
    Write-Host "WARNING: NVIDIA matches '$victory' by its full path to a different profile than nv-profile --mb writes." -ForegroundColor Yellow
    Write-Host "Set the shader heap to $MB MiB for this executable path in NVIDIA Profile Inspector."
    $exitCode = 1
} elseif ($verifyRc -eq 0 -and $null -ne $gotMb -and $gotMb -ge $MB) {
    Write-Host "SUCCESS: NVIDIA shader heap is confirmed at $gotMb MiB." -ForegroundColor Green
    Write-Host 'Restart the game if it is running so the new shader heap limit takes effect.'
    $exitCode = 0
} elseif ($verifyRc -eq 0) {
    Write-Host "WARNING: Profile update succeeded, but verification did not confirm $MB MiB. Review the output above." -ForegroundColor Yellow
    $exitCode = 1
} else {
    Write-Host "FAILED: Verification ($([IO.Path]::GetFileName($victory)) nv-profile) exited with code $verifyRc." -ForegroundColor Red
    $exitCode = $verifyRc
}

# (4: Classic's program has it, Native's has not.)
if ($Native -and $exitCode -eq 0 -and $nativeHas -eq $false) { $exitCode = 4 }
Wait-ExitPause
exit $exitCode
