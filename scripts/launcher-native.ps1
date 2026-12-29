# The second engine, "Native (beta)": which one PLAY starts, its own folder with a copy of the saves, what it is told of the settings,
# its first setup, and what the launcher does when a start fails. Classic is what everybody has who chose nothing.
# Dot-sourced by launcher-gui.ps1 (after launch-checks.ps1, whose helpers it calls) and by report.ps1; it only defines, nothing
# runs by loading it. ASCII only, Windows PowerShell 5.1 and PowerShell 7. Tried by scripts\tests\launcher-native.ps1.
#
# The rules:
# - XIAOHU_ENGINE=native in victory-settings.txt is the choice; no line, an empty one or any other word is Classic. Without
#   target\native\xiaohu-native.exe there is no choice at all, and Classic starts whatever the line says.
# - Nothing here writes into a folder Classic reads. Native has <home>\data-native (saves, settings.ini, logs) and
#   <home>\cache-native; Get-NativePlace refuses folders that touch Classic's, and Assert-NativeWrite is asked before each write.
# - The saves are copied once, one way, from Classic: every file read back and compared, put in place whole or not at all.
#   Going back to Classic finds everything as it was left.
#
# What is asked of xiaohu-native.exe:
#   config                 prints "data_dir : <folder>" and "cache_dir : <folder>" and changes nothing. If the folders are not the
#                          ones named here, Native is not started.
#   setup "<game exe>"     makes what is missing (the shader pack, the pipelines) and starts no game and no window. A line
#                          "step <n> <of> <label> <done> <total>" says how far it is, "steps done" that nothing is missing,
#                          "failed: <why>" why it stopped. It may be ended at any moment; the next one goes on there. A program
#                          that does not know the word is started right away and then prepares in a window of its own.
#   run "<game exe>" --execute     starts the game and returns 0 once it has begun; else another number, with the reason as its
#                          last words. It asks for no key and waits for nobody.
# In its environment, each behind XIAOHU_NATIVE_: DATA_DIR, CACHE_DIR, HOME (its logs go to logs in there), GAME_DIR, and where
# they are known DLSS_PATH, STREAMLINE_DIR, FSR_PATH, XESS_PATH; CLASSIC_INI and CLASSIC_LINES (Classic's settings.ini and
# victory-settings.txt) and CLASSIC_PLAY (Get-NativePlayLine), from which it takes the settings; and LISTS (the folder with
# Classic's list of pipelines: with it the first setup makes them all before play). All of these are only read. XIAOHU_HOME
# and XIAOHU_DATA_DIR name Classic's folders, so that it keeps out of them and does not run beside Classic. Of Classic's
# other switches it gets none, and no single setting: from its environment a row could not be changed in its own menu.

$NativeProgram = 'target\native\xiaohu-native.exe'
# The game's own program, which that one makes in target\native\native. Before 4.0.0 it was called xiaohu-native.exe as well: whatever
# runs in that folder under either name is ours. (NVIDIA's driver has an entry "x*metrolog.exe", into which each name with an x in
# front falls: this one has an n there.)
$NativeGameProgram = 'nxiaohu.exe'
$NativeTitle = '7952987A'
$NativeEngineKey = 'XIAOHU_ENGINE'
$NativeStartKey = 'native_start'    # in launcher.ini, from a start of Native until it has run for a while
$NativeRadeonKey = 'native_radeon'  # in launcher.ini, while the last start of Native drew with a Radeon
$NativeStableSeconds = 60           # so long with its window up, and the start counts as a good one
$NativeRestartSeconds = 25          # so long after its end it may be starting itself again
# What the first setup takes at the most, in MB: the pack with what lies beside it while it is made, and 1 GB left alone; the
# compiled pipelines with the driver's own share.
$NativePackMB = 3072
$NativePipelinesMB = 7168
$NativeStorageMaxBytes = [int64]2GB

# launcher.native.* of locales\en.json, for a folder where no language file can be read.
$NativeLanguage = ''
$NativeEnglish = @{
    about_classic   = 'The engine you know. Your saves and settings are where they always were.'
    about_native    = 'A new engine, still a beta (NVIDIA cards only for now). It plays a copy of your saves in a folder of its own. Classic keeps yours untouched.'
    again           = 'Try again'
    cancel          = 'Stop, go on later'
    classic         = 'Classic'
    classic_only    = 'This counts for Classic only.'
    close           = 'Close'
    fail_ended      = 'Native ended soon after its start'
    fail_last       = 'The last start of Native did not end well'
    fail_log        = 'Its log: {0}'
    fail_prepare    = 'Native could not be prepared'
    fail_start      = 'Native did not start'
    fail_unknown    = 'It gave no reason.'
    first           = 'The first start prepares the game for your graphics card: many minutes, and about {0} GB of disk space. You can stop at any time.'
    folder_same     = 'Native would share a folder with Classic ({0}). It is not started, so that your saves stay safe.'
    folder_unsure   = 'Native did not confirm its own folder for saves. It is not started, so that your saves stay safe.'
    left            = 'about {0} min left'
    missing         = 'Native is not in this folder, so Classic starts.'
    native          = 'Native (beta)'
    no_game         = 'The game folder is not known yet. Set it on the page This PC first.'
    no_room         = 'Not enough free disk space on {0}: {1} GB are needed, {2} GB are free. Make room and try again, or play with Classic.'
    now_classic     = 'PLAY starts Classic, with your saves as you left them.'
    now_native      = 'PLAY starts Native.'
    prepare_about   = 'This happens once, and again after an update or with another graphics card. The files of your game are only read.'
    prepare_title   = 'Preparing Native'
    progress        = '{0} % of step {1} of {2}'
    row_always      = 'Native always does this.'
    row_unknown     = 'Native does not have this. It counts for Classic only.'
    row_value       = 'Native does not have the choice "{0}" and uses its own.'
    running         = 'Native is running'
    running_block   = 'Native is still running. Close it first.'
    saves_again     = 'Copy my Classic saves again'
    saves_again_ask = 'Copy your Classic saves to Native again? What Native has now is put aside, not deleted.'
    saves_aside     = 'What Native had before is in {0}.'
    saves_busy      = 'The game or an import of saves is still running. Close it and try again.'
    saves_copied    = '{0} saves copied for Native.'
    saves_failed    = 'Your saves could not be copied, so Native was not started. Your Classic saves are unchanged. {0}'
    saves_left      = '{0} save(s) could not be read and were left out.'
    saves_none      = 'There are no Classic saves to copy.'
    saves_unsure    = 'It is not clear which saves Classic plays ({0}). Start Classic once, load your game, close it and try again.'
    new_game        = 'Native would begin a new game.'
    go_on           = 'Start Native now?'
    storage_left    = '{0} photos or other stored files were left out.'
    show_log        = 'Show the log'
    starting        = 'Native is starting'
    step_check      = 'Checking folders and saves...'
    step_pipelines  = 'Compiling for your graphics card'
    step_programs   = 'Converting the shaders of your game'
    stopped         = 'Stopped. What is done is kept, and the next start goes on there.'
    stopping        = 'Stopping...'
    title           = 'Engine'
    pc_files        = 'Files of Native are missing: {0}. Most often a virus scanner has put them away: look in Windows Security, Protection history, restore them and allow this folder. Or unpack the whole package again.'
    pc_windows      = 'Native needs Windows 11, or Windows 10 version 2004 or later. This PC has build {0}. Please update Windows, or play with Classic.'
    pc_no_nvidia    = 'This beta of Native is for NVIDIA cards only, and this PC has {0}. Please play with Classic.'
    pc_other_card   = 'This beta of Native is for NVIDIA cards only, and {0} is the chosen card. Choose the NVIDIA card (XIAOHU_ADAPTER in Settings), or play with Classic.'
    pc_old_card     = '{0} cannot run Native: it has no mesh shaders. Native needs a GeForce GTX 16 or RTX. Please play with Classic.'
    pc_small_card   = '{0} has {1} GB of memory, and Native needs a card with 6 GB or more. Please play with Classic.'
    pc_driver       = 'The NVIDIA driver {0} is too old for Native. Please install the newest one ({1} or later) and restart the PC.'
    pc_vc           = 'Microsoft''s Visual C++ files are missing on this PC ({0}). Install them from {1}, then start again.'
    pc_version      = 'This is another version of the game than Native is made for. Please play with Classic.'
    pc_refused      = 'Windows does not let Native write into {0}. Move the whole Xiaohu folder to a place of your own, for example C:\Games\Xiaohu.'
    ask_smartapp    = 'Smart App Control of Windows is on. It can stop Native, because Native makes a program on this PC that Windows does not know.'
    ask_driver      = 'The NVIDIA driver {0} makes textures flicker on Windows 10. Version {1} or later cures that.'
    ask_memory      = 'Memory and page file together reach only {0} GB, and the game needs about 28 GB. It may crash while loading. Let Windows manage the page file, or make it larger.'
    ask_page        = 'Drive {0} has {1} GB free. If the page file of Windows grows too, {2} GB are needed.'
    ask_battery     = 'The laptop runs on its battery. The game is much slower then: plug it in.'
    ask_heap        = 'NVIDIA''s driver gives Native only {0} MB for shaders. That can crash the game after a while. Set it to {1} MB now? Windows asks for permission once.'
    heap_shared     = 'NVIDIA keeps Native under the entry "{0}", so that entry is changed.'
    heap_failed     = 'NVIDIA''s setting for Native could not be changed. Native starts all the same, but may crash after a while.'
    mode_cut        = 'This card has {0} GB of memory, so Native starts as Series S at 1080p, whatever the mode. You can change that in its menu (F1).'
    scanner         = 'A virus scanner may be holding a file of Native. Allow the folder {0} in it, wait a minute and try again.'
    still_loading   = 'Native is still loading. On a slow drive that takes some minutes.'
    pc_cloud        = '{0} of the game lies only in a cloud folder (OneDrive or similar), not on this PC. Right-click the game folder and choose Always keep on this device, or copy the game to a folder outside the cloud.'
    pc_incomplete   = '{0} of the game is missing or cut short. Copy the whole game folder again.'
    ask_slow        = 'The game or its cache lies on a hard disk or USB drive ({0}). The first setup and loading take much longer, and the picture may stutter. An SSD is better.'
    ask_hags        = 'Windows'' hardware-accelerated GPU scheduling is off. Without it there is no DLSS frame generation. Turn it on under Settings, System, Display, Graphics, and restart the PC.'
    close_ask       = 'Native is still starting. Close the launcher and stop it?'
    ended           = 'The game has ended. The Report page makes a report of that run.'
    ask_dlss        = 'NVIDIA''s DLSS files are missing, so there is no DLSS and no DLSS frame generation. Get-NVIDIA-DLSS.cmd in the Xiaohu folder fetches them.'
    ask_dlss_driver = 'The NVIDIA driver {0} may be too old for DLSS, and Native then plays without it. Version {1} or later is recommended.'
    use_classic     = 'Play with Classic'
}
# For the test on a Radeon, in English alone: these are in no language file.
$NativeTestEnglish = @{
    pc_old_radeon   = '{0} cannot run Native: it has no mesh shaders. Native needs a Radeon RX 6000 or newer. Please play with Classic.'
    ask_fsr         = 'AMD''s files for FSR are missing. Without them the game''s own upscaler draws, which looks softer, and Native cannot generate frames. Get them now from AMD''s own page on GitHub (about 85 MB, once)? A black window shows how far it is, and Native goes on by itself then.'
    fsr_none        = 'AMD''s files for FSR are missing, so the game''s own upscaler draws. Get-AMD-FSR.cmd in the Xiaohu folder fetches them.'
    card_lost       = 'The graphics card stopped in the last run of Native, so PLAY starts Classic now; "Try again" starts Native.'
    try_rays_off    = 'Radeon test, ray tracing OFF: Native is chosen for this window only. Press PLAY.'
    try_rays_on     = 'Radeon test, ray tracing ON: Native is chosen for this window only. Press PLAY.'
    try_card        = 'It draws with the {0}.'
    go_on_prepare   = 'Go on preparing'
    play_anyway     = 'Start the game all the same'
    fail_no_pipes   = 'No shader has been compiled yet. If you start now, the picture stands still again and again while they are compiled in play. Going on with the preparation is better.'
    step_waiting    = 'The graphics driver has been busy with a few shaders for a while. That can take some minutes; if it does not finish, they are set aside and the rest goes on.'
    step_restarted  = 'The graphics driver''s compiler stopped at a shader. It was started again and goes on; shaders it cannot do are set aside.'
    try_rays_small  = 'Ray tracing needs a card with 12 GB of memory, and the {0} has {1} GB: with less the game could stop the card. Please close this window and use PLAY-NATIVE-RADEON.cmd alone.'
    try_no_radeon   = 'This start is for a Radeon with 2 GB of memory of its own or more, and this PC has {0}. Please close this window and start Xiaohu-Launcher.cmd.'
}
# (Without a language: $NativeLanguage of the caller, else as Windows and the settings file say.)
function Get-NativeText([string]$Key, [object[]]$With = @(), [string]$Language = '') {
    if (-not $Language) { $Language = "$NativeLanguage" }
    $english = if ($NativeEnglish.ContainsKey($Key)) { $NativeEnglish[$Key] } else { $NativeTestEnglish[$Key] }
    return (Get-LauncherText "launcher.native.$Key" ([string]$english) $With $Language)
}

# ---- The choice -------------------------------------------------------------------------------------------------

# The program of the second engine in $Repo, '' where it is not there.
function Get-NativeExe([string]$Repo) {
    $exe = Join-Path $Repo $NativeProgram
    if (Test-Path -LiteralPath $exe -PathType Leaf) { return $exe }
    return ''
}

# What the player chose, 'classic' or 'native'. $Menu: the lines of victory-settings.txt.
function Get-EngineChoice($Menu) {
    $v = if ($Menu) { "$($Menu[$NativeEngineKey])".Trim().Trim('"', "'").Trim() } else { '' }
    if ($v -ieq 'native') { return 'native' }
    return 'classic'
}

# What PLAY starts: Native only where it was chosen and is there.
function Get-EngineToStart($Menu, [string]$Repo) {
    if ((Get-EngineChoice $Menu) -eq 'native' -and (Get-NativeExe $Repo)) { return 'native' }
    return 'classic'
}

# What the starter files of the Radeon test ask for (PLAY-NATIVE-RADEON.cmd, PLAY-NATIVE-RADEON-RAYS.cmd: XIAOHU_NATIVE_TRY), as the
# variables Native's programs get then; $null for any other start. They count for the window that file opened and are written
# nowhere. The two differ in the rays alone, whatever is set elsewhere, and in the word Native writes its record under. Generated
# frames are off in both, also where Classic has them on: its choice would come before the Play page's.
function Get-NativeTry {
    $rays = switch ("$env:XIAOHU_NATIVE_TRY".Trim()) { 'radeon' { 'off' } 'radeon-rays' { 'hardware' } default { '' } }
    if (-not $rays) { return $null }
    return @{ XIAOHU_NATIVE_ANY_CARD = '1'; XIAOHU_NATIVE_RAY_TRACING = $rays; XIAOHU_NATIVE_FRAME_GENERATION = 'off'; XIAOHU_NATIVE_RECORD = $(if ($rays -eq 'off') { 'rays-off' } else { 'rays-on' }) }
}

# ---- Folders ----------------------------------------------------------------------------------------------------

function ConvertTo-PlainPath([string]$Path) {
    if (-not "$Path".Trim()) { return '' }
    $p = $Path.Trim()
    if ($p.StartsWith('\\?\UNC\', [StringComparison]::OrdinalIgnoreCase)) { $p = "\\$($p.Substring(8))" } elseif ($p.StartsWith('\\?\')) { $p = $p.Substring(4) }
    try { return [IO.Path]::GetFullPath($p).TrimEnd('\') } catch { return $p.TrimEnd('\') }
}
# Whether $Path is $Dir or lies in it.
function Test-PathWithin([string]$Path, [string]$Dir) {
    $p = ConvertTo-PlainPath $Path; $d = ConvertTo-PlainPath $Dir
    if (-not $p -or -not $d) { return $false }
    return $p -ieq $d -or $p.StartsWith("$d\", [StringComparison]::OrdinalIgnoreCase)
}
# Where a link (a symbolic one or a junction) leads, '' for anything else. What OneDrive and its like look after carries the same
# mark in its attributes and leads nowhere: Windows' own word for the kind of link tells them apart.
function Get-LinkTarget([string]$Path) {
    $p = ConvertTo-LongPath $Path
    try { $a = [IO.File]::GetAttributes($p) }
    catch {
        $e = $_.Exception.GetBaseException()
        if ($e -is [IO.FileNotFoundException] -or $e -is [IO.DirectoryNotFoundException]) { return '' }
        throw $e
    }
    if (-not ($a -band [IO.FileAttributes]::ReparsePoint)) { return '' }
    $i = if ($a -band [IO.FileAttributes]::Directory) { New-Object IO.DirectoryInfo($p) } else { New-Object IO.FileInfo($p) }
    if ("$($i.LinkType)" -notin 'Junction', 'SymbolicLink') { return '' }
    $to = "$(@($i.Target)[0])"
    if (-not $to) { throw "the folder link $Path could not be resolved; check the folder in victory-settings.txt or play with Classic" }
    return $to
}
function Test-LinkFolder([string]$Path) { return [bool](Get-LinkTarget $Path) }
# A path with every link in it followed, as far as it is there.
function Resolve-RealPath([string]$Path) {
    $p = ConvertTo-PlainPath $Path
    for ($n = 0; $p -and $n -lt 40; $n++) {
        $root = [IO.Path]::GetPathRoot($p); $at = $root; $again = $false
        $parts = @($p.Substring($root.Length) -split '\\' | Where-Object { $_ })
        for ($i = 0; $i -lt $parts.Count; $i++) {
            $up = $at; $at = [IO.Path]::Combine($at, $parts[$i])
            $to = Get-LinkTarget $at
            if (-not $to) { continue }
            $to = $to -replace '^\\\?\?\\', ''
            if (-not [IO.Path]::IsPathRooted($to)) { $to = [IO.Path]::Combine($up, $to) }
            $p = ConvertTo-PlainPath ((@($to.TrimEnd('\')) + @($parts | Select-Object -Skip ($i + 1))) -join '\')
            $again = $true
            break
        }
        if (-not $again) { return $p }
    }
    throw "the folder $Path could not be resolved (too many links); check the folder in victory-settings.txt or play with Classic"
}

# Where Native keeps what is its own, and where Classic has its saves. Trouble: why Native must not start with these folders.
# XIAOHU_NATIVE_DATA_DIR and XIAOHU_NATIVE_CACHE_DIR (victory-settings.txt, else the window) name others.
function Get-NativePlace($Menu, [string]$Repo) {
    $o = @{ Home = ''; Data = ''; Cache = ''; Title = ''; Logs = ''; ClassicData = ''; ClassicCache = ''; ClassicIni = ''; ClassicLines = ''; Playthroughs = $false; Trouble = '' }
    $appHome = Resolve-AppHome $Menu $Repo
    $o.Home = "$($appHome.Path)"
    $o.Trouble = Get-FolderTrouble $Menu $Repo
    $o.ClassicData = Get-GameDataDir $Menu $Repo
    $o.ClassicCache = Get-CacheDir "$(if ($Menu) { $Menu['VICTORY_CACHE_DIR'] })" $Repo $Menu
    foreach ($of in @('Data', 'NATIVE_DATA_DIR', 'data-native'), @('Cache', 'NATIVE_CACHE_DIR', 'cache-native')) {
        $named = ''
        foreach ($v in $(if ($Menu) { $Menu["XIAOHU_$($of[1])"] }), [Environment]::GetEnvironmentVariable("XIAOHU_$($of[1])")) { if (-not $named) { $named = "$v".Trim().Trim('"').Trim() } }
        if ($named) {
            $r = Resolve-NamedFolder $named $Repo
            $o[$of[0]] = $r.Path
            if ($r.Why -and -not $o.Trouble) { $o.Trouble = "XIAOHU_$($of[1]): $($r.Why)" }
        } elseif ($o.Home) { $o[$of[0]] = Join-Path $o.Home $of[2] }
    }
    if (-not $o.Trouble -and (-not $o.Data -or -not $o.Cache)) { $o.Trouble = Get-NativeText 'folder_unsure' }
    if ($o.Trouble) { return $o }
    # Neither in one another's, both ways and by whatever links: a folder may well lie on another drive by one.
    $o.Title = Join-Path $o.Data $NativeTitle
    try {
        $own = @($o.Data, $o.Cache | ForEach-Object { Resolve-RealPath $_ })
        $classic = @($o.ClassicData, $o.ClassicCache, (Join-Path $o.Home 'data'), (Join-Path $o.Home 'cache'), (Join-Path $o.Home 'logs') | Where-Object { $_ } | ForEach-Object { Resolve-RealPath $_ })
        foreach ($p in $own) { foreach ($c in $classic) { if ((Test-PathWithin $p $c) -or (Test-PathWithin $c $p)) { $o.Trouble = Get-NativeText 'folder_same' @($p) } } }
        if ((Test-PathWithin $own[0] $own[1]) -or (Test-PathWithin $own[1] $own[0])) { $o.Trouble = Get-NativeText 'folder_same' @($o.Data) }
        if (Test-LinkFolder $o.Title) { $o.Trouble = Get-NativeText 'folder_same' @($o.Title) }
    } catch { $o.Trouble = "$(Get-NativeText 'folder_unsure') $($_.Exception.GetBaseException().Message)" }
    # Off in Classic without a word from the player (ON_BY_DEFAULT in playthroughs.rs).
    $o.Playthroughs = (Get-NamedLine 'PLAYTHROUGHS' $Menu) -in '1', 'on', 'true', 'yes'
    $o.Logs = Join-Path $o.Data 'logs'
    $o.ClassicIni = Get-TitleIniPath $Menu $Repo
    # (Where this folder has no file of lines yet, Classic takes the one in its home.)
    $o.ClassicLines = Join-Path $Repo 'victory-settings.txt'
    if (-not [IO.File]::Exists($o.ClassicLines) -and [IO.File]::Exists((Join-Path $o.Home 'victory-settings.txt'))) { $o.ClassicLines = Join-Path $o.Home 'victory-settings.txt' }
    return $o
}

# Asked before every write: throws for a path that is not in Native's own folders.
function Assert-NativeWrite([string]$Path, $Place) {
    if ($Place.Trouble) { throw $Place.Trouble }
    if (-not (Test-PathWithin $Path $Place.Data) -and -not (Test-PathWithin $Path $Place.Cache)) { throw "refusing to write outside Native's own folders: $Path" }
    if (Test-PathWithin $Path $Place.ClassicData) { throw "refusing to write where Classic keeps its saves: $Path" }
}

# ---- The saves: one copy, one way -------------------------------------------------------------------------------
# Read as Classic reads them (crates\xiaohu-hle\src\modules\xgamesave.rs, playthroughs.rs; apps\xiaohu\src\run.rs). What cannot
# be read, or can be meant in two ways, stops the start with words for the player: a new game in its place would look like
# lost saves.

# file, dir or none. Anything but "it is not there" is an error, and not an empty folder.
function Get-PathKind([string]$Path) {
    try { $a = [IO.File]::GetAttributes((ConvertTo-LongPath $Path 300)) }
    catch {
        $e = $_.Exception.GetBaseException()
        if ($e -is [IO.FileNotFoundException] -or $e -is [IO.DirectoryNotFoundException]) { return 'none' }
        throw $e
    }
    if ($a -band [IO.FileAttributes]::Directory) { return 'dir' }
    return 'file'
}
function Get-SubFolders([string]$Dir) { if ((Get-PathKind $Dir) -eq 'dir') { return @([IO.Directory]::GetDirectories((ConvertTo-LongPath $Dir 300))) }; return @() }
# Whether there is a file anywhere in a folder. (Asked whole, not one by one: a search that is left half way keeps the folder
# open for a while, and Windows then moves no folder around it.)
function Test-FileInside([string]$Dir) {
    if ((Get-PathKind $Dir) -ne 'dir') { return $false }
    if ([IO.Directory]::GetFiles((ConvertTo-LongPath $Dir 300)).Length) { return $true }
    foreach ($d in Get-SubFolders $Dir) { if (Test-FileInside $d) { return $true } }
    return $false
}
# A file's bytes; one that a scanner or a sync program holds is waited for.
function Read-HeldBytes([string]$Path) {
    for ($try = 0; ; $try++) {
        try { return , [IO.File]::ReadAllBytes((ConvertTo-LongPath $Path 300)) }
        catch {
            $e = $_.Exception.GetBaseException()
            if ($try -ge 6 -or $e -is [IO.FileNotFoundException] -or $e -is [IO.DirectoryNotFoundException]) { throw $e }
            Start-Sleep -Milliseconds (50 * ($try + 1))
        }
    }
}

# A save's name as a file name and back: letters, digits, - and _ stay, every other byte is %XX. $null: no such name.
function ConvertTo-SaveFile([string]$Name) {
    return (@([Text.Encoding]::UTF8.GetBytes($Name) | ForEach-Object { if (($_ -ge 48 -and $_ -le 57) -or ($_ -ge 65 -and $_ -le 90) -or ($_ -ge 97 -and $_ -le 122) -or $_ -in 45, 95) { [string][char]$_ } else { '%{0:X2}' -f $_ } }) -join '')
}
function ConvertFrom-SaveFile([string]$File) {
    if (-not $File -or $File -notmatch '^(?:[A-Za-z0-9_-]|%[0-9A-F]{2})+$') { return $null }
    $b = @([regex]::Matches($File, '%([0-9A-F]{2})|(.)') | ForEach-Object { if ($_.Groups[1].Success) { [Convert]::ToByte($_.Groups[1].Value, 16) } else { [byte][char]$_.Groups[2].Value } })
    try { $name = (New-Object Text.UTF8Encoding($false, $true)).GetString([byte[]]$b) } catch { return $null }
    if ((ConvertTo-SaveFile $name) -cne $File) { return $null }
    return $name
}
# The folder of a save: its name, cut to 100 letters, and a sum of all of it (FNV-1a, 64 bits).
function Get-SaveFolderName([string]$Name) {
    $h = [bigint]::Parse('14695981039346656037'); $whole = [bigint]::Pow(2, 64)
    foreach ($b in [Text.Encoding]::UTF8.GetBytes($Name)) { $low = [int]($h % 256); $h = (($h - $low + ($low -bxor [int]$b)) * [bigint]1099511628211) % $whole }
    $f = ConvertTo-SaveFile $Name
    if ($f.Length -gt 100) { $f = $f.Substring(0, 100) }
    return "$f~$('{0:x16}' -f [uint64]$h)"
}

# The names in a version's manifest: each behind its length, four bytes. $null where it is none.
function Read-SaveManifest([byte[]]$Bytes) {
    $names = New-Object System.Collections.ArrayList
    $strict = New-Object Text.UTF8Encoding($false, $true)
    $at = 0
    while ($at -lt $Bytes.Length) {
        if ($at + 4 -gt $Bytes.Length) { return $null }
        $n = [BitConverter]::ToUInt32($Bytes, $at)
        $at += 4
        if ($n -gt $Bytes.Length - $at) { return $null }
        try { [void]$names.Add($strict.GetString($Bytes, $at, [int]$n)) } catch { return $null }
        $at += [int]$n
    }
    if ($names.Count -lt 2) { return $null }
    return , $names
}
function New-SaveManifest([string[]]$Names) {
    $m = New-Object IO.MemoryStream
    foreach ($s in $Names) { $b = [Text.Encoding]::UTF8.GetBytes($s); $m.Write([BitConverter]::GetBytes([uint32]$b.Length), 0, 4); $m.Write($b, 0, $b.Length) }
    return , $m.ToArray()
}

# The newest whole version of a save (a folder "<name>~<16 digits>"): its number and its files. $null where it has none. A
# version that is damaged is passed over for the one before it; one that cannot be read is an error.
function Get-WholeSaveVersion([string]$Dir) {
    $folder = [IO.Path]::GetFileName($Dir)
    $all = @(Get-SubFolders $Dir | ForEach-Object {
            if ([IO.Path]::GetFileName($_) -match '^v(0|[1-9]\d{0,17})$') { [pscustomobject]@{ N = [int64]$Matches[1]; Path = $_ } }
        } | Sort-Object N -Descending)
    foreach ($v in $all) {
        if ((Get-PathKind "$($v.Path)\manifest") -ne 'file') { continue }
        $names = Read-SaveManifest (Read-HeldBytes "$($v.Path)\manifest")
        # (Its own name has to be the one its folder is made of: neither engine takes it otherwise.)
        if ($null -eq $names -or (Get-SaveFolderName $names[0]) -ine $folder) { continue }
        $parts = $names.Count - 2
        $files = @('manifest')
        if ((Get-PathKind "$($v.Path)\blobs") -eq 'file') {
            $said = Read-HeldBytes "$($v.Path)\blobs"
            if ($said.Length -ne 4 -or [BitConverter]::ToUInt32($said, 0) -ne $parts) { continue }
            $files += 'blobs'
        }
        for ($i = 0; $i -lt $parts; $i++) { $files += "$i" }
        if (@($files | Where-Object { (Get-PathKind "$($v.Path)\$_") -ne 'file' }).Count) { continue }
        return [pscustomobject]@{ N = $v.N; Path = $v.Path; Files = $files }
    }
    return $null
}

# A save in the form of the first versions: a folder with its plain name, its parts in it under their names. What it is as
# version 1 of today's form, file -> bytes; $null for any other folder, such as copies a player keeps there.
function Get-OldFormSave([string]$Dir) {
    $name = ConvertFrom-SaveFile ([IO.Path]::GetFileName($Dir))
    if (-not $name -or (Get-SubFolders $Dir).Count) { return $null }
    $parts = New-Object 'System.Collections.Generic.SortedDictionary[string,byte[]]' ([StringComparer]::Ordinal)
    $display = ''; $any = $false
    foreach ($f in [IO.Directory]::GetFiles((ConvertTo-LongPath $Dir 300))) {
        $file = [IO.Path]::GetFileName($f)
        if ($file -in 'desktop.ini', 'thumbs.db') { continue }
        $any = $true
        if ($file -ceq '.display') { $display = [Text.Encoding]::UTF8.GetString((Read-HeldBytes $f)); continue }
        $part = ConvertFrom-SaveFile $file
        if (-not $part) { return $null }
        $bytes = Read-HeldBytes $f
        # (A copy of a version folder holds one of our manifests.)
        if ($file -ceq 'manifest' -and $null -ne (Read-SaveManifest $bytes)) { return $null }
        $parts[$part] = $bytes
    }
    if (-not $any) { return $null }
    $files = [ordered]@{ manifest = (New-SaveManifest (@($name, $display) + @($parts.Keys))); blobs = [BitConverter]::GetBytes([uint32]$parts.Count) }
    $i = 0
    foreach ($k in $parts.Keys) { $files["$i"] = $parts[$k]; $i++ }
    return @{ Folder = (Get-SaveFolderName $name); Files = $files }
}

# Whether Native has a save of its own, in any of its profiles. (The game's settings alone are none.)
function Test-NativeSaves($Place) {
    foreach ($at in @($Place.Title) + @(Get-SubFolders (Join-Path $Place.Title 'profiles'))) {
        foreach ($user in Get-SubFolders (Join-Path $at 'saves')) {
            foreach ($scid in Get-SubFolders $user) {
                foreach ($slot in Get-SubFolders $scid) { if ([IO.Path]::GetFileName($slot) -notlike 'SettingsProfileSettings*' -and (Test-FileInside $slot)) { return $true } }
            }
        }
    }
    return $false
}

function Stop-Unsure([string]$What) { throw (Get-NativeText 'saves_unsure' @($What)) }

# Classic's folder of the title: 7952987A, or 00000000, where versions before had the saves of every player whose game names
# no number of its own, and where those play on (plays_on_zero_id in run.rs).
function Get-ClassicTitleFolder($Place, [string]$GameDir) {
    $real = Join-Path $Place.ClassicData $NativeTitle; $zero = Join-Path $Place.ClassicData '00000000'
    if (-not (Test-FileInside (Join-Path $zero 'saves'))) { return $real }
    if (-not (Test-FileInside (Join-Path $real 'saves'))) { return $zero }
    if (@(Get-SubFolders (Join-Path $real 'save-backups') | Where-Object { [IO.Path]::GetFileName($_) -like 'zero-id-recovery-*' }).Count) { return $real }
    # Saves in both: the game's own file decides, as it does for Classic.
    $config = if ($GameDir) { Join-Path $GameDir 'MicrosoftGame.config' } else { '' }
    if (-not $GameDir -or -not [IO.Directory]::Exists($GameDir)) { Stop-Unsure '7952987A, 00000000' }
    if ((Get-PathKind $config) -ne 'file') { return $zero }
    $text = [Text.Encoding]::UTF8.GetString((Read-HeldBytes $config))
    if ($text -notmatch '<TitleId>\s*(?:0[xX])?([0-9A-Fa-f\s]+?)\s*</TitleId>') { return $zero }
    $named = ($Matches[1] -replace '\s', '').TrimStart('0')
    if (-not $named) { return $zero }
    if ($named -ine $NativeTitle) { Stop-Unsure $named }
    return $real
}

# Where the saves lie that Classic would play now. Throws where that cannot be told.
function Get-ClassicSaveSource($Place, [string]$GameDir = '') {
    $title = Get-ClassicTitleFolder $Place $GameDir
    $id = [IO.Path]::GetFileName($title)
    $o = @{ Title = $title; Of = $(if ($id -eq '00000000') { $id } else { 'first' }); At = $title; Common = ''; Zero = $id -eq '00000000' }
    # (Off, Classic plays the first one whatever stands there.)
    if ($Place.Playthroughs) {
        $all = Join-Path $title 'playthroughs'
        $chosen = Join-Path $all 'chosen.txt'
        if ((Get-PathKind $chosen) -eq 'none') {
            if (@(Get-SubFolders $all | Where-Object { [IO.Path]::GetFileName($_) -match '^p\d{8}-\d{6}(?:-\d{1,3})?$' }).Count) { Stop-Unsure 'playthroughs\chosen.txt' }
        } else {
            $text = [Text.Encoding]::UTF8.GetString((Read-HeldBytes $chosen)).TrimStart([char]0xFEFF)
            if ($text -cnotmatch '^xiaohu playthrough chosen 1\r?\nplaythrough=(first|p\d{8}-\d{6}(?:-\d{1,3})?)\r?\nend\s*$') { Stop-Unsure 'playthroughs\chosen.txt' }
            if ($Matches[1] -ne 'first') {
                $o.Of = $Matches[1]
                if ((Get-PathKind (Join-Path $all $o.Of)) -ne 'dir') { Stop-Unsure "playthroughs\$($o.Of)" }
                $o.At = Join-Path $all "$($o.Of)\$id"
                $o.Common = Join-Path $title 'saves'
            }
        }
    }
    # An import that was cut off has the saves in a folder of its own until Classic starts and puts them back.
    if (-not (Test-FileInside (Join-Path $o.At 'saves')) -and @(Get-SubFolders $o.At | Where-Object { [IO.Path]::GetFileName($_) -like '.import-apply-*' -and (Test-FileInside $_) }).Count) { Stop-Unsure '.import-apply' }
    return $o
}

# Bytes put on the disk before they count, and read back. Returns their SHA-256.
function Write-FileProved([byte[]]$Bytes, [string]$To) {
    $long = ConvertTo-LongPath $To 300
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($long))
    $f = New-Object IO.FileStream($long, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $f.Write($Bytes, 0, $Bytes.Length); $f.Flush($true) } finally { $f.Dispose() }
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $a = [BitConverter]::ToString($sha.ComputeHash($Bytes)) -replace '-', ''
        $b = [BitConverter]::ToString($sha.ComputeHash((Read-HeldBytes $To))) -replace '-', ''
    } finally { $sha.Dispose() }
    if ($a -cne $b) { throw "the copied file $([IO.Path]::GetFileName($To)) did not match the original; check the disk and the virus scanner, then try again" }
    return $a.ToLowerInvariant()
}
# By its content, never as a second name of the same file: Native would write into Classic's then.
function Copy-FileProved([string]$From, [string]$To) { return (Write-FileProved (Read-HeldBytes $From) $To) }

# The files below a folder as copy jobs. A link is not followed and counted in $Left; so is what goes over $Most bytes.
function Get-TreeJobs([string]$Dir, [string]$To, [hashtable]$Left, [int64]$Most = [int64]::MaxValue) {
    $jobs = New-Object System.Collections.ArrayList
    if ((Get-PathKind $Dir) -ne 'dir') { return , $jobs }
    $root = ConvertTo-LongPath $Dir 300
    $sum = [int64]0
    $dirs = New-Object System.Collections.Queue
    $dirs.Enqueue($root)
    while ($dirs.Count) {
        $d = $dirs.Dequeue()
        foreach ($sub in [IO.Directory]::GetDirectories($d)) { if (Test-LinkFolder $sub) { $Left.N++ } else { $dirs.Enqueue($sub) } }
        foreach ($f in @([IO.Directory]::GetFiles($d) | ForEach-Object { New-Object IO.FileInfo($_) } | Sort-Object LastWriteTimeUtc -Descending)) {
            if ((Test-LinkFolder $f.FullName) -or $sum + $f.Length -gt $Most) { $Left.N++; continue }
            $sum += $f.Length
            [void]$jobs.Add(@{ From = $f.FullName; To = "$To$($f.FullName.Substring($root.Length))"; Size = $f.Length })
        }
    }
    return , $jobs
}

# Whether Native plays with its folder now: it holds the file "playing" open for itself alone.
function Test-NativePlaying($Place) {
    $at = Join-Path $Place.Title 'playing'
    if ((Get-PathKind $at) -eq 'none') { return $false }
    try { (New-Object IO.FileStream((ConvertTo-LongPath $at 300), [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)).Dispose(); return $false }
    catch { return (Get-PathKind $at) -ne 'none' }
}

# Holds what keeps Classic (and Native while it plays) from these saves: .saves-in-use, as an import does, and the file each
# game holds while it runs. They are only opened, never made. An older Classic has none, so its program must not run either:
# $Running says whether one does. Ok is false while somebody plays or where that cannot be told; the Files are to be closed.
function Lock-ClassicSaves($Place, [scriptblock]$Running = { @(Get-GameProcesses).Count -gt 0 }) {
    $o = @{ Ok = $false; Files = (New-Object System.Collections.ArrayList) }
    try {
        if (Test-NativePlaying $Place) { return $o }
        if (& $Running) { return $o }
        $files = @()
        if ((Get-PathKind $Place.ClassicData) -eq 'dir') { $files = @([IO.Directory]::GetFiles((ConvertTo-LongPath $Place.ClassicData 300), '.*-in-use') | Where-Object { [IO.Path]::GetFileName($_) -match '^\.(?:saves|game-[0-9A-Fa-f]{8})-in-use$' }) }
        foreach ($at in $files) {
            $f = New-Object IO.FileStream($at, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
            [void]$o.Files.Add($f)
            if ($at -like '*.saves-in-use') { $f.Lock(0, [long]::MaxValue) } else { $f.Lock(1073741824, 1) }
        }
        $o.Ok = $true
    } catch { }
    if (-not $o.Ok) { Unlock-ClassicSaves $o }
    return $o
}
function Unlock-ClassicSaves($Lock) { foreach ($f in $Lock.Files) { try { $f.Dispose() } catch { } }; $Lock.Files.Clear() }

function Get-AsideName([string]$Title) {
    $aside = "$Title.before-$((Get-Date).ToString('yyyyMMdd-HHmmss', [Globalization.CultureInfo]::InvariantCulture))"
    for ($i = 2; (Get-PathKind $aside) -ne 'none'; $i++) { $aside = ($aside -replace '_\d+$', '') + "_$i" }
    return $aside
}
# Renames a folder. A virus scanner holds a file in it for a moment, and Windows refuses then: tried again for some seconds.
function Move-NativeFolder([string]$From, [string]$To, [int]$Tries = 25) {
    for ($i = 1; ; $i++) {
        try { [IO.Directory]::Move($From, $To); return }
        catch { if ($i -ge $Tries -or -not [IO.Directory]::Exists($From) -or [IO.Directory]::Exists($To)) { throw }; Start-Sleep -Milliseconds 200 }
    }
}
# What a copy that was cut off (power, a closed launcher) left in Native's folder: the old folder goes back into its place where
# the new one had not come into it, and half made copies nobody works on go.
function Repair-NativeCopy($Place) {
    $long = { param($p) ConvertTo-LongPath $p 300 }
    foreach ($swap in @(Get-SubFolders $Place.Data | Where-Object { [IO.Path]::GetFileName($_) -match "^$NativeTitle\.swap-" } | Sort-Object -Descending)) {
        Assert-NativeWrite $swap $Place
        if ((Get-PathKind $Place.Title) -ne 'none' -and (Get-PathKind (Join-Path $Place.Title 'seeded-from.txt')) -eq 'none' -and -not (Test-NativeSaves $Place)) {
            # (A start in between has made an empty one.)
            Move-NativeFolder (& $long $Place.Title) (& $long (Get-AsideName $Place.Title))
        }
        if ((Get-PathKind $Place.Title) -eq 'none') { Move-NativeFolder $swap (& $long $Place.Title) } else { Move-NativeFolder $swap (& $long (Get-AsideName $Place.Title)) }
    }
    foreach ($half in @(Get-SubFolders $Place.Data | Where-Object { [IO.Path]::GetFileName($_) -match '^\.seed-native-[0-9a-f-]+$' })) {
        Assert-NativeWrite $half $Place
        $owner = "$half\.owner"
        try {
            if ((Get-PathKind $owner) -eq 'file') { (New-Object IO.FileStream($owner, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)).Dispose() }
            elseif (((Get-Date) - [IO.Directory]::GetLastWriteTime($half)).TotalMinutes -lt 10) { continue }
            [IO.Directory]::Delete($half, $true)
        } catch { }   # (Another launcher is copying there now.)
    }
}

# Copies Classic's saves (the newest whole version of each), the files the game stored beside them, and the trophies into
# Native's folder. -Again: also where Native has saves; what it had is put aside whole and never deleted.
# Returns State: kept (Native has saves of its own), copied, none (Classic has no save, and nothing was changed), busy, failed.
# Saves; Left: saves no version of which is whole; StorageLeft: stored files left out; Aside; Why.
function Copy-ClassicSaves($Place, [string]$GameDir = '', [switch]$Again, [int64]$FreeMB = -2, [scriptblock]$Running = { @(Get-GameProcesses).Count -gt 0 }) {
    $o = @{ State = 'failed'; Saves = 0; Left = 0; StorageLeft = 0; Aside = ''; Why = '' }
    if ($Place.Trouble) { $o.Why = $Place.Trouble; return $o }
    $lock = $null; $owner = $null
    $stage = Join-Path $Place.Data ".seed-native-$([guid]::NewGuid().ToString())"
    try {
        if (Test-NativePlaying $Place) { $o.State = 'busy'; $o.Why = Get-NativeText 'saves_busy'; return $o }
        Repair-NativeCopy $Place
        $has = Test-NativeSaves $Place
        if (-not $Again -and $has) { $o.State = 'kept'; return $o }
        $lock = Lock-ClassicSaves $Place $Running
        if (-not $lock.Ok) { $o.State = 'busy'; $o.Why = Get-NativeText 'saves_busy'; return $o }
        $from = Get-ClassicSaveSource $Place $GameDir
        Assert-NativeWrite $stage $Place

        # What is to be copied, all of it looked at before anything is written.
        $jobs = New-Object System.Collections.ArrayList
        $user = '0009000000000001'; $ours = "00000000-0000-0000-0000-0000$($NativeTitle.ToLowerInvariant())"; $zero = '00000000-0000-0000-0000-000000000000'
        $slots = @{}; $elsewhere = 0
        $sources = @(@{ Dir = (Join-Path $from.At 'saves'); Only = $false })
        if ($from.Common) { $sources += @{ Dir = $from.Common; Only = $true } }
        foreach ($src in $sources) {
            foreach ($scid in Get-SubFolders (Join-Path $src.Dir $user)) {
                $scidName = [IO.Path]::GetFileName($scid)
                # (Of a game without a number of its own; the same saves, and Native knows them by the number.)
                if ($from.Zero -and $scidName -eq $zero) { $scidName = $ours }
                $found = New-Object System.Collections.ArrayList
                $folders = @(Get-SubFolders $scid | Where-Object { [IO.Path]::GetFileName($_) -notmatch '\.' })
                foreach ($slot in @($folders | Where-Object { [IO.Path]::GetFileName($_) -like '*~*' })) {
                    $v = Get-WholeSaveVersion $slot
                    if ($null -eq $v) { if (-not $src.Only -and (Test-FileInside $slot)) { $o.Left++ }; continue }
                    [void]$found.Add(@{ Name = [IO.Path]::GetFileName($slot); Jobs = @($v.Files | ForEach-Object { @{ From = "$($v.Path)\$_"; To = "v$([Math]::Max([int64]1, $v.N))\$_"; Size = (New-Object IO.FileInfo("$($v.Path)\$_")).Length } }) })
                }
                foreach ($old in @($folders | Where-Object { [IO.Path]::GetFileName($_) -notlike '*~*' })) {
                    $s = Get-OldFormSave $old
                    # (Where both forms are there, today's counts, as with Classic.)
                    if ($null -eq $s -or @($found | Where-Object { $_.Name -ieq $s.Folder }).Count) { continue }
                    [void]$found.Add(@{ Name = $s.Folder; Jobs = @($s.Files.Keys | ForEach-Object { @{ Bytes = $s.Files[$_]; To = "v1\$_"; Size = $s.Files[$_].Length } }) })
                }
                foreach ($f in $found) {
                    $settings = $f.Name -like 'SettingsProfileSettings*'
                    if ($src.Only -and -not $settings) { continue }
                    $rel = "saves\$user\$scidName\$($f.Name)"
                    if ($slots.ContainsKey($rel)) { if ($src.Only) { continue }; Stop-Unsure $f.Name }
                    $slots[$rel] = $true
                    if (-not $settings) { if ($scidName -eq $ours) { $o.Saves++ } else { $elsewhere++ } }
                    foreach ($j in $f.Jobs) { $j.To = "$rel\$($j.To)"; [void]$jobs.Add($j) }
                }
            }
        }
        if (-not $o.Saves) {
            if ($o.Left) { throw (Get-NativeText 'saves_left' @($o.Left)) }
            if ($elsewhere) { Stop-Unsure "saves\$user" }
            # Nothing takes the place of what Native has, and what was copied before is not copied at each start.
            if ($has -or (Get-PathKind (Join-Path $Place.Title 'seeded-from.txt')) -ne 'none') { $o.State = 'none'; return $o }
        }
        $left = @{ N = 0 }
        foreach ($j in (Get-TreeJobs (Join-Path $from.Title 'storage') 'storage' $left $NativeStorageMaxBytes)) { [void]$jobs.Add($j) }
        $trophies = Join-Path $from.Title 'achievements.txt'
        if ((Get-PathKind $trophies) -eq 'file') { [void]$jobs.Add(@{ From = $trophies; To = 'achievements.txt'; Size = 0 }) }
        $o.StorageLeft = $left.N
        if (-not $jobs.Count) { $o.State = 'none'; return $o }
        # What else is Native's own there (settings, its other profiles) goes along; its old folder stays beside it, whole.
        if ((Get-PathKind $Place.Title) -eq 'dir') {
            $title = ConvertTo-LongPath $Place.Title 300
            foreach ($f in [IO.Directory]::GetFiles($title)) { $n = [IO.Path]::GetFileName($f); if ($n -notin 'achievements.txt', 'seeded-from.txt', 'playing') { [void]$jobs.Add(@{ From = $f; To = $n; Size = (New-Object IO.FileInfo($f)).Length }) } }
            foreach ($d in [IO.Directory]::GetDirectories($title)) { $n = [IO.Path]::GetFileName($d); if ($n -notin 'saves', 'storage', 'temp', 'save-backups') { foreach ($j in (Get-TreeJobs $d $n $left)) { [void]$jobs.Add($j) } } }
        }
        $needMB = [int64][Math]::Ceiling((@($jobs | ForEach-Object { $_.Size }) | Measure-Object -Sum).Sum / 1MB) + 512
        $drive = Get-DriveRootFromPath $Place.Data
        $free = if ($FreeMB -ge -1) { $FreeMB } else { Get-FreeDriveMB $drive }
        if ($free -ge 0 -and $free -lt $needMB) { throw (Get-NativeText 'no_room' @($drive.TrimEnd(':'), (Format-NativeGB $needMB), (Format-NativeGB $free))) }

        $new = Join-Path $stage $NativeTitle
        [void][IO.Directory]::CreateDirectory((ConvertTo-LongPath $new 300))
        $owner = New-Object IO.FileStream((ConvertTo-LongPath "$stage\.owner" 300), [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
        $sums = New-Object System.Collections.ArrayList
        foreach ($j in $jobs) { [void]$sums.Add("$(if ($j.ContainsKey('Bytes')) { Write-FileProved $j.Bytes "$new\$($j.To)" } else { Copy-FileProved $j.From "$new\$($j.To)" })  $($j.To)") }
        # Read once more as Native will read them.
        foreach ($rel in $slots.Keys) { if ($null -eq (Get-WholeSaveVersion "$new\$rel")) { throw "the copied save $([IO.Path]::GetFileName($rel)) was incomplete; close other programs that use that folder and try again" } }
        $note = @('# The saves here are a copy of those of Classic. Classic never reads this folder.',
            "copied=$((Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ', [Globalization.CultureInfo]::InvariantCulture))", "from=$($from.Of)", "saves=$($o.Saves)", "left_out=$($o.Left)", "stored_left_out=$($o.StorageLeft)") + @($sums)
        [void](Write-FileProved ([Text.Encoding]::UTF8.GetBytes(($note -join "`r`n") + "`r`n")) "$new\seeded-from.txt")

        # Into its place. A cut between the two steps leaves the old one as ".swap-", which the next start puts back.
        $title = ConvertTo-LongPath $Place.Title 300; $new = ConvertTo-LongPath $new 300
        if ((Get-PathKind $Place.Title) -ne 'none') {
            $swap = ConvertTo-LongPath "$($Place.Title).swap-$((Get-Date).ToString('yyyyMMdd-HHmmss-fff', [Globalization.CultureInfo]::InvariantCulture))" 300
            Move-NativeFolder $title $swap
            try { Move-NativeFolder $new $title } catch { Move-NativeFolder $swap $title; throw }
            # (The new ones are in their place: what goes wrong from here on is no failure. The next start gives the old folder its name.)
            $aside = Get-AsideName $Place.Title
            try { Move-NativeFolder $swap (ConvertTo-LongPath $aside 300); $o.Aside = $aside } catch { $o.Aside = $swap }
        } else { Move-NativeFolder $new $title }
        $o.State = 'copied'
    } catch { $o.State = 'failed'; $o.Why = $_.Exception.GetBaseException().Message }
    finally {
        if ($owner) { $owner.Dispose() }
        try { if ((Get-PathKind $stage) -ne 'none') { [IO.Directory]::Delete((ConvertTo-LongPath $stage 300), $true) } } catch { }
        if ($lock) { Unlock-ClassicSaves $lock }
    }
    return $o
}

# ---- The settings handed over -----------------------------------------------------------------------------------
# Native reads Classic's two files itself at every start (victory-settings.txt and settings.ini, only read) and is told here
# where they are. What becomes of each row stands in one table for the program and this window: classic-settings.txt, six
# fields between |: row, how, names, places, values, unset. Nothing is written into Native's own settings.ini: a line there is
# the player's choice in Native's menu, and goes before everything chosen here.

# The table: row -> How, Values. Empty where it is not in this folder: then nothing is said of any row.
function Read-NativeTable([string]$Repo) {
    $rows = @{}
    foreach ($rel in 'scripts\classic-settings.txt', 'native\shared\classic-settings.txt') {
        $file = Join-Path $Repo $rel
        if (-not [IO.File]::Exists($file)) { continue }
        try {
            foreach ($l in [IO.File]::ReadAllLines($file, [Text.Encoding]::UTF8)) {
                if ($l -match '^\s*(?:#|$)') { continue }
                $f = @($l -split '\|' | ForEach-Object { $_.Trim() })
                if ($f.Count -ge 5 -and $f[0]) { $rows[$f[0]] = @{ How = $f[1]; Values = $f[4] } }
            }
        } catch { $rows = @{} }
        break
    }
    return $rows
}

# Whether Native has a word for a choice of ours. $Values: that field of the table, "words=its word; ..." with - for none.
function Test-NativeWord([string]$Values, [string]$Choice) {
    $c = $Choice.Trim()
    if (-not $Values -or $c -in '', 'default') { return $true }
    $n = 0.0
    $number = [double]::TryParse($c, [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$n)
    # (With several places the words are the same for each: the first one's are looked at.)
    foreach ($group in (($Values -split ' \+ ')[0] -split ';')) {
        $words, $to = $group -split '=', 2
        foreach ($w in ($words -split ',' | ForEach-Object { $_.Trim() })) {
            $is = if ($w.StartsWith('@') -or $w -eq '*') { $true }
                elseif ($w -match '^(-?[\d.]+)\.\.(-?[\d.]+)$') { $number -and $n -ge [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture) -and $n -le [double]::Parse($Matches[2], [Globalization.CultureInfo]::InvariantCulture) }
                elseif ($w.EndsWith('*')) { $c.StartsWith($w.TrimEnd('*'), [StringComparison]::OrdinalIgnoreCase) }
                else { $c -ieq $w }
            if ($is) { return "$to".Trim() -ne '-' }
        }
    }
    return $false
}

# What to say under a row of the settings page while Native is chosen: Dim, and why. $Choice: what is chosen there now.
function Get-NativeRowNote([hashtable]$Table, [string]$Row, [string]$Choice = '', [string]$Label = '', [string]$Language = '') {
    $r = $Table[$Row]
    $none = @{ Dim = $false; Why = '' }
    if (-not $Table.Count -or ($r -and $r.How -eq 'launcher')) { return $none }
    if ($r -and $r.How -eq 'always') { return @{ Dim = $true; Why = (Get-NativeText 'row_always' @() $Language) } }
    if (-not $r -or $r.How -in 'classic', 'needless') { return @{ Dim = $true; Why = (Get-NativeText 'row_unknown' @() $Language) } }
    if (Test-NativeWord $r.Values $Choice) { return $none }
    return @{ Dim = $false; Why = (Get-NativeText 'row_value' @($(if ($Label) { $Label } else { $Choice })) $Language) }
}

# What only the Play page and this PC say, in Classic's names and words. It is the last thing that counts, after both of Classic's
# files and Native's own menu: what the player chose there stays. $CardMB, $RamMB: 0 where they are not known.
# $Card: the card to draw with where there are several. $Radeon: it is one, and no Radeon has been tried with rays or generated frames.
function Get-NativePlayLine([string]$Mode = '3', [string]$RenderScale = 'medium', [int64]$CardMB = 0, [int64]$RamMB = 0, [string]$Card = '', [string]$Model = '', [bool]$Radeon = $false) {
    $six = $CardMB -gt 0 -and $CardMB -lt 7000
    $small = $CardMB -gt 0 -and $CardMB -lt $NativeCardSmallMB
    $rows = [ordered]@{
        console          = $(if ($small -or $Mode -in '3', '5', '7', '16') { 'series-s' } else { 'series-x' })
        resolution       = $(if (-not $small -and $Mode -in '1', '2', '4', '6') { '2560x1440' } else { '1920x1080' })
        upscaler_mode    = $(if ($six) { 'performance' } elseif ($RenderScale -eq 'high') { 'ultra quality' } else { 'balanced' })
        frame_generation = $(if ($six -or $Mode -in '2', '16') { 'off' } else { '2x' })
    }
    if ($Mode -in '5', '6') { $rows['frame_rate'] = 'uncapped' }
    if ($Mode -eq '16' -or ($CardMB -gt 0 -and $CardMB -lt $NativeCardRaysMB)) { $rows['ray_tracing'] = 'off' }
    if ($Radeon) { $rows['upscaler'] = 'fsr'; $rows['frame_generation'] = 'off'; $rows['ray_tracing'] = 'off' }
    if ($six) { $rows['launcher_card6_profile'] = '1' }
    if ($Mode -eq '16' -or ($RamMB -gt 0 -and $RamMB -lt 20480)) { $rows['launcher_ram16_profile'] = '1' }
    if ($Model) { $rows['dlss_preset'] = $Model }
    if ($Card -and $Card -notmatch '[;=|]') { $rows['env_adapter'] = $Card }
    return (@($rows.Keys | ForEach-Object { "$_=$($rows[$_])" }) -join ';')
}
# DLSS's model where nobody has chosen one, as Classic has it (default_preset_for in crates\xiaohu-gpu\src\dlss.rs): model M is made
# for the RTX 40 and 50 and costs an RTX 20 or 30 much of its time. '' where the engine's own choice is right.
function Get-NativeDlssModel([string]$Name) {
    if ($Name -match '\bAda\b' -or -not (Test-NvidiaCard $Name)) { return '' }
    if ($Name -match 'RTX 20\d\d') { return 'e' }
    if ($Name -match 'RTX 30\d\d') { if ($Name -match 'Laptop|Mobile|Max-Q|RTX 30[56]0') { return 'e' }; return 'k' }
    return ''
}
# Whether a card this small gets less than the mode asks for.
function Test-NativeModeCut([string]$Mode, [int64]$CardMB) { return $CardMB -gt 0 -and $CardMB -lt $NativeCardSmallMB -and $Mode -in '1', '2', '4', '6', '9' }

# ---- Starting its program ---------------------------------------------------------------------------------------

# The folders with lists of the engine's pipelines, a ; between them, for XIAOHU_NATIVE_LISTS: what Classic wrote down on this PC, and
# the list of the package (native\lists), without which a new player has most pipelines compiled in the middle of play. A folder with
# a ; in its own name stands in quotes where there are two, as in Windows' PATH; alone it is taken as it is.
function Get-NativeLists($Place, [string]$Repo) {
    $ours = if ($Repo) { Join-Path $Repo 'native\lists' } else { '' }
    if ($ours -and -not [IO.File]::Exists((ConvertTo-LongPath (Join-Path $ours 'created-pipelines.bin')))) { $ours = '' }
    $classic = if ($Place.ClassicCache) { Join-Path $Place.ClassicCache 'pipelines' } else { '' }
    if ($classic -and $ours -and -not [IO.Directory]::Exists((ConvertTo-LongPath $classic))) { $classic = '' }
    $all = @($classic, $ours | Where-Object { $_ })
    if ($all.Count -lt 2) { return "$all" }
    return (@($all | ForEach-Object { if ($_.Contains(';')) { "`"$_`"" } else { $_ } }) -join ';')
}

# How to start $Exe with $Arguments (a command line), without a window, its words read by us. Of the switches of Classic,
# which this window and Windows may have set, it gets none; XIAOHU_NATIVE_* goes on, for tests.
function New-NativeStart([string]$Exe, [string]$Arguments, $Place, [string]$GameDir, [hashtable]$More = @{}, [string]$Repo = '', $Menu = $null) {
    $psi = New-Object Diagnostics.ProcessStartInfo($Exe, $Arguments)
    $psi.WorkingDirectory = Split-Path $Exe -Parent
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = New-Object Text.UTF8Encoding($false)
    $psi.StandardErrorEncoding = $psi.StandardOutputEncoding
    $of = $psi.EnvironmentVariables
    foreach ($k in @($of.Keys)) { if ($k -match '^(?:XIAOHU|VICTORY|GTA6)_' -and $k -notmatch '^XIAOHU_NATIVE_') { $of.Remove($k) } }
    if ($Menu) { foreach ($k in @($Menu.Keys)) { if ($k -match '^XIAOHU_NATIVE_' -and "$($Menu[$k])") { $of[$k] = "$($Menu[$k])" } } }
    foreach ($k in $More.Keys) { $of[$k] = "$($More[$k])" }
    $of['XIAOHU_NATIVE_DATA_DIR'] = $Place.Data
    $of['XIAOHU_NATIVE_CACHE_DIR'] = $Place.Cache
    $of['XIAOHU_NATIVE_HOME'] = $Place.Data
    $of['XIAOHU_HOME'] = $Place.Home
    $of['XIAOHU_DATA_DIR'] = $Place.ClassicData
    $of['XIAOHU_NATIVE_CLASSIC_INI'] = $Place.ClassicIni
    $of['XIAOHU_NATIVE_CLASSIC_LINES'] = $Place.ClassicLines
    if ($GameDir) { $of['XIAOHU_NATIVE_GAME_DIR'] = $GameDir }
    $lists = Get-NativeLists $Place $Repo; if ($lists) { $of['XIAOHU_NATIVE_LISTS'] = $lists }
    if ($Repo) {
        $dlss = Get-DlssDir $Repo; if (Test-DlssFiles $dlss) { $of['XIAOHU_NATIVE_DLSS_PATH'] = $dlss; $of['XIAOHU_NATIVE_STREAMLINE_DIR'] = $dlss }
        # (Native needs the upscaler's file too: a folder with all three goes before one without it.)
        $fsr = Get-NativeFsrDir $Repo; if (-not $fsr) { $fsr = Get-FsrDir $Repo; if (-not (Test-FsrFiles $fsr)) { $fsr = '' } }
        if ($fsr) { $of['XIAOHU_NATIVE_FSR_PATH'] = $fsr }
        $xess = if ($env:XIAOHU_XESS_PATH) { $env:XIAOHU_XESS_PATH } elseif ($env:VICTORY_XESS_PATH) { $env:VICTORY_XESS_PATH } else { Join-Path $Repo 'xess' }
        if ([IO.File]::Exists("$xess\libxess.dll")) { $of['XIAOHU_NATIVE_XESS_PATH'] = $xess }
    }
    $try = Get-NativeTry
    $of.Remove('XIAOHU_NATIVE_TRY')
    if ($try) { foreach ($k in $try.Keys) { $of[$k] = $try[$k] } }
    return $psi
}

function Get-NativeArguments([string]$What, [string]$GameExe = '') {
    switch ($What) {
        'config' { return 'config' }
        'setup' { return "setup `"$GameExe`"" }
        'run' { return "run `"$GameExe`" --execute" }
    }
}

# Whether what `config` printed names exactly our folders.
function Test-NativeAnswer([string]$Text, $Place) {
    foreach ($of in @('data_dir', $Place.Data), @('cache_dir', $Place.Cache)) {
        $m = [regex]::Match("$Text", "(?m)^\s*$($of[0])\s*:\s*(\S.*?)\s*$")
        if (-not $m.Success -or (ConvertTo-PlainPath $m.Groups[1].Value) -ine (ConvertTo-PlainPath $of[1])) { return $false }
    }
    return $true
}

# Why its program could not even be started. What Windows' Smart App Control stops (4551) has nothing to do with the folders.
function Get-NativeBlockedText($Exception) {
    $e = $Exception.GetBaseException()
    if ($e -is [ComponentModel.Win32Exception] -and $e.NativeErrorCode -eq 4551) { return (Get-NativeText 'ask_smartapp') }
    return "$(Get-NativeText 'folder_unsure') $($e.Message)"
}

# Runs `config` and looks at the answer. '' where the folders are ours, else why Native must not start.
function Get-NativeAnswerTrouble($Psi, $Place, [int]$Seconds = 20) {
    $p = $null
    try {
        $p = [Diagnostics.Process]::Start($Psi)
        $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync()
        if (-not $p.WaitForExit(1000 * $Seconds)) { Stop-NativeTree $p; return (Get-NativeText 'folder_unsure') }
        [void]$err.Wait(2000)
        if (-not $out.Wait(2000) -or -not (Test-NativeAnswer $out.Result $Place)) { return (Get-NativeText 'folder_unsure') }
        return ''
    } catch { return (Get-NativeBlockedText $_.Exception) }
    finally { if ($p) { $p.Dispose() } }
}

# Ends a program we started ourselves, with what it started: by its number, and only while it is still running.
function Stop-NativeTree($Process) {
    try {
        if (-not $Process -or $Process.HasExited) { return }
        $kill = New-Object Diagnostics.ProcessStartInfo((Join-Path $env:SystemRoot 'System32\taskkill.exe'), "/PID $($Process.Id) /T /F")
        $kill.UseShellExecute = $false; $kill.CreateNoWindow = $true; $kill.RedirectStandardOutput = $true; $kill.RedirectStandardError = $true
        $k = [Diagnostics.Process]::Start($kill)
        [void]$k.StandardOutput.ReadToEndAsync(); [void]$k.StandardError.ReadToEndAsync()
        [void]$k.WaitForExit(5000); $k.Dispose()
        if (-not $Process.HasExited) { $Process.Kill() }
    } catch { }
}

# ---- The first setup --------------------------------------------------------------------------------------------

function Format-NativeGB([int64]$MB) { return ([Math]::Max(0, $MB) / 1024).ToString('0.#', [Globalization.CultureInfo]::InvariantCulture) }

# The bytes in a folder, in MB.
function Get-FolderMB([string]$Dir) {
    $sum = [int64]0
    try { foreach ($f in [IO.Directory]::EnumerateFiles((ConvertTo-LongPath $Dir), '*', [IO.SearchOption]::AllDirectories)) { $sum += (New-Object IO.FileInfo($f)).Length } } catch { }
    return [int64][Math]::Floor($sum / 1MB)
}

# Whether the note that all pipelines were made is of another graphics driver or another build: its own program makes them again
# then. The note itself says it only as a hash, so what the PC was like at each look is kept beside it (prepared.seen: the note
# it knows, what that was made with, the last look). A new note was made with what the last look saw: the setup comes right
# behind it. $Card: the card with its driver; '' (nobody asked): only the build is compared, and nothing is written.
function Test-NativePreparedOld([string]$Made, [string]$Card = '') {
    try {
        $file = ConvertTo-LongPath (Join-Path $Made 'prepared.seen')
        $note = ConvertTo-LongPath (Join-Path $Made 'prepared.txt')
        $dll = New-Object IO.FileInfo((ConvertTo-LongPath (Join-Path $Made 'xiaohu_native.dll')))
        $now = @($(if ($dll.Exists) { "$($dll.Length) $($dll.LastWriteTimeUtc.Ticks)" } else { '' }), ($Card -replace '[\r\n|]', ' ').Trim())
        $text = if ([IO.File]::Exists($note)) { ([IO.File]::ReadAllText($note) -replace '\s+', ' ').Trim() } else { '' }
        $was = if ([IO.File]::Exists($file)) { [IO.File]::ReadAllText($file) } else { '' }
        $seen = @($was -split "`n" | ForEach-Object { $_.Trim() }) + '', '', ''
        $of = $seen[1]; $last = $seen[2]
        if ($text -and $text -cne $seen[0]) { $of = $last }
        $old = $false
        if ($text -and $of) {
            $with = @($of -split '\|', 2) + ''
            $old = ($now[0] -and $with[0] -and $with[0] -cne $now[0]) -or ($now[1] -and $with[1] -and $with[1] -cne $now[1])
        }
        if ($now[1]) {
            $is = $now -join '|'
            $say = @($text, $(if (-not $text) { '' } elseif ($of) { $of } else { $is }), $is) -join "`n"
            if ($say -cne $was) { try { [IO.File]::WriteAllText($file, $say) } catch { } }
        }
        return [bool]$old
    } catch { return $false }
}

# What is still to be made, and the room it takes. $FreeMB: drive -> free MB, in place of asking Windows (tests).
# Pack, Pipelines: whether they are there; NeedMB: all of it; Short: the first drive with too little ($null: none).
# $Card: the card with its driver, where it is known (Test-NativePreparedOld).
function Get-NativeSetup([string]$Exe, $Place, [hashtable]$FreeMB = $null, [string]$Card = '') {
    $made = Join-Path (Split-Path $Exe -Parent) 'native'
    # (Without the note of what it was made from its program makes it again, unless somebody put it there by hand.)
    $pack = Join-Path $made 'render.pack'
    $o = @{ Pack = (Test-Path -LiteralPath $pack -PathType Leaf) -and -not (Test-Path -LiteralPath "$pack.damaged") -and ((Test-Path -LiteralPath "$pack.from") -or (Test-Path -LiteralPath "$pack.by-hand")); NeedMB = [int64]0; Short = $null }
    # (As its own program asks: the note that all were made, and both files with more in them than the 64 bytes they begin with.)
    $has = Get-FolderMB (Join-Path $Place.Cache 'pipelines\pc')
    $o.Pipelines = [IO.File]::Exists((ConvertTo-LongPath (Join-Path $made 'prepared.txt')))
    foreach ($f in 'pipelines.bin', 'pipelines.list') { $f = New-Object IO.FileInfo((ConvertTo-LongPath (Join-Path $Place.Cache "pipelines\pc\$f"))); if (-not $f.Exists -or $f.Length -le 64) { $o.Pipelines = $false } }
    $old = Test-NativePreparedOld $made $Card
    if ($old) { $o.Pipelines = $false }
    # What NVIDIA's driver and Windows put on their own drive meanwhile. (All of it once more where everything is made again.)
    $o.DriverMB = if ($o.Pipelines) { [int64]1024 } elseif ($old) { [int64]$NativeDriverStoreMB } else { [Math]::Max([int64]1024, $NativeDriverStoreMB - $has) }
    $needs = [ordered]@{}
    $add = { param($path, $mb) $d = Get-DriveRootFromPath $path; if (-not $d) { $d = ConvertTo-PlainPath $path }; $needs[$d] = [int64]$needs[$d] + [int64]$mb }
    # (What an earlier try has made already takes its place already.)
    if (-not $o.Pack) { & $add $Exe ([Math]::Max(1024, $NativePackMB - (Get-FolderMB (Join-Path $made 'making')))) }
    if (-not $o.Pipelines) { & $add $Place.Cache ([Math]::Max($NativeLeaveMB, $NativePipelinesMB - $has)) }
    $o.Needs = $needs
    foreach ($d in $needs.Keys) {
        $o.NeedMB += $needs[$d]
        $free = if ($FreeMB) { if ($FreeMB.ContainsKey($d)) { [int64]$FreeMB[$d] } else { [int64]-1 } } else { Get-FreeDriveMB (Get-DriveRootFromPath $d) }
        if ($free -ge 0 -and $free -lt $needs[$d] -and -not $o.Short) { $o.Short = @{ Drive = $d; NeedMB = $needs[$d]; FreeMB = $free } }
    }
    return $o
}

# Whether the game program and shader pack are ready and only compiled pipelines are missing (so the player may choose to start all the same).
function Test-NativeCanSkipPrepare([string]$Exe, $Place) {
    if (-not $Exe -or -not $Place -or $Place.Trouble) { return $false }
    $made = Join-Path (Split-Path $Exe -Parent) 'native'
    if (-not [IO.File]::Exists((ConvertTo-LongPath (Join-Path $made $NativeGameProgram)))) { return $false }
    $s = Get-NativeSetup $Exe $Place
    return [bool]($s.Pack -and -not $s.Pipelines)
}

# A line of `setup`: Kind step (Step, Of, Label, Done, Total), done, failed (Why), note (Key: what to say), or $null for any other.
function ConvertFrom-NativeLine([string]$Line) {
    $t = "$Line".Trim()
    if ($t -match '^step (\d{1,4}) (\d{1,4}) (\S+) (\d{1,18}) (\d{1,18})(?: \d+ \d+)?$') {
        return @{ Kind = 'step'; Step = [int]$Matches[1]; Of = [int]$Matches[2]; Label = $Matches[3]; Done = [int64]$Matches[4]; Total = [int64]$Matches[5] }
    }
    if ($t -eq 'steps done') { return @{ Kind = 'done' } }
    if ($t -match '^failed: (.*)$') { return @{ Kind = 'failed'; Why = $Matches[1].Trim() } }
    if ($t -match '^native\s+a pipeline takes this driver too long') { return @{ Kind = 'note'; Key = 'step_waiting' } }
    if ($t -match '^native\s+the program that makes the pipelines crashed.+; it goes on$') { return @{ Kind = 'note'; Key = 'step_restarted' } }
    return $null
}

# How far the setup is, for the window. $State is kept by the caller between the lines; $Now: tests.
function New-NativeProgress { return @{ Step = 0; Of = 0; Label = ''; Percent = 0.0; Since = $null; From = [int64]0; LastDone = [int64]-1; LastMoved = $null; Note = ''; Stalled = $false; Why = ''; Done = $false; Minutes = -1; Tail = (New-Object System.Collections.Queue) } }
function Add-NativeLine([hashtable]$State, [string]$Line, [datetime]$Now = (Get-Date)) {
    $l = ConvertFrom-NativeLine $Line
    if ($null -eq $l) {
        if ("$Line".Trim()) { $State.Tail.Enqueue("$Line".Trim()); while ($State.Tail.Count -gt 40) { [void]$State.Tail.Dequeue() } }
        return
    }
    if ($l.Kind -eq 'done') { $State.Done = $true; $State.Percent = 100.0; $State.Note = ''; $State.Stalled = $false; return }
    if ($l.Kind -eq 'failed') { $State.Why = $l.Why; return }
    if ($l.Kind -eq 'note') {
        $State.Note = $l.Key; $State.Minutes = -1
        $State.Tail.Enqueue("$Line".Trim()); while ($State.Tail.Count -gt 40) { [void]$State.Tail.Dequeue() }
        return
    }
    if ($l.Step -ne $State.Step -or $l.Label -cne $State.Label) {
        $State.Step = $l.Step; $State.Label = $l.Label; $State.Percent = 0.0; $State.Since = $Now; $State.From = $l.Done; $State.LastDone = $l.Done; $State.LastMoved = $Now; $State.Note = ''; $State.Stalled = $false; $State.Minutes = -1
    }
    $State.Of = [Math]::Max($l.Of, $l.Step)
    if ($l.Total -le 0) { return }
    $State.Percent = [Math]::Max([double]$State.Percent, [Math]::Min(100.0, 100.0 * $l.Done / $l.Total))
    if ($l.Done -gt $State.LastDone) {
        $State.LastDone = $l.Done; $State.LastMoved = $Now; $State.Stalled = $false; $State.Note = ''
        $gone = ($Now - $State.Since).TotalSeconds; $did = $l.Done - $State.From
        # (The first seconds say nothing of the rest.)
        if ($gone -ge 20 -and $did -gt 0) { $State.Minutes = [int][Math]::Ceiling($gone * ($l.Total - $l.Done) / $did / 60) }
    } else {
        Update-NativeProgressClock $State $Now
    }
}
function Update-NativeProgressClock([hashtable]$State, [datetime]$Now = (Get-Date)) {
    if ($State.Done -or $State.Label -notmatch 'build|pipeline' -or -not $State.LastMoved -or $State.Percent -ge 100.0) { return }
    if (($Now - $State.LastMoved).TotalSeconds -ge 60) { $State.Stalled = $true }
}
function Get-NativeProgressText([hashtable]$State, [string]$Language = '') {
    $about = if ($State.Note) { Get-NativeText $State.Note @() $Language } elseif ($State.Stalled) { Get-NativeText 'step_waiting' @() $Language } else { Get-NativeText 'prepare_about' @() $Language }
    if (-not $State.Step) { return @{ What = (Get-NativeText 'step_check' @() $Language); How = ''; About = $about } }
    $what = Get-NativeText $(if ($State.Label -match 'build|pipeline') { 'step_pipelines' } else { 'step_programs' }) @() $Language
    $how = Get-NativeText 'progress' @([int][Math]::Floor($State.Percent), $State.Step, $State.Of) $Language
    if ($State.Minutes -gt 0 -and -not $State.Stalled -and -not $State.Note) { $how = "$how, $(Get-NativeText 'left' @($State.Minutes) $Language)" }
    return @{ What = $what; How = $how; About = $about }
}

# What the end of `setup` means: go (start the game), stopped, or failed with Why.
function Resolve-NativeSetupEnd([int]$Code, [hashtable]$State, [bool]$Stopped) {
    if ($Stopped) { return @{ Action = 'stopped'; Why = '' } }
    if ($Code -eq 0) { return @{ Action = 'go'; Why = '' } }
    $said = @($State.Tail) -join "`n"
    # A program that has no such command prepares by itself when it is started.
    if (-not $State.Step -and -not $State.Why -and $said -match "unrecognized subcommand|unknown command|invalid subcommand") { return @{ Action = 'go'; Why = '' } }
    return @{ Action = 'failed'; Why = $(if ($State.Why) { $State.Why } else { Get-LastNativeWords $State.Tail }) }
}
# The last words of a program, without colours and what its own command line says of its usage.
function Get-LastNativeWords($Lines) {
    $l = @($Lines | ForEach-Object { ("$_" -replace '\x1b\[[0-9;]*[A-Za-z]', '').Trim() } | Where-Object { $_ -and $_ -notmatch '^(?:For more information|Usage:|\[|log\s{2,}|folders\s{2,})' })
    if (-not $l.Count) { return '' }
    $t = $l[$l.Count - 1] -replace '^(?:Error|error):\s*', ''
    if ($t.Length -gt 400) { $t = "$($t.Substring(0, 397))..." }
    return $t
}

# ---- Whether this PC can run it ---------------------------------------------------------------------------------
# Read-NativePc looks (beside the window: it takes a second or two), Test-NativePc decides from what was read alone. What stops
# a start is found before a save is copied or a shader made; what only may go wrong is asked in one question.

$NativeCardMinMB = 5500          # the smallest cards it is for have 6 GB, of which Windows shows a little less
$NativeCardSmallMB = 9700        # below this: Series S at 1080p, whatever the mode asks for
$NativeCardRaysMB = 11200        # below this: no ray tracing that nobody chose (an RTX 50 has it on by itself)
$NativeDriverMin = '535.00'      # the first with what the program asks of Direct3D 12 on every card it is for
$NativeWindowsMin = 19041        # Windows 10, version 2004
$NativeCommitMinMB = 28672       # memory and page file together; the game alone takes some 27 GB at a load
$NativeCommitWantMB = 32768
$NativeDriverStoreMB = 5120      # NVIDIA's and Windows' own files while the pipelines are made, on the drive of LOCALAPPDATA
$NativeLeaveMB = 4608            # what its own program wants free there at the least while pipelines are missing
$NativeGameBytes = 120181760     # the build of the game it is made for (title::BUILD): its size, and its SHA-256
$NativeGameSha256 = 'E95020B2FA4A721DB3DF59FDECF75621730AC559D8835252F6C3B658D5A08993'

# What of the package is not there (a virus scanner puts programs away without asking).
function Get-NativeMissingFiles([string]$Repo) {
    $at = Join-Path $Repo 'target\native'
    $miss = @(foreach ($f in 'xiaohu-native.exe', 'native\xiaohu_native.dll', 'native\xiaohu-native-maker.exe') { if (-not [IO.File]::Exists("$at\$f")) { [IO.Path]::GetFileName($f) } })
    if (-not @("$at\native\D3D12", "$at\D3D12", (Join-Path $Repo 'target\release\D3D12') | Where-Object { [IO.File]::Exists("$_\D3D12Core.dll") }).Count) { $miss += 'D3D12Core.dll' }
    return $miss
}

# A GeForce, Quadro or TITAN from before the GTX 16 and RTX, which have no mesh shaders.
function Test-NativeOldCard([string]$Name) {
    return [bool]($Name -match '\bGTX\s*(?:10\d{2}|[4-9]\d{2})|\bGT\s*\d|\bMX\s*[1-4]\d{2}\b|\bQuadro\s+(?:[PMK]\d|GP|GV)|\bTITAN\s+(?:X|V|Z)|\bTesla\s+[PMK]')
}

# A Radeon from before the RX 6000, which has none either: RX 400, 500, Vega and 5000, Radeon VII, R5 to R9, HD, and the Pro cards of
# their time. The number has to stand alone: an RX 6500 is none of them.
function Test-NativeOldRadeon([string]$Name) {
    return [bool]($Name -match '\bRadeon\b(?:\s*\(TM\))?\s+(?:RX\s+Vega\b|Vega\b|VII\b|RX\s*(?:[45]\d{2}X?|5[3-7]\d{2}(?:M|S|XT)?)\b|R[579]\b|HD\s*\d|Pro\s+(?:VII\b|Vega\b|WX\b|W5\d{3}|5\d{3}|4\d{2}\b|5\d{2}X?\b|Duo\b))')
}
# The folder with AMD's files for FSR that Native is handed: Classic's places for them, but only one with what Native needs (the loader
# and the upscaler; all three go first). '' for none.
function Test-NativeFsrDir([string]$Dir) {
    foreach ($f in 'loader', 'upscaler') { if (-not $Dir -or -not [IO.File]::Exists((ConvertTo-LongPath (Join-Path $Dir "amd_fidelityfx_$($f)_dx12.dll")))) { return $false } }
    return $true
}
function Get-NativeFsrDir([string]$Repo) {
    $all = @((Get-FsrDir $Repo -IncludeUpscaler), (Join-Path $Repo 'amd-sdk\FidelityFX\bin'), (Join-Path $Repo 'bin\fsr')) + @(Get-SdkHomes | ForEach-Object { Join-Path $_ 'amd-fidelityfx' })
    foreach ($d in $all) { if (Test-NativeFsrDir $d) { return $d } }
    return ''
}
# Whether they are anywhere Native looks: there, and in fsr beside it.
function Test-NativeFsr([string]$Repo, $Menu) {
    if (Get-NativeFsrDir $Repo) { return $true }
    $native = Join-Path $Repo 'target\native'
    foreach ($d in $(if ($Menu) { $Menu['XIAOHU_NATIVE_FSR_PATH'] }), $env:XIAOHU_NATIVE_FSR_PATH, "$native\native\fsr", "$native\fsr") { if (Test-NativeFsrDir $d) { return $true } }
    return $false
}

# Every card of this PC: Name, MB, Driver.
function Get-NativeCards {
    $names = @(Get-CimInstance Win32_VideoController -OperationTimeoutSec 5 -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name)".Trim() } | Where-Object { $_ -and -not (Test-VirtualCard $_) } | Select-Object -Unique)
    return @(foreach ($n in $names) { $c = Get-SelectedCard $n; if ($c -and $c.Name) { @{ Name = $c.Name; MB = [int64]$c.DedicatedMB; Driver = $c.DriverVersion } } })
}

# Whether the game's files are really on this PC: ok, missing, incomplete, cloud (a cloud folder shows them and has not fetched
# them; reading one would download it in the middle of the setup). Name: the file. Only names and sizes are looked at.
function Get-NativeGameFiles([string]$GameDir) {
    $ge = Get-GameExeHealth $GameDir
    if ($ge.State -ne 'ok') { return @{ State = $ge.State; Name = 'game_scarlett_master.exe' } }
    try {
        $dir = New-Object IO.DirectoryInfo((ConvertTo-LongPath $GameDir 240))
        $all = @($dir.GetFiles('*.rpf')) + @($dir.GetDirectories() | Where-Object { $_.Name -in 'data', 'pack' } | ForEach-Object { $_.GetFiles('*.rpf', [IO.SearchOption]::AllDirectories) })
        foreach ($f in $all) { if (([int64]$f.Attributes -band 0x441000) -ne 0) { return @{ State = 'cloud'; Name = $f.Name } } }
        $sh = @($all | Where-Object { $_.Name -eq 'shaders.rpf' })[0]
        # (A symbolic link has no length of its own.)
        if (-not $sh -or ($sh.Length -eq 0 -and -not ($sh.Attributes -band [IO.FileAttributes]::ReparsePoint))) { return @{ State = 'incomplete'; Name = 'shaders.rpf' } }
    } catch { }
    return @{ State = 'ok'; Name = '' }
}

function Read-NativePc([string]$Repo, $Place, [string]$GameDir, $Menu) {
    $r = @{ Missing = @(Get-NativeMissingFiles $Repo); Build = (Get-WindowsBuildNumber); Avx2 = ''; Cards = @(); Named = (Get-NamedLine 'ADAPTER' $Menu); AnyCard = (Test-NativeAnyCard $Menu)
        VcMissing = @(); Game = 'ok'; Files = @{ State = 'ok'; Name = '' }; Slow = @(); Refused = ''; SmartApp = $false; RamMB = [int64]0; CommitMB = [int64]0; CommitNowMB = [int64]0; PageDrives = @(); Hags = ''; OnBattery = $false; Dlss = $true; Fsr = $true; Microcode = '' }
    $native = Join-Path $Repo 'target\native'
    try {
        & (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'cpu-check.ps1') *> $null
        $r.Avx2 = if ($LASTEXITCODE -eq 3) { 'no' } else { 'ok' }
    } catch { }
    try { $r.Cards = @(Get-NativeCards) } catch { }
    try {
        $r.VcMissing = @(Get-NativeMissingRuntime)
        foreach ($d in $native, $Place.Data, $Place.Cache) { if (-not $r.Refused -and (Test-FolderRefused $d)) { $r.Refused = $d } }
    } catch { }
    try { $r.Files = Get-NativeGameFiles $GameDir } catch { }
    if ($r.Files.State -eq 'ok') { try {
        $file = New-Object IO.FileInfo((Join-Path $GameDir 'game_scarlett_master.exe'))
        if ($file.Length -ne $NativeGameBytes) { $r.Game = 'other' }
        else {
            $sha = [Security.Cryptography.SHA256]::Create()
            $f = New-Object IO.FileStream($file.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete', 1048576)
            try { if (([BitConverter]::ToString($sha.ComputeHash($f)) -replace '-', '') -ne $NativeGameSha256) { $r.Game = 'other' } } finally { $f.Dispose(); $sha.Dispose() }
        }
    } catch { $r.Game = '' } }   # (Held just now: its own program looks once more.)
    try {
        $l = Get-LaunchReadings $GameDir ''
        $r.RamMB = $l.RamMB; $r.CommitMB = $l.CommitMB; $r.CommitNowMB = $l.TotalCommitMB; $r.PageDrives = @($l.PageDrives | ForEach-Object { "$_".TrimEnd('\') })
        $r.Hags = $l.Hags; $r.OnBattery = $l.OnBattery; $r.Microcode = "$($l.Microcode)"; $r.SmartApp = $l.SmartAppControl -eq $true
    } catch { }
    foreach ($d in $GameDir, $Place.Cache) { try { if ((Get-CacheDriveSsdStatus $d).Reason -match '^(?:USB drive|hard disk|removable)') { $r.Slow += Get-DriveRootFromPath $d } } catch { } }
    # (Where its own program looks: the folder it is handed, and dlss beside it.)
    $dirs = @($Menu['XIAOHU_NATIVE_DLSS_PATH'], (Get-DlssDir $Repo), "$native\dlss", "$native\native\dlss", $native, "$native\native")
    $r.Dlss = @($dirs | Where-Object { $_ -and [IO.File]::Exists("$_\nvngx_dlss.dll") }).Count -gt 0
    $r.Fsr = Test-NativeFsr $Repo $Menu
    return $r
}

# Microsoft's Visual C++ files Windows itself does not have. A copy beside our programs is no help: what makes the game's program asks
# Windows' own folder alone, and that program then ends at the start of play, a quarter of an hour of setup later. $System32: tests.
function Get-NativeMissingRuntime([string]$System32 = '') {
    if (-not $System32) { if (-not [Environment]::Is64BitProcess) { return @() }; $System32 = [Environment]::SystemDirectory }
    return @(foreach ($f in 'VCRUNTIME140.dll', 'VCRUNTIME140_1.dll', 'MSVCP140.dll') { if (-not [IO.File]::Exists((Join-Path $System32 $f))) { $f } })
}

# A card's memory in MB. (0 or less: Windows does not say. A card of its own has 4 GB or more then.)
function Get-NativeCardSize($Card) { if ($Card.MB -gt 0) { return [int64]$Card.MB }; if (Test-IntegratedCard $Card.Name) { return [int64]0 }; return [int64]4096 }
# Whether what the player named is a card's number and not a part of its name.
function Test-NativeCardNumber($Pc) { return "$($Pc.Named)".Trim() -match $(if ($Pc.AnyCard) { '^#?\d{1,2}$' } else { '^#?\d+$' }) }

# The card Native will draw with: the one the player named, else the NVIDIA one with the most memory. $null: none is known.
# With the switch for any card a number of three digits or more is a part of a name, as Native reads it, and no maker comes first: a card of its own goes before one in the processor (which may call much of the
# PC's memory its own), then the one with the most memory. Native is told its name (Get-NativeCardToName), so both take the same.
# A starter file of the Radeon test takes a Radeon, whatever else is in the PC and is named for Classic. Not one with less than 2 GB
# beside a larger card: Native does not see those then.
function Select-NativeCard($Pc) {
    $all = @($Pc.Cards)
    if (Get-NativeTry) {
        $large = @($all | Where-Object { (Get-NativeCardSize $_) -ge 2048 })
        $all = @($(if ($large.Count) { $large } else { $all }) | Where-Object { Test-AmdCard $_.Name })
        if (-not $all.Count) { $all = @($Pc.Cards) }
    }
    if ("$($Pc.Named)".Trim() -and -not (Test-NativeCardNumber $Pc)) { $n = @($all | Where-Object { $_.Name.IndexOf("$($Pc.Named)".Trim(), [StringComparison]::OrdinalIgnoreCase) -ge 0 })[0]; if ($n) { return $n } }
    if ($Pc.AnyCard -and $all.Count) {
        $own = @($all | Where-Object { -not (Test-IntegratedCard $_.Name) }); if (-not $own.Count) { $own = $all }
        # (Of two alike the first one.)
        $best = $own[0]
        foreach ($c in $own) { if ((Get-NativeCardSize $c) -gt (Get-NativeCardSize $best)) { $best = $c } }
        return $best
    }
    $nv = @($all | Where-Object { Test-NvidiaCard $_.Name } | Sort-Object { $_.MB } -Descending)
    if ($nv.Count) { return $nv[0] }
    if ($all.Count) { return @($all | Sort-Object { $_.MB } -Descending)[0] }
    return $null
}

# The name Native is told of the card it is to draw with: only where there are several and the player has named none. (A number is no
# name: each engine counts its own way.) '' where Native finds it by itself.
function Get-NativeCardToName($Pc, $Card) {
    if ($Card -and @($Pc.Cards).Count -gt 1 -and (Get-NativeTry)) { return $Card.Name }
    if (-not $Card -or @($Pc.Cards).Count -lt 2 -or ("$($Pc.Named)".Trim() -and -not (Test-NativeCardNumber $Pc))) { return '' }
    if (-not $Pc.AnyCard -and -not (Test-NvidiaCard $Card.Name)) { return '' }
    return $Card.Name
}

# The room each drive has to have, in MB, while the first setup runs and after. Page: how much Windows' page file may still grow.
# $FreeMB: drive -> free MB, in place of asking Windows (tests). Short: the first drive with too little; Tight: too little only
# if the page file grows as well.
function Get-NativeRoom([string]$Exe, $Place, $Pc, [hashtable]$FreeMB = $null, [string]$Local = $env:LOCALAPPDATA) {
    $card = Select-NativeCard $Pc
    $setup = Get-NativeSetup $Exe $Place $FreeMB $(if ($card -and $card.Driver) { "$($card.Name) $($card.Driver)" } else { '' })
    $needs = @{}; foreach ($d in $setup.Needs.Keys) { $needs[$d] = [int64]$setup.Needs[$d] }
    $of = Get-DriveRootFromPath $Local
    if ($of) { $needs[$of] = [int64]$needs[$of] + $setup.DriverMB }
    $o = @{ Short = $null; Tight = $null; Needs = $needs; Setup = $setup; Free = @{} }
    $grow = if ($Pc.CommitNowMB -gt 0) { [Math]::Max([int64]0, $NativeCommitWantMB - $Pc.CommitNowMB) } else { [int64]0 }
    $page = if ($grow -and $Pc.PageDrives.Count) { "$($Pc.PageDrives[0])".TrimEnd('\') } else { '' }
    foreach ($d in @(@($needs.Keys) + $page | Where-Object { $_ } | Select-Object -Unique)) {
        $free = if ($FreeMB) { if ($FreeMB.ContainsKey($d)) { [int64]$FreeMB[$d] } else { [int64]-1 } } else { Get-FreeDriveMB (Get-DriveRootFromPath $d) }
        $o.Free[$d] = $free
        if ($free -lt 0) { continue }
        $need = [int64]$needs[$d]
        if ($free -lt $need) { if (-not $o.Short) { $o.Short = @{ Drive = $d; NeedMB = $need; FreeMB = $free } } }
        elseif ($d -eq $page -and $free -lt $need + $grow -and -not $o.Tight) { $o.Tight = @{ Drive = $d; NeedMB = $need + $grow; FreeMB = $free } }
    }
    return $o
}

# What of this PC no setting and no update of a driver cures: the choice is closed then, from the start on. $null: nothing is.
# $Pc: Avx2, Build, Cards, Named, AnyCard. Key and With: the words, so that the window can say them in its language.
function Get-NativeClosed($Pc) {
    $c = Select-NativeCard $Pc
    if ($Pc.Avx2 -eq 'no') { return @{ Key = 'no_avx2'; With = @() } }
    if ($Pc.Build -gt 0 -and $Pc.Build -lt $NativeWindowsMin) { return @{ Key = 'pc_windows'; With = @($Pc.Build) } }
    if (-not $c) { return $null }
    if ((Get-NativeTry) -and -not (Test-AmdCard $c.Name)) { return @{ Key = 'try_no_radeon'; With = @($c.Name) } }
    if (-not (Test-NvidiaCard $c.Name) -and -not $Pc.AnyCard) { return @{ Key = $(if (@($Pc.Cards | Where-Object { Test-NvidiaCard $_.Name }).Count) { 'pc_other_card' } else { 'pc_no_nvidia' }); With = @($c.Name) } }
    if (Test-NativeOldCard $c.Name) { return @{ Key = 'pc_old_card'; With = @($c.Name) } }
    if (Test-NativeOldRadeon $c.Name) { return @{ Key = 'pc_old_radeon'; With = @($c.Name) } }
    if ($c.MB -gt 0 -and $c.MB -lt $NativeCardMinMB -and -not $Pc.AnyCard) { return @{ Key = 'pc_small_card'; With = @($c.Name, (Format-NativeGB $c.MB)) } }
    # (Rays were too much for a card of 8 GB; and a run without them would pass for one with.)
    $try = Get-NativeTry
    if ($try -and $try.XIAOHU_NATIVE_RAY_TRACING -ne 'off' -and $c.MB -gt 0 -and $c.MB -lt $NativeCardRaysMB) { return @{ Key = 'try_rays_small'; With = @($c.Name, (Format-NativeGB $c.MB)) } }
    return $null
}
function Get-NativeClosedText($Closed, [string]$Language = '') {
    if (-not $Closed) { return '' }
    if ($Closed.Key -eq 'no_avx2') { return (Get-StartText 'no_avx2' @() $Language) }
    return (Get-NativeText $Closed.Key $Closed.With $Language)
}
# (As New-NativeStart hands it on: a starter file's own, then the line of victory-settings.txt, then this window's.)
function Test-NativeAnyCard($Menu) {
    if (Get-NativeTry) { return $true }
    $said = if ($Menu) { "$($Menu['XIAOHU_NATIVE_ANY_CARD'])".Trim() } else { '' }
    if (-not $said) { $said = "$env:XIAOHU_NATIVE_ANY_CARD".Trim() }
    return $said -match '^(?:1|on|true|yes)'
}

# What was read, judged. Stop: why it must not start, '' for none. Ask: @{ Id; Text } of what may go wrong. Card: what it draws with.
function Test-NativePc($Pc, $Room, [string]$Language = '') {
    $o = @{ Stop = ''; Ask = (New-Object System.Collections.ArrayList); Card = (Select-NativeCard $Pc) }
    $t = { param($k, $w = @()) Get-NativeText $k $w $Language }
    $ask = { param($id, $text) if ($text) { [void]$o.Ask.Add(@{ Id = $id; Text = $text }) } }
    $c = $o.Card
    $driver = if ($c -and (Test-NvidiaCard $c.Name)) { ConvertTo-NvidiaDriverVersion $c.Driver } else { $null }
    $shut = Get-NativeClosed $Pc
    $o.Stop = if ($Pc.Missing.Count) { & $t 'pc_files' @($Pc.Missing -join ', ') }
        elseif ($shut) { Get-NativeClosedText $shut $Language }
        elseif ($driver -and $driver.Value -lt (ConvertTo-NvidiaDriverVersion $NativeDriverMin).Value) { & $t 'pc_driver' @($driver.Text, $nvidiaMinDriverVersion) }
        elseif (@($Pc.VcMissing | Where-Object { $_ }).Count) { & $t 'pc_vc' @(($Pc.VcMissing -join ', '), $VcRedistUrl) }
        elseif ($Pc.Files.State -eq 'cloud') { & $t 'pc_cloud' @($Pc.Files.Name) }
        elseif ($Pc.Files.State -ne 'ok') { & $t 'pc_incomplete' @($Pc.Files.Name) }
        elseif ($Pc.Game -eq 'other') { & $t 'pc_version' }
        elseif ($Pc.Refused) { & $t 'pc_refused' @($Pc.Refused) }
        elseif ($Room.Short) { & $t 'no_room' @($Room.Short.Drive.TrimEnd(':'), (Format-NativeGB $Room.Short.NeedMB), (Format-NativeGB $Room.Short.FreeMB)) }
        else { '' }
    if ($o.Stop) { return $o }
    if ($Pc.SmartApp) { & $ask 'smartapp' (& $t 'ask_smartapp') }
    if ($driver -and $Pc.Build -gt 0 -and $Pc.Build -lt 22000 -and $driver.Value -lt (ConvertTo-NvidiaDriverVersion $nvidiaMinDriverVersion).Value) { & $ask 'driver' (& $t 'ask_driver' @($driver.Text, $nvidiaMinDriverVersion)) }
    # (Which driver NVIDIA's files want only they know, once they run; the one we name is what this version is tried with.)
    if ($c -and $c.Name -match '\bRTX\b' -and (Test-NvidiaCard $c.Name)) {
        if (-not $Pc.Dlss) { & $ask 'dlss' (& $t 'ask_dlss') }
        elseif ($driver -and $Pc.Build -ge 22000 -and $driver.Value -lt (ConvertTo-NvidiaDriverVersion $nvidiaMinDriverVersion).Value) { & $ask 'dlss_driver' (& $t 'ask_dlss_driver' @($driver.Text, $nvidiaMinDriverVersion)) }
    }
    # (Without any page file 32 GB are little too.)
    if ($Pc.CommitMB -gt 0 -and ($Pc.CommitMB -lt $NativeCommitMinMB -or (-not @($Pc.PageDrives).Count -and $Pc.CommitMB -lt 40960))) { & $ask 'memory' (& $t 'ask_memory' @((Format-NativeGB $Pc.CommitMB))) }
    if ($Room.Tight) { & $ask 'page' (& $t 'ask_page' @($Room.Tight.Drive.TrimEnd(':'), (Format-NativeGB $Room.Tight.FreeMB), (Format-NativeGB $Room.Tight.NeedMB))) }
    if (@($Pc.Slow).Count) { & $ask 'slow' (& $t 'ask_slow' @((@($Pc.Slow | ForEach-Object { "$_".TrimEnd('\', ':') } | Select-Object -Unique) -join ', '))) }
    # (NVIDIA's own frame generation, which the RTX 40 and 50 have, works only with it. With 8 GB it is off by itself.)
    if ($Pc.Hags -eq 'off' -and $c -and $c.Name -match 'RTX\s*[45]0\d\d' -and $c.MB -ge $NativeCardSmallMB) { & $ask 'hags' (& $t 'ask_hags') }
    if ($Pc.Microcode) { & $ask 'microcode' $Pc.Microcode }
    if ($Pc.OnBattery) { & $ask 'battery' (& $t 'ask_battery') }
    return $o
}

# NVIDIA's shader room for Native's program, as the driver finds it by the program's name. $Text: what `victory.exe nv-profile
# --exe nxiaohu.exe` says. HeapMB; Low: under 1 GB; Profile: whose it is; Ours: it can be set without touching another
# program's; ByChance: another program's only through a pattern with * in it (NVIDIA has one that takes in our name).
function ConvertFrom-NativeHeap([string]$Text) {
    $o = @{ Checked = $false; HeapMB = 0; Low = $false; Profile = ''; Ours = $false; ByChance = $false }
    foreach ($l in ($Text -split '\r?\n')) {
        if ($l -notmatch '(?i)^\s*nxiaohu\.exe:\s*(?:profile\s+"([^"]*)"|in\s+no\s+profile)') { continue }
        $o.Profile = "$($Matches[1])"
        $heap = [regex]::Match($l, '(?i)shader heap\s+(not\s+set|(\d+)\s*MiB)')
        if (-not $heap.Success) { continue }
        $o.Checked = $true
        $o.HeapMB = if ($heap.Groups[2].Success) { [int]$heap.Groups[2].Value } else { 512 }
        $o.Low = $o.HeapMB -lt 1024
        $o.Ours = -not $o.Profile -or (Test-IsOwnNvidiaProfile $o.Profile)
        $o.ByChance = -not $o.Ours -and $l -match '(?i)matched application\s+"[^"]*\*[^"]*"'
        break
    }
    return $o
}
# Whether it is asked before a start: with the driver's 512 MB the game is known to crash after a while. $Kept: 'no' once the player
# has said so. Never for another program's entry, which we do not change.
function Test-NativeHeapAsk($Heap, [string]$Kept = '') { return [bool]($Heap -and $Heap.Checked -and $Heap.Low -and $Heap.Ours -and $Kept -ne 'no') }
function Get-NativeHeap([string]$VictoryExe) {
    if (-not $VictoryExe -or -not [IO.File]::Exists($VictoryExe)) { return (ConvertFrom-NativeHeap '') }
    try {
        $psi = New-Object Diagnostics.ProcessStartInfo($VictoryExe, "nv-profile --exe $NativeGameProgram")
        $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
        $psi.StandardOutputEncoding = New-Object Text.UTF8Encoding($false); $psi.StandardErrorEncoding = $psi.StandardOutputEncoding
        $p = [Diagnostics.Process]::Start($psi)
        $out = $p.StandardOutput.ReadToEndAsync(); $err = $p.StandardError.ReadToEndAsync()
        if (-not $p.WaitForExit(8000)) { $p.Kill(); return (ConvertFrom-NativeHeap '') }
        return (ConvertFrom-NativeHeap "$($out.Result)`n$($err.Result)")
    } catch { return (ConvertFrom-NativeHeap '') }
}

# Words for a program that Windows or a virus scanner did not let have a file (os error 5, 32, 33, 225, 226), or whose file is held
# by a scanner so that it takes the game for running already. '' for any other reason.
function Get-NativeScannerHint([string]$Why, [string]$Repo, [string]$Language = '') {
    if ($Why -match '(?i)os error 4551\b') { return (Get-NativeText 'ask_smartapp' @() $Language) }   # (Smart App Control's own)
    if ($Why -match '(?i)os error (?:5|32|33|225|226)\b|(?:\b(?:nxiaohu|xiaohu-native)\.exe\b|starting the program that makes the pipelines).*os error [23]\b|running already|is infected|virus|unwanted software') { return (Get-NativeText 'scanner' @((Join-Path $Repo 'target\native')) $Language) }
    return ''
}

# ---- Watching it ------------------------------------------------------------------------------------------------

# Its programs that run now, from this folder alone: Id, Window, Starter (xiaohu-native.exe itself, which is not the game).
function Get-NativeProcesses([string]$Exe) {
    if (-not $Exe) { return @() }
    $dir = Split-Path $Exe -Parent
    $names = @()
    foreach ($d in $dir, (Join-Path $dir 'native')) { try { $names += @([IO.Directory]::GetFiles($d, '*.exe') | ForEach-Object { [Management.Automation.WildcardPattern]::Escape([IO.Path]::GetFileNameWithoutExtension($_)) }) } catch { } }
    $names = @($names | Select-Object -Unique)
    if (-not $names.Count) { return @() }
    return @(Get-Process -Name $names -ErrorAction SilentlyContinue | ForEach-Object {
            $path = ''; try { $path = "$($_.Path)" } catch { }
            if ($path -and (Test-PathWithin $path $dir)) { $cpu = 0.0; try { $cpu = $_.TotalProcessorTime.TotalSeconds } catch { }; [pscustomobject]@{ Id = $_.Id; Cpu = $cpu; Window = $_.MainWindowHandle -ne [IntPtr]::Zero; Starter = $path -ieq $Exe } }
        })
}
# The game itself has a window; its program without one compiles pipelines in the background.
function Test-NativeGameRunning($Processes) { return @($Processes | Where-Object { $_.Window -and -not $_.Starter }).Count -gt 0 }

# Asks the work Native goes on with behind a closed game to stop, so that Classic has the card for itself.
function Stop-NativeBackground([string]$Exe) {
    try {
        $made = Join-Path (Split-Path $Exe -Parent) 'native'
        if (Test-Path -LiteralPath (Join-Path $made 'preparing.lock')) { [IO.File]::WriteAllText((Join-Path $made 'preparing.stop'), '') }
    } catch { }
}

# Whether that work still goes on: its lock is held open as long as it does.
function Test-NativeBackground([string]$Exe) {
    $lock = Join-Path (Split-Path $Exe -Parent) 'native\preparing.lock'
    if (-not [IO.File]::Exists($lock)) { return $false }
    try { (New-Object IO.FileStream($lock, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)).Dispose(); return $false }
    # (A file that may only not be written to is held by nobody.)
    catch { return $_.Exception.GetBaseException() -isnot [UnauthorizedAccessException] }
}
# Asks it to stop and waits until it has, $Seconds at the most. $true: nothing works there any more. $Pump: keeps a window alive.
function Wait-NativeBackground([string]$Exe, [double]$Seconds = 15, [scriptblock]$Pump = $null) {
    if (-not $Exe -or -not (Test-NativeBackground $Exe)) { return $true }
    Stop-NativeBackground $Exe
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) { Wait-LeftoverPollSlice -Milliseconds 200 -Pump $Pump; if (-not (Test-NativeBackground $Exe)) { Start-Sleep -Milliseconds 300; return $true } }
    return $false
}
# Asks a setup that compiles to end by itself: it then clears away what NVIDIA's driver laid down meanwhile (gigabytes). Of the other
# step nothing stays behind, and it is ended at once. $true: asked, so give it time.
function Request-NativeSetupStop([string]$Exe, [hashtable]$State) {
    if ("$($State.Label)" -notmatch 'build|pipeline') { return $false }
    try { [IO.File]::WriteAllText((Join-Path (Split-Path $Exe -Parent) 'native\preparing.stop'), ''); return $true } catch { return $false }
}

# Ends a setup nobody watches any more, the window being gone. What it says is read on meanwhile: a full pipe would hold it, and it
# could not clear away. By force after $Seconds. $Nat: Exe, State, Proc, Reads, Lines.
function Stop-NativeSetup($Nat, [double]$Seconds = 15) {
    try {
        if ($Nat.Proc -and (Request-NativeSetupStop $Nat.Exe $Nat.State)) {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while (-not $Nat.Proc.HasExited -and $clock.Elapsed.TotalSeconds -lt $Seconds) { [void](Read-ProcessLines $Nat.Proc $Nat.Reads $Nat.Lines); Start-Sleep -Milliseconds 100 }
        }
    } catch { }
    Stop-NativeTree $Nat.Proc
}

# How many seconds something has gone on while the PC was awake: what lies between two looks counts for $Most at the most, so
# that hours asleep are no slow start.
function Add-NativeAwake([double]$Awake, [datetime]$Last, [datetime]$Now, [double]$Most = 5) { return $Awake + [Math]::Min($Most, [Math]::Max(0.0, ($Now - $Last).TotalSeconds)) }

# Ends what a start that is given up has left: the game's program without a window, begun since $Since; what compiles behind it is
# asked to end.
function Stop-NativeLeft([string]$Exe, [datetime]$Since) {
    foreach ($p in @(Get-NativeProcesses $Exe | Where-Object { -not $_.Starter -and -not $_.Window })) {
        try { $of = [Diagnostics.Process]::GetProcessById($p.Id); try { if ($of.StartTime -ge $Since) { Stop-NativeTree $of } } finally { $of.Dispose() } } catch { }
    }
    Stop-NativeBackground $Exe
}

# What the launcher does now, a second after the last time. Action: starting, running, grace, ended, failed, close.
# Stable: the start counts as a good one from here on.
function Resolve-NativeWatchStep {
    param([bool]$StarterAlive, [int]$StarterCode = 0, [bool]$GameWindow, [bool]$GameAny, [bool]$Seen, [bool]$Stable,
        # Seconds since its log last grew, and since it last used the processor: a slow drive or a virus scanner takes its time.
        [double]$LogQuiet = 1e9, [double]$CpuQuiet = 1e9, [double]$SinceStart = 0, [double]$WithWindow = 0, [double]$Idle = 0, [bool]$CloseWhilePlaying, [string]$Reason = '')
    if ($GameWindow) {
        $good = $Stable -or $WithWindow -ge $NativeStableSeconds
        return @{ Action = $(if ($good -and $CloseWhilePlaying -and -not $StarterAlive) { 'close' } else { 'running' }); Seen = $true; Stable = $good }
    }
    if ($StarterAlive) { return @{ Action = 'starting'; Seen = $Seen; Stable = $Stable } }
    if ($StarterCode -ne 0) { return @{ Action = 'failed'; Seen = $Seen; Stable = $Stable } }
    if (-not $Seen) {
        # It said the game has begun, and there is no window yet.
        if ($GameAny -and ($SinceStart -lt 180 -or $LogQuiet -lt 120 -or ($CpuQuiet -lt 60 -and $SinceStart -lt 1200))) { return @{ Action = 'starting'; Seen = $false; Stable = $false } }
        if (-not $GameAny -and $Idle -lt 5) { return @{ Action = 'starting'; Seen = $false; Stable = $false } }
        return @{ Action = 'failed'; Seen = $false; Stable = $false }
    }
    if ($Stable) { return @{ Action = $(if ($Idle -lt $NativeRestartSeconds) { 'grace' } else { 'ended' }); Seen = $true; Stable = $true } }
    if ($Reason) { return @{ Action = 'failed'; Seen = $true; Stable = $false } }
    return @{ Action = $(if ($Idle -lt $NativeRestartSeconds) { 'grace' } else { 'ended' }); Seen = $true; Stable = $false }
}

# ---- Its logs ---------------------------------------------------------------------------------------------------

# How long its logs since $Since are together, asked of the files themselves: Windows writes the time and size of an open file
# into its folder late.
function Get-NativeLogBytes($Place, $Since) {
    $sum = [int64]0
    try {
        foreach ($f in [IO.Directory]::GetFiles((ConvertTo-LongPath $Place.Logs), '*.log')) {
            if ([IO.File]::GetCreationTime($f) -lt $Since -and [IO.File]::GetLastWriteTime($f) -lt $Since) { continue }
            $s = New-Object IO.FileStream($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete')
            try { $sum += $s.Length } finally { $s.Dispose() }
        }
    } catch { }
    return $sum
}
# Its logs, the newest first. $Since: only those written to from then on.
function Get-NativeLogs($Place, $Since = $null) {
    if (-not $Place.Logs) { return @() }
    try {
        return @(Get-ChildItem -LiteralPath $Place.Logs -Filter *.log -File -ErrorAction Stop | Where-Object { $null -eq $Since -or $_.LastWriteTime -ge $Since } | Sort-Object LastWriteTime -Descending)
    } catch { return @() }
}
# The last $Bytes of a text file, as lines; also while its program writes it.
function Read-NativeLines([string]$Path, [int]$Bytes = 1048576) {
    try {
        $f = New-Object IO.FileStream((ConvertTo-LongPath $Path), [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete')
        try {
            $cut = $f.Length -gt $Bytes
            if ($cut) { [void]$f.Seek(-$Bytes, [IO.SeekOrigin]::End) }
            $rd = New-Object IO.StreamReader($f, [Text.Encoding]::UTF8)
            $lines = @(($rd.ReadToEnd() -replace '\x1b\[[0-9;]*[A-Za-z]', '') -split "`r?`n")
        } finally { $f.Dispose() }
        if ($cut) { $lines = @($lines | Select-Object -Skip 1) }
        return @($lines | Where-Object { "$_".Trim() })
    } catch { return @() }
}
$NativeReasonMark = 'the game cannot start: |the game ends here: |host GPU device removed: '
# Why the game ended or did not start, as its own logs since $Since say; Log: where it stands, else the newest log.
function Get-NativeReason($Place, $Since = $null) {
    $logs = @(Get-NativeLogs $Place $Since)
    foreach ($g in $logs) {
        $hit = @(Read-NativeLines $g.FullName | Where-Object { $_ -match $NativeReasonMark })
        if ($hit.Count) { return @{ Why = ($hit[$hit.Count - 1] -replace "^.*?(?:$NativeReasonMark)", '').Trim(); Log = $g.FullName } }
    }
    return @{ Why = ''; Log = $(if ($logs.Count) { $logs[0].FullName } else { '' }) }
}

# Whether the start marked at $Mark (UTC, in launcher.ini until it has run for a while) went wrong: it named a reason, or its
# logs end within two minutes, as when the PC froze. Bad, Why, Log.
function Test-NativeStartBad([string]$Mark, $Place) {
    $at = [datetime]::MinValue
    if (-not [datetime]::TryParseExact($Mark, 'yyyy-MM-ddTHH:mm:ssZ', [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]'AssumeUniversal, AdjustToUniversal', [ref]$at)) { return @{ Bad = $false; Why = ''; Log = '' } }
    $since = $at.ToLocalTime()
    $r = Get-NativeReason $Place $since
    if ($r.Why) { return @{ Bad = $true; Why = $r.Why; Log = $r.Log } }
    $logs = @(Get-NativeLogs $Place $since)
    return @{ Bad = (-not $logs.Count -or ($logs[0].LastWriteTime - $since).TotalSeconds -lt 120); Why = ''; Log = $r.Log }
}

# Whether the last run of Native lost the card: it leaves this file beside its settings then, and takes it away when it starts again.
function Test-NativeCardLost($Place) {
    if ($Place.Trouble -or -not $Place.Title) { return $false }
    foreach ($d in $Place.Title, $Place.Data) { if ([IO.File]::Exists((ConvertTo-LongPath (Join-Path $d 'watch-the-card.txt')))) { return $true } }
    return $false
}

# Puts the newest record of each kind of test run (record-<word>-<yyyymmdd-hhmmss>.txt, which Native writes beside its logs) into $To,
# whole. The names of the copies. Native writes no name and no path into them; should one stand there all the same, it goes.
function Copy-NativeRecords($Place, [string]$To) {
    $out = @()
    if ($Place.Trouble -or -not $Place.Logs) { return $out }
    try { $all = @([IO.Directory]::GetFiles((ConvertTo-LongPath $Place.Logs), 'record-*.txt') | ForEach-Object { [IO.Path]::GetFileName($_) } | Where-Object { $_ -match '^record-(?:[a-z0-9-]+-)?\d{8}-\d{6}\.txt$' }) } catch { return $out }
    # (A name that is a word as well, Max or Ray, goes only where it stands in a path: the record is full of words.)
    $names = New-Object System.Collections.ArrayList
    foreach ($n in @($env:USERPROFILE, '<profile>'), @($env:USERNAME, '<user>'), @($env:COMPUTERNAME, '<PC>')) {
        $is = "$($n[0])".Trim(); if (-not $is) { continue }
        $as = [regex]::Escape($is)
        if ($n[1] -eq '<profile>') { [void]$names.Add(@("(?i)$as(?!\w)", $n[1])) }
        else { [void]$names.Add(@("(?i)(?<=[\\/])$as(?!\w)", $n[1])); if ($is.Length -ge 5 -and $is -match '[\d\s_-]') { [void]$names.Add(@("(?i)(?<!\w)$as(?!\w)", $n[1])) } }
    }
    foreach ($kind in @($all | Group-Object { $_ -replace '-?\d{8}-\d{6}\.txt$', '' } | Sort-Object Name)) {
        $name = @($kind.Group | Sort-Object { $_.Substring($_.Length - 19) } -Descending)[0]
        try {
            $f = New-Object IO.FileStream((ConvertTo-LongPath (Join-Path $Place.Logs $name)), [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete')
            try { $rd = New-Object IO.StreamReader($f, [Text.Encoding]::UTF8); $text = $rd.ReadToEnd() } finally { $f.Dispose() }
            foreach ($n in $names) { $text = [regex]::Replace($text, $n[0], $n[1]) }
            [IO.File]::WriteAllText((ConvertTo-LongPath (Join-Path $To $name)), $text, (New-Object Text.UTF8Encoding($false)))
            $out += $name
        } catch { }
    }
    return $out
}

# Why its program ended, from its own words: the reason alone, and the log it names.
function Split-NativeWhy([hashtable]$State) {
    $why = if ($State.Why) { $State.Why } else { Get-LastNativeWords $State.Tail }
    if ($why -match '^(.*?)\s*\(its log: (.+)\)$') { return @{ Why = $Matches[1]; Log = $Matches[2] } }
    return @{ Why = $why; Log = '' }
}

# What REPORT adds of the second engine, at most $Most lines; nothing where it was never used. The lines are raw: report.ps1
# takes names and paths out of them as out of all others.
function Get-NativeReportLines($Menu, [string]$Repo, [int]$Most = 45, [datetime]$Now = (Get-Date)) {
    $exe = Get-NativeExe $Repo
    $place = Get-NativePlace $Menu $Repo
    $logs = @(Get-NativeLogs $place)
    $chosen = (Get-EngineChoice $Menu) -eq 'native'
    if (-not $chosen -and (-not $logs.Count -or ($Now - $logs[0].LastWriteTime).TotalDays -gt 14)) { return @() }
    $inv = [Globalization.CultureInfo]::InvariantCulture
    $out = New-Object System.Collections.ArrayList
    [void]$out.Add("Engine:    $(if ($chosen -and $exe) { 'Native (beta) is chosen' } elseif ($chosen) { 'Native (beta) is chosen, but its program is not there: Classic starts' } else { 'Classic is chosen; Native (beta) ran before' })")
    if ($place.Trouble) { [void]$out.Add("Native:    not started: $($place.Trouble)"); return @($out) }
    if ($exe) {
        $s = Get-NativeSetup $exe $place
        [void]$out.Add("Native:    shader pack $(if ($s.Pack) { 'made' } else { 'not made' }), pipelines $(if ($s.Pipelines) { 'made' } else { 'not made' })$(if ($s.Short) { "; free disk space is short: $(Format-NativeGB $s.Short.NeedMB) GB needed, $(Format-NativeGB $s.Short.FreeMB) GB free" })")
    }
    $seed = ConvertTo-LongPath (Join-Path $place.Title 'seeded-from.txt')
    if ([IO.File]::Exists($seed)) {
        $k = @{}
        foreach ($l in (Read-NativeLines $seed 4096)) { if ($l -match '^([a-z_]+)=(.*)$') { $k[$Matches[1]] = $Matches[2] } }
        [void]$out.Add("Native:    $($k['saves']) saves copied at $($k['copied']), $($k['left_out']) left out")
    }
    if (-not $logs.Count) { [void]$out.Add('Native:    no log yet'); return @($out) }
    # A start has a log of the program that starts the game and one of the game: the newest one and what was written with it.
    $run = @($logs | Where-Object { ($logs[0].LastWriteTime - $_.LastWriteTime).TotalMinutes -le 2 } | Select-Object -First 2)
    $why = Get-NativeReason $place $run[$run.Count - 1].LastWriteTime
    if ($why.Why) { [void]$out.Add("Native:    ended: $($why.Why)") }
    $crash = Join-Path $place.Title 'crashes.log'
    if ([IO.File]::Exists((ConvertTo-LongPath $crash)) -and ([IO.File]::GetLastWriteTime((ConvertTo-LongPath $crash)) -ge $logs[0].LastWriteTime.AddMinutes(-10))) {
        [void]$out.Add('Native:    the end of crashes.log')
        foreach ($l in @(Read-NativeLines $crash 65536 | Select-Object -Last 8)) { [void]$out.Add("           $($l.Trim())") }
    }
    foreach ($g in $run) {
        $lines = @(Read-NativeLines $g.FullName)
        [void]$out.Add("Native:    log of $($g.LastWriteTime.ToString('yyyy-MM-dd HH:mm', $inv)), $([int][Math]::Ceiling($g.Length / 1KB)) KB, $($lines.Count) lines")
        $bad = @($lines | Where-Object { $_ -match '\b(?:ERROR|WARN)\b' } | Select-Object -Last 6)
        $tail = @($lines | Select-Object -Last 8)
        foreach ($l in @($lines | Select-Object -First 3) + $bad + $tail | Select-Object -Unique) { [void]$out.Add("           $($l.Trim())") }
    }
    if ($out.Count -gt $Most) { return @($out | Select-Object -First $Most) }
    return @($out)
}

# The last line: only with it is all of the above there (launcher-gui.ps1 asks for it before it calls anything of this file).
$script:NativeScriptReady = $true
