# The second engine in the launcher (scripts\launcher-native.ps1): the choice, its folders, the copy of the saves, what it is
# told of the settings, its first setup, what a start that goes wrong leads to, and its part of the report.
#   pwsh -NoProfile -File scripts\tests\launcher-native.ps1 [-Work <folder>] [-All] [-NoReport]      (powershell 5.1 too)
# Neither the game nor xiaohu-native.exe is started: a small program made here stands in for it. All files are made up, in a
# folder of the test's own; Classic's made-up folder must be the same byte for byte after everything.
param([string]$Work = '', [switch]$All, [switch]$NoReport)
$ErrorActionPreference = 'Stop'
$scripts = Split-Path $PSScriptRoot -Parent
$tree = Split-Path $scripts -Parent
if (-not $Work) { $Work = if (Test-Path -LiteralPath 'E:\vt\tmp' -PathType Container) { 'E:\vt\tmp' } else { [IO.Path]::GetTempPath() } }
$root = Join-Path $Work ("launcher-native-{0}-{1}" -f $PID, ([guid]::NewGuid().ToString('N').Substring(0, 6)))
$script:fails = 0; $script:count = 0
function Test-That($Ok, [string]$What) {
    $script:count++
    if (-not $Ok) { $script:fails++ }
    if ($All -or -not $Ok) { Write-Host "$(if ($Ok) { 'ok  ' } else { 'FAIL' }) $What" }
}
$clear = { Get-ChildItem Env:XIAOHU_*, Env:VICTORY_*, Env:GTA6_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item "Env:$($_.Name)" } }
$kept = @{}; Get-ChildItem Env:XIAOHU_*, Env:VICTORY_*, Env:GTA6_* -ErrorAction SilentlyContinue | ForEach-Object { $kept[$_.Name] = $_.Value }
$keptLocal = $env:LOCALAPPDATA
$utf8 = New-Object Text.UTF8Encoding($false)
function Put([string]$Path, [string]$Text = 'x') { [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path)); [IO.File]::WriteAllText($Path, $Text, $utf8) }
# Every file below a folder with its bytes and its time, as one text.
function Get-TreeText([string]$Dir) {
    if (-not [IO.Directory]::Exists($Dir)) { return '' }
    return (@([IO.Directory]::GetFileSystemEntries($Dir, '*', [IO.SearchOption]::AllDirectories) | Sort-Object | ForEach-Object {
                "$_|$(if ([IO.File]::Exists($_)) { "$([IO.File]::GetLastWriteTimeUtc($_).Ticks)|$([Convert]::ToBase64String([IO.File]::ReadAllBytes($_)))" })" }) -join "`n")
}
# A version of a save as both engines write it: manifest, blobs, and the parts by number.
function Put-Save([string]$Dir, [string]$Name, [string[]]$Parts, [int]$Said = -1) {
    [void][IO.Directory]::CreateDirectory($Dir)
    $m = New-Object IO.MemoryStream
    foreach ($s in @($Name, '') + @(for ($i = 0; $i -lt $Parts.Count; $i++) { "part$i" })) { $b = $utf8.GetBytes($s); $m.Write([BitConverter]::GetBytes([uint32]$b.Length), 0, 4); $m.Write($b, 0, $b.Length) }
    [IO.File]::WriteAllBytes("$Dir\manifest", $m.ToArray())
    [IO.File]::WriteAllBytes("$Dir\blobs", [BitConverter]::GetBytes([uint32]$(if ($Said -ge 0) { $Said } else { $Parts.Count })))
    for ($i = 0; $i -lt $Parts.Count; $i++) { [IO.File]::WriteAllText("$Dir\$i", $Parts[$i], $utf8) }
}
try {
    & $clear
    $env:LOCALAPPDATA = Join-Path $root 'local'
    . (Join-Path $scripts 'launch-checks.ps1')
    . (Join-Path $scripts 'launcher-native.ps1')
    $text = [IO.File]::ReadAllText((Join-Path $scripts 'launcher-native.ps1'))
    Test-That ($text -notmatch '[^\x00-\x7F]') 'launcher-native.ps1 is ASCII only'
    $repo = Join-Path $root 'app'
    $appHome = Join-Path $root 'local\victory'
    [void][IO.Directory]::CreateDirectory($repo)
    [void][IO.Directory]::CreateDirectory($appHome)

    # ---- The choice ----
    Test-That ((Get-NativeExe $repo) -eq '' -and (Get-EngineToStart @{ XIAOHU_ENGINE = 'native' } $repo) -eq 'classic') 'without its program Classic starts, whatever the line says'
    $exe = Join-Path $repo 'target\native\xiaohu-native.exe'
    Put $exe
    $said = @(foreach ($v in $null, '', 'classic', 'native', ' "Native" ', '1', 'nativ') { Get-EngineToStart @{ XIAOHU_ENGINE = $v } $repo }) -join ','
    Test-That ($said -eq 'classic,classic,classic,native,native,classic,classic' -and (Get-EngineToStart $null $repo) -eq 'classic') "Classic unless the line says native ($said)"

    # ---- Folders ----
    $place = Get-NativePlace @{} $repo
    Test-That (-not $place.Trouble -and $place.Data -eq "$appHome\data-native" -and $place.Cache -eq "$appHome\cache-native" -and $place.Logs -eq "$appHome\data-native\logs" -and $place.ClassicData -eq "$appHome\data") "its own folders beside Classic's ($($place.Data); $($place.Trouble))"
    foreach ($bad in @("$appHome\data", 'as Classic'), @("$appHome\data\7952987A\saves", 'in Classic''s'), @($appHome, 'around Classic''s'), @("$appHome\logs", 'the logs'), @("$appHome\cache-native", 'its own cache')) {
        Test-That ((Get-NativePlace @{ XIAOHU_NATIVE_DATA_DIR = $bad[0] } $repo).Trouble) "a folder for its saves is refused: $($bad[1])"
    }
    Test-That ((Get-NativePlace @{ XIAOHU_DATA_DIR = "$appHome\data-native" } $repo).Trouble) 'Classic''s saves in the folder of Native: refused'
    Test-That ((Get-NativePlace @{ XIAOHU_NATIVE_CACHE_DIR = "$appHome\cache" } $repo).Trouble) 'Classic''s cache is refused'
    $other = Get-NativePlace @{ XIAOHU_NATIVE_DATA_DIR = "$root\elsewhere" } $repo
    Test-That (-not $other.Trouble -and $other.Data -eq "$root\elsewhere") 'another folder named by hand is taken'
    $throws = { param($p) try { Assert-NativeWrite $p $place; $false } catch { $true } }
    Test-That ((& $throws "$appHome\data\x") -and (& $throws "$repo\victory-settings.txt") -and (& $throws "$appHome\data-native\..\data\x") -and (& $throws "$appHome\data-native2\x") -and -not (& $throws "$appHome\data-native\x")) 'nothing is written outside its folders'

    # ---- The saves ----
    # Each case has a made-up folder of Classic's and one of Native's; Classic's is compared byte for byte after every copy.
    $user = 'saves\0009000000000001\00000000-0000-0000-0000-00007952987a'
    $is = { param($p) if ([IO.File]::Exists($p)) { [IO.File]::ReadAllText($p) } else { '-' } }
    $of = { param($n) Get-SaveFolderName $n }
    function New-Case([string]$Name, [hashtable]$More = @{}) {
        $d = Join-Path $root "case-$Name"
        $menu = @{ XIAOHU_HOME = "$d\home"; XIAOHU_DATA_DIR = "$d\classic"; XIAOHU_NATIVE_DATA_DIR = "$d\native"; XIAOHU_NATIVE_CACHE_DIR = "$d\cache" }
        foreach ($k in $More.Keys) { $menu[$k] = $More[$k] }
        [void][IO.Directory]::CreateDirectory("$d\game")
        $p = Get-NativePlace $menu $repo
        if ($p.Trouble) { throw "case ${Name}: $($p.Trouble)" }
        return @{ Dir = $d; Place = $p; Data = "$d\classic"; Real = "$d\classic\7952987A"; To = "$($p.Title)\$user"; Title = $p.Title; Game = "$d\game" }
    }
    function Copy-Case($Case, [switch]$Again, [int64]$FreeMB = -2, [bool]$Runs = $false) {
        $was = Get-TreeText $Case.Data
        $r = Copy-ClassicSaves $Case.Place $Case.Game -Again:$Again -FreeMB $FreeMB -Running ([scriptblock]::Create("`$$Runs"))
        $r.Same = (Get-TreeText $Case.Data) -ceq $was
        $r.Rest = @([IO.Directory]::GetDirectories($Case.Dir, '.seed*', 'AllDirectories')).Count
        return $r
    }
    # (A value of the function's own, from its description: the sum of "a".)
    Test-That ((& $of 'a') -ceq 'a~af63dc4c8601ec8c' -and (& $of 'x/y.z') -clike 'x%2Fy%2Ez~*' -and (& $of ('n' * 120)).Length -eq 117 -and (ConvertFrom-SaveFile 'x%2Fy%2Ez') -ceq 'x/y.z' -and $null -eq (ConvertFrom-SaveFile 'x.y') -and $null -eq (ConvertFrom-SaveFile '%41')) 'the name of a save''s folder is made as both engines make it'

    $c = New-Case 'plain'
    $r = Copy-Case $c
    Test-That ($r.State -eq 'none' -and $r.Same -and -not [IO.Directory]::Exists($c.Title)) "no saves at all: said, and nothing is made ($($r.State) $($r.Why))"
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v3" 'SARC0001' 'old three', 'b'
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v12" 'SARC0001' 'new twelve', 'b', ''
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v13.new" 'SARC0001' @('half')
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0003')\v0" 'SARC0003' @('zero')
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0004')\v1" 'SARC0004' 'a', 'b'; [IO.File]::Delete("$($c.Real)\$user\$(& $of 'SARC0004')\v1\1")
    Put-Save "$($c.Real)\$user\$(& $of 'SettingsProfileSettings')\v2" 'SettingsProfileSettings' @('common')
    Put "$($c.Real)\storage\GA6photo1" 'photo'; Put "$($c.Real)\storage\deep\er\file" 'deep'; Put "$($c.Real)\achievements.txt" "1`t100"; Put "$($c.Real)\settings.ini" "[picture]`r`nupscaler = xess`r`n"
    $r = Copy-Case $c -FreeMB 100
    Test-That ($r.State -eq 'failed' -and $r.Same -and $r.Rest -eq 0 -and -not [IO.Directory]::Exists($c.Title)) "a full disk: nothing half made stays ($($r.Why))"
    $r = Copy-Case $c
    Test-That ($r.State -eq 'copied' -and $r.Saves -eq 2 -and $r.Left -eq 1 -and $r.Same -and $r.Rest -eq 0) "whole saves are copied, one that is whole in no version is named ($($r.State), $($r.Saves), $($r.Left) $($r.Why))"
    Test-That ((& $is "$($c.To)\$(& $of 'SARC0001')\v12\0") -eq 'new twelve' -and (& $is "$($c.To)\$(& $of 'SARC0001')\v12\2") -eq '' -and @([IO.Directory]::GetDirectories("$($c.To)\$(& $of 'SARC0001')")).Count -eq 1) 'the newest whole version alone, by number and not by letters'
    Test-That ((& $is "$($c.To)\$(& $of 'SARC0003')\v1\0") -eq 'zero' -and -not [IO.Directory]::Exists("$($c.To)\$(& $of 'SARC0004')")) 'version nought becomes one; what is not whole does not come along'
    Test-That ((& $is "$($c.To)\$(& $of 'SettingsProfileSettings')\v2\0") -eq 'common' -and (& $is "$($c.Title)\storage\GA6photo1") -eq 'photo' -and (& $is "$($c.Title)\storage\deep\er\file") -eq 'deep' -and (& $is "$($c.Title)\achievements.txt") -eq "1`t100") 'photos, stored files and trophies come along'
    Test-That (-not [IO.File]::Exists("$($c.Title)\settings.ini") -and (& $is "$($c.Title)\seeded-from.txt") -match '(?m)^saves=2\r?$') 'Classic''s settings.ini is not copied, and a note says what was'
    [IO.File]::AppendAllText("$($c.To)\$(& $of 'SARC0001')\v12\0", ' and more')
    $r = Copy-Case $c
    Test-That ($r.State -eq 'kept' -and $r.Same -and (& $is "$($c.Real)\$user\$(& $of 'SARC0001')\v12\0") -eq 'new twelve') 'the next start leaves its saves alone, and a change in them is none in Classic''s'
    Put "$($c.Title)\settings.ini" 'its own'; Put "$($c.Title)\profiles.txt" 'two'; Put-Save "$($c.Title)\profiles\two\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('of another profile')
    $r = Copy-Case $c -Again
    Test-That ($r.State -eq 'copied' -and (& $is "$($c.To)\$(& $of 'SARC0001')\v12\0") -eq 'new twelve' -and (& $is "$($r.Aside)\$user\$(& $of 'SARC0001')\v12\0") -eq 'new twelve and more' -and (& $is "$($c.Title)\settings.ini") -eq 'its own' -and (& $is "$($c.Title)\profiles\two\$user\$(& $of 'SARC0001')\v1\0") -eq 'of another profile') "asked for again: its saves lie aside, its settings and other profiles stay ($($r.Aside) $($r.Why))"
    [IO.Directory]::Delete("$($c.Real)\saves", $true)
    $r = Copy-Case $c -Again
    Test-That ($r.State -eq 'none' -and -not $r.Aside -and (& $is "$($c.To)\$(& $of 'SARC0001')\v12\0") -eq 'new twelve') 'asked for again with nothing in Classic: Native keeps what it has'

    # A first copy without a save in it does not keep a later one out.
    $c = New-Case 'later'
    Put "$($c.Real)\achievements.txt" "1`t5"; Put-Save "$($c.Real)\$user\$(& $of 'SettingsProfileSettings')\v1" 'SettingsProfileSettings' @('s')
    $r1 = Copy-Case $c; $r2 = Copy-Case $c
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('made later')
    $r3 = Copy-Case $c
    Test-That ("$($r1.State)/$($r1.Saves) $($r2.State)/$($r2.Saves) $($r3.State)/$($r3.Saves)" -ceq 'copied/0 none/0 copied/1' -and -not $r2.Aside -and (& $is "$($c.To)\$(& $of 'SARC0001')\v1\0") -eq 'made later') "a save made in Classic after an empty copy is still found ($($r1.State) $($r2.State) $($r3.State) $($r3.Why))"

    # Damaged newest versions: another name in it, letters that are none, a wrong count, a cut manifest.
    $c = New-Case 'damaged'
    $s = 0
    foreach ($how in 'name', 'letters', 'count', 'cut', 'gone') {
        $s++; $n = "SARC100$s"; $d = "$($c.Real)\$user\$(& $of $n)"
        Put-Save "$d\v7" $n @("good $how")
        Put-Save "$d\v8" $(if ($how -eq 'name') { 'SARC9999' } else { $n }) @('bad') $(if ($how -eq 'count') { 2 } else { -1 })
        $m = [IO.File]::ReadAllBytes("$d\v8\manifest")
        if ($how -eq 'letters') { $m[$m.Length - 1] = 0xC3; [IO.File]::WriteAllBytes("$d\v8\manifest", $m) }
        if ($how -eq 'cut') { [IO.File]::WriteAllBytes("$d\v8\manifest", $m[0..($m.Length - 3)]) }
        if ($how -eq 'gone') { [IO.File]::Delete("$d\v8\manifest") }
    }
    $r = Copy-Case $c
    $good = @('name', 'letters', 'count', 'cut', 'gone' | Where-Object { $s = [Array]::IndexOf(@('name', 'letters', 'count', 'cut', 'gone'), $_) + 1; (& $is "$($c.To)\$(& $of "SARC100$s")\v7\0") -ceq "good $_" })
    Test-That ($r.State -eq 'copied' -and $r.Saves -eq 5 -and $r.Left -eq 0 -and $good.Count -eq 5 -and $r.Same) "a damaged newest version never takes the place of the good one before it ($($good -join ', ') $($r.Why))"
    # One that is only held just now is no damaged one.
    $held = New-Object IO.FileStream("$($c.Real)\$user\$(& $of 'SARC1001')\v7\0", [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
    $c2 = $c.Place.Clone(); $c2.Data = "$($c.Dir)\native2"; $c2.Title = "$($c2.Data)\7952987A"
    $r = Copy-ClassicSaves $c2 $c.Game -Running { $false }
    $held.Dispose()
    Test-That ($r.State -eq 'failed' -and $r.Why -and -not [IO.Directory]::Exists($c2.Title)) "a file that cannot be read stops the copy, and no older save is taken in its place ($($r.Why))"

    # The form of the first versions.
    $c = New-Case 'oldform'
    Put "$($c.Real)\$user\SARC0001\part%2Eb" 'second'; Put "$($c.Real)\$user\SARC0001\Part" 'first'; Put "$($c.Real)\$user\SARC0001\.display" 'My save'; Put "$($c.Real)\$user\SARC0001\desktop.ini" 'x'
    Put "$($c.Real)\$user\SARC0002\part" 'old form'; Put-Save "$($c.Real)\$user\$(& $of 'SARC0002')\v1" 'SARC0002' @('new form')
    Put-Save "$($c.Real)\$user\backup" 'SARC0002' @('a copy of the player')
    Put "$($c.Real)\$user\mycopies\SARC0003\part" 'kept by hand'
    $r = Copy-Case $c
    $d = "$($c.To)\$(& $of 'SARC0001')\v1"
    $names = if ([IO.File]::Exists("$d\manifest")) { (Read-SaveManifest ([IO.File]::ReadAllBytes("$d\manifest"))) -join '|' } else { '-' }
    Test-That ($r.State -eq 'copied' -and $r.Saves -eq 2 -and $names -ceq 'SARC0001|My save|Part|part.b' -and (& $is "$d\0") -eq 'first' -and (& $is "$d\1") -eq 'second' -and $r.Same) "saves of the oldest form come along in today's ($names $($r.State) $($r.Saves) $($r.Why))"
    Test-That ((& $is "$($c.To)\$(& $of 'SARC0002')\v1\0") -eq 'new form' -and @([IO.Directory]::GetDirectories($c.To)).Count -eq 2) 'where both forms are there today''s counts, and copies a player keeps there are none'

    # The folder of players whose game names no number.
    $zero = 'saves\0009000000000001\00000000-0000-0000-0000-000000000000'
    $c = New-Case 'zero'
    Put-Save "$($c.Data)\00000000\$zero\$(& $of 'SARC0001')\v2" 'SARC0001' @('of old'); Put "$($c.Data)\00000000\achievements.txt" "3`t7"; Put "$($c.Data)\00000000\storage\GA1" 'old photo'
    $r = Copy-Case $c
    Test-That ($r.State -eq 'copied' -and $r.Saves -eq 1 -and (& $is "$($c.To)\$(& $of 'SARC0001')\v2\0") -eq 'of old' -and (& $is "$($c.Title)\achievements.txt") -eq "3`t7" -and (& $is "$($c.Title)\storage\GA1") -eq 'old photo' -and $r.Same) "saves in 00000000 come along where Native looks for them ($($r.State) $($r.Why))"
    $c = New-Case 'zeroboth'
    Put-Save "$($c.Data)\00000000\$zero\$(& $of 'SARC0001')\v2" 'SARC0001' @('of old'); Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v2" 'SARC0001' @('of today')
    $said = foreach ($how in 'none', 'unnamed', 'named', 'other', 'recovered', 'nogame') {
        $x = $c.Clone(); $x.Place = $c.Place.Clone(); $x.Place.Data = "$($c.Dir)\native-$how"; $x.Place.Title = "$($x.Place.Data)\7952987A"
        if ($how -eq 'unnamed') { Put "$($c.Game)\MicrosoftGame.config" '<Game><Identity Name="x"/></Game>' }
        if ($how -eq 'named') { Put "$($c.Game)\MicrosoftGame.config" '<Game><TitleId>0x7952987A</TitleId></Game>' }
        if ($how -eq 'other') { Put "$($c.Game)\MicrosoftGame.config" '<Game><TitleId>11112222</TitleId></Game>' }
        if ($how -eq 'recovered') { [void][IO.Directory]::CreateDirectory("$($c.Real)\save-backups\zero-id-recovery-20261201") }
        if ($how -eq 'nogame') { [IO.Directory]::Delete("$($c.Real)\save-backups", $true); $x.Game = '' }
        $r = Copy-Case $x; "$($r.State):$(& $is "$($x.Place.Title)\$user\$(& $of 'SARC0001')\v2\0")"
    }
    Test-That (($said -join ' ') -ceq 'copied:of old copied:of old copied:of today failed:- copied:of today failed:-') "saves in both folders: the one Classic plays, and none where that cannot be told ($($said -join ' '))"

    # Playthroughs.
    $p2 = 'p20261226-133712'
    $c = New-Case 'plays'
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('first story'); Put-Save "$($c.Real)\$user\$(& $of 'SettingsProfileSettings')\v1" 'SettingsProfileSettings' @('common')
    Put-Save "$($c.Real)\playthroughs\$p2\7952987A\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('second story')
    $mark = "xiaohu playthrough chosen 1`r`nplaythrough=$p2`r`nend`r`n"
    $said = foreach ($how in 'off', 'on', 'cut', 'head', 'none', 'lost', 'first') {
        $x = $c.Clone(); $x.Place = $c.Place.Clone(); $x.Place.Data = "$($c.Dir)\native-$how"; $x.Place.Title = "$($x.Place.Data)\7952987A"; $x.Place.Playthroughs = $how -ne 'off'
        $file = "$($c.Real)\playthroughs\chosen.txt"
        switch ($how) {
            'cut' { Put $file $mark.Substring(0, $mark.Length - 5) } 'head' { Put $file $mark.Replace('chosen 1', 'chosen 2') } 'none' { [IO.File]::Delete($file) }
            'lost' { Put $file $mark.Replace($p2, 'p20200101-000000') } 'first' { Put $file $mark.Replace($p2, 'first') } default { Put $file $mark }
        }
        $r = Copy-Case $x; "$($r.State):$(& $is "$($x.Place.Title)\$user\$(& $of 'SARC0001')\v1\0"):$(& $is "$($x.Place.Title)\$user\$(& $of 'SettingsProfileSettings')\v1\0")"
    }
    Test-That (($said -join ' ') -ceq 'copied:first story:common copied:second story:common failed:-:- failed:-:- failed:-:- failed:-:- copied:first story:common') "the playthrough Classic plays, and none where that cannot be told ($($said -join ' '))"
    $c = New-Case 'newplay' @{ XIAOHU_PLAYTHROUGHS = '1' }
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('first story'); [void][IO.Directory]::CreateDirectory("$($c.Real)\playthroughs\$p2\7952987A"); Put "$($c.Real)\playthroughs\chosen.txt" $mark
    $r = Copy-Case $c
    Test-That ($r.State -eq 'none' -and $r.Saves -eq 0) "a playthrough without a save yet is a new game, said as one, and no other one's saves ($($r.State) $($r.Why))"
    $c = New-Case 'cutimport'
    Put-Save "$($c.Real)\.import-apply-12\previous\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('waiting')
    $r = Copy-Case $c
    Test-That ($r.State -eq 'failed' -and $r.Why -match 'import-apply' -and $r.Same) "saves an import was cut off with are not taken for none ($($r.Why))"

    # Who plays.
    $c = New-Case 'locks'
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('x')
    $said = @((Copy-Case $c -Runs $true).State)
    foreach ($f in @('.saves-in-use', 0, [long]::MaxValue), @('.game-7952987A-in-use', 1073741824, 1), @('.game-00000000-in-use', 1073741824, 1)) {
        Put "$($c.Data)\$($f[0])" '1'
        $hold = New-Object IO.FileStream("$($c.Data)\$($f[0])", [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::ReadWrite)
        $hold.Lock($f[1], $f[2])
        # (Not through Copy-Case: a locked file cannot be read for the comparison.)
        $said += (Copy-ClassicSaves $c.Place $c.Game -Running { $false }).State
        $hold.Unlock($f[1], $f[2]); $hold.Dispose()
    }
    $said += (Copy-ClassicSaves $c.Place $c.Game -Running { throw 'nobody can say' }).State
    Put "$($c.Title)\playing" ''
    $hold = New-Object IO.FileStream("$($c.Title)\playing", [IO.FileMode]::Open, [IO.FileAccess]::Write, [IO.FileShare]::None)
    $said += (Copy-Case $c).State; $said += (Copy-Case $c -Again).State
    $hold.Dispose()
    Test-That (($said -join ' ') -ceq 'busy busy busy busy busy busy busy' -and -not [IO.Directory]::Exists("$($c.Title)\saves")) "nothing is copied while either plays, or where that cannot be told ($($said -join ' '))"
    $lock = Lock-ClassicSaves $c.Place { $false }
    $other = New-Object IO.FileStream("$($c.Data)\.game-7952987A-in-use", [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::ReadWrite)
    $kept = try { $other.Lock(1073741824, 1); $other.Unlock(1073741824, 1); $false } catch { $true }
    Unlock-ClassicSaves $lock
    $free = try { $other.Lock(1073741824, 1); $other.Unlock(1073741824, 1); $true } catch { $false }
    $other.Dispose()
    Test-That ($lock.Ok -and $kept -and $free) 'while it copies no Classic can start on these saves, and afterwards one can'
    $r = Copy-Case $c
    Test-That ($r.State -eq 'copied' -and $r.Same) "a file left behind by a game that has ended holds nobody up ($($r.State) $($r.Why))"

    # What a power cut in the middle leaves.
    $c = New-Case 'cut'
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('of Classic')
    Put-Save "$($c.Title).swap-20261228-120000-000\$user\$(& $of 'SARC0001')\v9" 'SARC0001' @('of Native')
    $r = Copy-Case $c
    Test-That ($r.State -eq 'kept' -and (& $is "$($c.To)\$(& $of 'SARC0001')\v9\0") -eq 'of Native') "cut between the two steps: Native's saves are back in their place ($($r.State) $($r.Why))"
    [IO.Directory]::Move($c.Title, "$($c.Title).swap-20261228-130000-000"); Put "$($c.Title)\crashes.log" 'made by a start in between'
    $r = Copy-Case $c
    Test-That ($r.State -eq 'kept' -and (& $is "$($c.To)\$(& $of 'SARC0001')\v9\0") -eq 'of Native') 'also where a start in between has made an empty folder'
    Put "$($c.Title)\seeded-from.txt" 'saves=1'; Put-Save "$($c.Title).swap-20261228-140000-000\$user\$(& $of 'SARC0001')\v5" 'SARC0001' @('older')
    $r = Copy-Case $c
    $asides = @([IO.Directory]::GetDirectories($c.Place.Data, '7952987A.before-*') | Where-Object { (& $is "$_\$user\$(& $of 'SARC0001')\v5\0") -eq 'older' })
    Test-That ($r.State -eq 'kept' -and $asides.Count -eq 1 -and (& $is "$($c.To)\$(& $of 'SARC0001')\v9\0") -eq 'of Native') 'cut after both: the new one stays, the old one lies aside'
    $c = New-Case 'half'
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('x')
    foreach ($n in $PID, 'aaaa', 'bbbb', 'cccc') { Put "$($c.Place.Data)\.seed-native-$n\7952987A\part" 'half' }
    Put "$($c.Place.Data)\.seed-native-aaaa\.owner"; Put "$($c.Place.Data)\.seed-native-bbbb\.owner"
    [IO.Directory]::SetLastWriteTime("$($c.Place.Data)\.seed-native-$PID", (Get-Date).AddHours(-1))
    $hold = New-Object IO.FileStream("$($c.Place.Data)\.seed-native-bbbb\.owner", [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    $r = Copy-Case $c
    $rest = @([IO.Directory]::GetDirectories($c.Place.Data, '.seed*') | ForEach-Object { [IO.Path]::GetFileName($_) } | Sort-Object) -join ' '
    $hold.Dispose()
    Test-That ($r.State -eq 'copied' -and $rest -ceq '.seed-native-bbbb .seed-native-cccc') "half made copies are cleared away, but not one somebody works on, or that is minutes old ($rest $($r.Why))"
    [void](Copy-Case $c)
    $hold = New-Object IO.FileStream("$($c.To)\$(& $of 'SARC0001')\v1\0", [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $r = Copy-Case $c -Again
    $hold.Dispose()
    Test-That ($r.State -eq 'failed' -and (& $is "$($c.To)\$(& $of 'SARC0001')\v1\0") -eq 'x' -and @([IO.Directory]::GetDirectories($c.Place.Data, '*.swap-*')).Count -eq 0) "a folder that cannot be moved stays where it is ($($r.Why))"

    # Links, and folders a sync program looks after.
    $c = New-Case 'links'
    Put-Save "$($c.Dir)\far\$(& $of 'SARC0001')\v1" 'SARC0001' @('by a link'); [void][IO.Directory]::CreateDirectory("$($c.Real)\$user"); Put "$($c.Real)\storage\GA1" 'p'; Put "$($c.Dir)\far\more\x" 'x'
    & $env:ComSpec /c "mklink /J `"$($c.Real)\$user\$(& $of 'SARC0001')`" `"$($c.Dir)\far\$(& $of 'SARC0001')`" & mklink /J `"$($c.Real)\storage\elsewhere`" `"$($c.Dir)\far\more`"" | Out-Null
    $r = Copy-ClassicSaves $c.Place $c.Game -Running { $false }
    Test-That ($r.State -eq 'copied' -and $r.Saves -eq 1 -and (& $is "$($c.To)\$(& $of 'SARC0001')\v1\0") -eq 'by a link' -and -not (Test-LinkFolder "$($c.To)\$(& $of 'SARC0001')") -and $r.StorageLeft -eq 1) "a save Classic has by a link is copied, a link among the photos is counted ($($r.State) $($r.StorageLeft) $($r.Why))"
    [void][IO.Directory]::CreateDirectory("$($c.Dir)\other")
    & $env:ComSpec /c "mklink /J `"$($c.Dir)\toclassic`" `"$($c.Data)`" & mklink /J `"$($c.Dir)\toother`" `"$($c.Dir)\other`" & mklink /J `"$($c.Dir)\toall`" `"$($c.Dir)`"" | Out-Null
    $base = @{ XIAOHU_HOME = "$($c.Dir)\home"; XIAOHU_DATA_DIR = $c.Data; XIAOHU_NATIVE_CACHE_DIR = "$($c.Dir)\cache" }
    $said = foreach ($d in "$($c.Dir)\toclassic", "$($c.Dir)\toclassic\7952987A\in", "$($c.Dir)\toall\classic", "$($c.Dir)\toother") { $m = $base.Clone(); $m.XIAOHU_NATIVE_DATA_DIR = $d; [bool](Get-NativePlace $m $repo).Trouble }
    Test-That (($said -join ' ') -ceq 'True True True False') "a link into Classic's folder is seen through, one to another drive is fine ($($said -join ' '))"
    foreach ($d in 'toclassic', 'toother', 'toall', "classic\7952987A\storage\elsewhere", "classic\7952987A\$user\$(& $of 'SARC0001')") { [IO.Directory]::Delete("$($c.Dir)\$d") }
    # Windows' own cloud folders, without any such program: the folder is made one here and taken back after.
    $c = New-Case 'cloud'
    Put-Save "$($c.Real)\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('in the cloud'); Put "$($c.Real)\storage\GA1" 'photo'
    $cloud = ''
    try {
        if (-not ('XiaohuCloudTest' -as [type])) {
            Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class XiaohuCloudTest {
  [StructLayout(LayoutKind.Sequential)] struct Reg { public uint Size; public IntPtr Name; public IntPtr Version; public IntPtr Root; public uint RootLen; public IntPtr File; public uint FileLen; public Guid Provider; }
  [StructLayout(LayoutKind.Sequential)] struct Pol { public uint Size; public ushort A; public ushort B; public ushort C; public ushort D; public uint E; public uint F; public uint G; }
  [DllImport("cldapi.dll", CharSet=CharSet.Unicode)] static extern int CfRegisterSyncRoot(string path, ref Reg r, ref Pol p, uint flags);
  [DllImport("cldapi.dll", CharSet=CharSet.Unicode)] public static extern int CfUnregisterSyncRoot(string path);
  [DllImport("cldapi.dll")] static extern int CfConvertToPlaceholder(SafeFileHandle h, IntPtr id, uint len, uint flags, IntPtr usn, IntPtr ov);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern SafeFileHandle CreateFileW(string n, uint a, uint s, IntPtr sec, uint d, uint f, IntPtr t);
  public static int Register(string path) {
    var r = new Reg(); r.Size = (uint)Marshal.SizeOf(typeof(Reg)); r.Name = Marshal.StringToHGlobalUni("Made up"); r.Version = Marshal.StringToHGlobalUni("1"); r.Provider = Guid.NewGuid();
    var p = new Pol(); p.Size = (uint)Marshal.SizeOf(typeof(Pol)); p.A = 2; p.C = 3;
    return CfRegisterSyncRoot(path, ref r, ref p, 0); }
  public static int Convert(string path) { using (var h = CreateFileW(path, 0xC0000000, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero)) { return h.IsInvalid ? Marshal.GetLastWin32Error() : CfConvertToPlaceholder(h, IntPtr.Zero, 0, 1, IntPtr.Zero, IntPtr.Zero); } }
}
'@
        }
        if ([XiaohuCloudTest]::Register($c.Dir) -eq 0) { $cloud = $c.Dir }
    } catch { }
    if (-not $cloud) { Write-Host '     (Windows made no cloud folder here: that case is left out)' }
    else {
        try {
            [void][IO.Directory]::CreateDirectory($c.Place.Data)
            foreach ($p in @([IO.Directory]::GetFileSystemEntries($c.Dir, '*', 'AllDirectories') | Sort-Object Length -Descending)) { [void][XiaohuCloudTest]::Convert($p) }
            $marked = ([IO.File]::GetAttributes("$($c.Real)\$user\$(& $of 'SARC0001')\v1\0") -band [IO.FileAttributes]::ReparsePoint) -and ([IO.File]::GetAttributes("$($c.Real)\$user") -band [IO.FileAttributes]::ReparsePoint)
            $again = Get-NativePlace @{ XIAOHU_HOME = "$($c.Dir)\home"; XIAOHU_DATA_DIR = $c.Data; XIAOHU_NATIVE_DATA_DIR = $c.Place.Data; XIAOHU_NATIVE_CACHE_DIR = "$($c.Dir)\cache" } $repo
            $r = Copy-Case $c
            Test-That ($marked -and -not $again.Trouble -and $r.State -eq 'copied' -and $r.Saves -eq 1 -and $r.StorageLeft -eq 0 -and (& $is "$($c.To)\$(& $of 'SARC0001')\v1\0") -eq 'in the cloud' -and (& $is "$($c.Title)\storage\GA1") -eq 'photo') "folders a sync program looks after are read, and Native may lie in one ($([bool]$marked) $($again.Trouble) $($r.State) $($r.Saves) $($r.Why))"
        } finally { [void][XiaohuCloudTest]::CfUnregisterSyncRoot($cloud) }
    }
    # For the tests below: Classic's folder of the usual home.
    $classic = "$appHome\data\7952987A"
    Put-Save "$classic\$user\$(& $of 'SARC0001')\v1" 'SARC0001' @('usual')
    [void](Copy-ClassicSaves $place '' -Running { $false })

    # ---- The settings it is told of ----
    Test-That ((Read-NativeTable $repo).Count -eq 0 -and -not (Get-NativeRowNote @{} 'anything' 'on').Why) 'without the table nothing is said of any row'
    Put "$repo\scripts\classic-settings.txt" ("# row | how | names | places | values | unset`nupscaler | part | a | set upscaler | off,0;dlss,1;fsr,2;xess,3=- |`nresolution | same | a | set resolution | 3840x2160,4k;1920x1080 |`nframe_rate | mapped | a | set frame_rate | uncapped,off=unlimited;10..999 |`n" +
        "weather | mapped | a | set weather + var X | game,off;story=game + game=0;story=1 |`nbind_a | part | a | pad bind_a | none;pad:*;key:*=- |`nhdr | same | a | set hdr | @switch |`nview_menu | always | a | | |`nconsole_pace | classic | a | | |`nradeon_fast | needless | a | | |`nlauncher_mode | launcher | a | | |`n")
    $table = Read-NativeTable $repo
    $n = { param($row, $v) $r = Get-NativeRowNote $table $row $v '' 'en'; "$(if ($r.Dim) { 'dim' })$(if ($r.Why) { '!' })" }
    $said = @(foreach ($c in @('upscaler', 'fsr'), @('upscaler', 'xess'), @('upscaler', 'default'), @('resolution', '4K'), @('resolution', '3840x1080'), @('frame_rate', '90'), @('frame_rate', '5'), @('frame_rate', 'uncapped'), @('weather', 'story'), @('bind_a', 'pad:b'), @('bind_a', 'key:space'), @('hdr', 'on'),
            @('view_menu', 'on'), @('console_pace', 'on'), @('radeon_fast', 'on'), @('launcher_mode', '3'), @('unheard_of', 'on')) { "[$(& $n $c[0] $c[1])]" }) -join ''
    Test-That ($table.Count -eq 10 -and $said -ceq '[][!][][][!][][!][][][][!][][dim!][dim!][dim!][][dim!]') "each row has its note: a missing choice is named, a missing row is dimmed ($said)"
    Test-That ((Get-NativeRowNote $table 'upscaler' 'xess' 'XeSS' 'en').Why -match 'XeSS' -and (Get-NativeRowNote $table 'view_menu' 'on' '' 'en').Why -ceq $NativeEnglish.row_always) 'the choice stands in the note by its name'
    $real = Join-Path $tree 'native\shared\classic-settings.txt'
    if ([IO.File]::Exists($real)) {
        $every = Read-NativeTable $tree
        Test-That ($every.Count -gt 200 -and @($every.Values | Where-Object { $_.How -notin 'same', 'mapped', 'part', 'always', 'classic', 'needless', 'launcher' }).Count -eq 0 -and -not (Test-NativeWord $every.upscaler.Values 'xess') -and (Test-NativeWord $every.upscaler_mode.Values 'ultra quality')) "the table of this tree can be read ($($every.Count) rows)"
    }
    Test-That ((Get-NativePlayLine '3' 'medium') -ceq 'console=series-s;resolution=1920x1080;upscaler_mode=balanced;frame_generation=2x' -and (Get-NativePlayLine '6' 'high') -ceq 'console=series-x;resolution=2560x1440;upscaler_mode=ultra quality;frame_generation=2x;frame_rate=uncapped' -and (Get-NativePlayLine '16') -ceq 'console=series-s;resolution=1920x1080;upscaler_mode=balanced;frame_generation=off;ray_tracing=off;launcher_ram16_profile=1') 'the mode of the Play page in Classic''s own words'

    # ---- Its program: a stand-in ----
    $code = 'using System;using System.IO;using System.Threading;class P{static int Main(string[] a){var e=(Func<string,string>)(n=>Environment.GetEnvironmentVariable(n)??"");string how=e("XIAOHU_NATIVE_TEST");Console.OutputEncoding=new System.Text.UTF8Encoding(false);' +
        'if(a[0]=="config"){if(how=="hangs")Thread.Sleep(60000);Console.WriteLine("language    : en (English)");Console.WriteLine("cache_dir   : "+e("XIAOHU_NATIVE_CACHE_DIR"));Console.WriteLine("data_dir    : "+(how=="other"?"C:\\elsewhere":e("XIAOHU_NATIVE_DATA_DIR")));return 0;}' +
        'if(a[0]=="setup"){var all="";foreach(System.Collections.DictionaryEntry d in Environment.GetEnvironmentVariables())all+=d.Key+"="+d.Value+"\n";File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"saw.txt"),string.Join("|",a)+"\n"+all);' +
        'if(how=="old"){Console.Error.WriteLine("error: unrecognized subcommand \u0027setup\u0027");return 2;}Console.WriteLine("step 1 2 shaders.programs 0 0");Console.WriteLine("step 1 2 shaders.programs 50 200");if(how=="slow")Thread.Sleep(60000);' +
        'if(how=="chatty"){Console.WriteLine("step 2 2 preload.step.build 1 10");var stop=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"native","preparing.stop");for(int i=0;i<200&&!File.Exists(stop);i++)Thread.Sleep(50);' +
        'for(int i=0;i<2000;i++)Console.WriteLine("left out: a pipeline of no use, number "+i);File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"cleared.txt"),"");return 0;}' +
        'if(how=="fails"){Console.WriteLine("failed: the disk is full");return 1;}Console.WriteLine("step 2 2 preload.step.build 9 10 3 4");Console.WriteLine("steps done");return 0;}' +
        'Console.WriteLine("failed: this card has no mesh shaders (its log: C:\\a b\\n.log)");return 1;}}'
    [IO.File]::Delete($exe)
    # (PowerShell 7 makes no programs; Windows' own does.)
    $src = Join-Path $root 'standin.cs'; Put $src $code
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    & "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "Add-Type -TypeDefinition ([IO.File]::ReadAllText('$src')) -OutputAssembly '$exe' -OutputType ConsoleApplication" 2>&1 | Out-Host
    $ErrorActionPreference = $old
    if (-not [IO.File]::Exists($exe)) { Test-That $false 'the stand-in program could be made' }
    else {
        $env:XIAOHU_FLIP_COVER = '0'; $env:VICTORY_DLSS = '1'; $env:GTA6_RENDER_SCALE = '0.75'; $env:XIAOHU_DATA_DIR = "$appHome\data"
        $menuOf = { param($how) @{ XIAOHU_NATIVE_TEST = $how; XIAOHU_WEAK_CPU = '1' } }
        $start = { param($what, $how) New-NativeStart $exe (Get-NativeArguments $what 'D:\My Game\game_scarlett_master.exe') $place 'D:\My Game' @{ XIAOHU_NATIVE_CLASSIC_PLAY = 'console=series-s' } $repo (& $menuOf $how) }
        Test-That ((Get-NativeAnswerTrouble (& $start 'config' '') $place) -eq '') 'it names our folders: it may start'
        Test-That ((Get-NativeAnswerTrouble (& $start 'config' 'other') $place)) 'it names other folders for its saves: it is not started'
        $clock = [Diagnostics.Stopwatch]::StartNew()
        Test-That ((Get-NativeAnswerTrouble (& $start 'config' 'hangs') $place 2) -and $clock.Elapsed.TotalSeconds -lt 15) 'it does not answer: it is ended and not started'
        # The setup, read as the window reads it.
        $setup = {
            param($how, [bool]$Stop)
            $p = [Diagnostics.Process]::Start((& $start 'setup' $how)); $reads = Start-ProcessLineReads $p
            $q = New-Object System.Collections.Queue; $st = New-NativeProgress; $clock = [Diagnostics.Stopwatch]::StartNew(); $stopped = $false
            while (-not $p.HasExited -and $clock.Elapsed.TotalSeconds -lt 20) {
                [void](Read-ProcessLines $p $reads $q); while ($q.Count) { Add-NativeLine $st $q.Dequeue() }
                if ($Stop -and $st.Percent -ge 25 -and -not $stopped) { $stopped = $true; Stop-NativeTree $p }
                Start-Sleep -Milliseconds 50
            }
            [void](Read-ProcessLines $p $reads $q -ToEnd); while ($q.Count) { Add-NativeLine $st $q.Dequeue() }
            $end = Resolve-NativeSetupEnd $p.ExitCode $st $stopped; $p.Dispose()
            return @{ State = $st; End = $end; Seconds = $clock.Elapsed.TotalSeconds }
        }
        $r = & $setup '' $false
        $saw = [IO.File]::ReadAllText("$(Split-Path $exe -Parent)\saw.txt")
        Test-That ($r.End.Action -eq 'go' -and $r.State.Done -and $r.State.Percent -eq 100) 'a setup that comes to its end starts the game'
        Test-That ($saw.StartsWith("setup|D:\My Game\game_scarlett_master.exe`n") -and $saw -match "(?m)^XIAOHU_NATIVE_DATA_DIR=$([regex]::Escape($place.Data))$" -and $saw -match "(?m)^XIAOHU_NATIVE_CACHE_DIR=$([regex]::Escape($place.Cache))$" -and $saw -match "(?m)^XIAOHU_NATIVE_HOME=$([regex]::Escape($place.Data))$" -and $saw -match '(?m)^XIAOHU_NATIVE_CLASSIC_PLAY=console=series-s$' -and $saw -match "(?m)^XIAOHU_NATIVE_CLASSIC_INI=$([regex]::Escape("$classic\settings.ini"))$" -and $saw -match "(?m)^XIAOHU_NATIVE_CLASSIC_LINES=$([regex]::Escape("$repo\victory-settings.txt"))$" -and $saw -notmatch '(?m)^XIAOHU_NATIVE_(?:FRAME_RATE|LANGUAGE|ADAPTER|CONSOLE)=' -and $saw -match '(?m)^XIAOHU_NATIVE_GAME_DIR=D:\\My Game$') 'it is given its folders, the game, and where the settings are'
        Test-That ($saw -match "(?m)^XIAOHU_DATA_DIR=$([regex]::Escape($place.ClassicData))$" -and $saw -match "(?m)^XIAOHU_HOME=$([regex]::Escape($appHome))$") 'it is told which folders are Classic''s, to keep out of them'
        Test-That ($saw -notmatch '(?m)^(?:VICTORY_|GTA6_|XIAOHU_FLIP_COVER|XIAOHU_WEAK_CPU)') 'and none of Classic''s switches'
        Test-That ($saw -match "(?m)^XIAOHU_NATIVE_LISTS=$([regex]::Escape((Join-Path $place.ClassicCache 'pipelines')))$") 'without a list in the package it is told of Classic''s alone, as before'
        # The lists of pipelines: Classic's, the package's, both; read back as the program does it (a ; splits, but not inside quotes).
        $apart = { param($t) $l = @(); $now = ''; $in = $false; foreach ($ch in $t.ToCharArray()) { if ($ch -eq '"') { $in = -not $in } elseif ($ch -eq ';' -and -not $in) { $l += $now; $now = '' } else { $now += $ch } }; $l += $now; $l -join ' | ' }
        foreach ($name in 'plain one', 'a;b') {
            $pk = Join-Path $root "lists\$name"; $cc = Join-Path $root "lists\$name cache"; $at = @{ ClassicCache = $cc }
            [void][IO.Directory]::CreateDirectory("$pk\native"); $none = Get-NativeLists $at $pk
            Put "$cc\pipelines\created-pipelines.bin"; $one = Get-NativeLists $at $pk
            Put "$pk\native\lists\created-pipelines.bin"; $both = Get-NativeLists $at $pk
            $new = Get-NativeLists @{ ClassicCache = (Join-Path $root 'lists\nobody') } $pk; $no = Get-NativeLists @{ ClassicCache = '' } $pk
            Test-That ($none -ceq "$cc\pipelines" -and $one -ceq "$cc\pipelines" -and (& $apart $both) -ceq "$cc\pipelines | $pk\native\lists" -and $new -ceq "$pk\native\lists" -and $no -ceq "$pk\native\lists" -and (Get-NativeLists $at '') -ceq "$cc\pipelines") "the package's list comes behind Classic's, and alone for a new player ($name)"
        }
        Put "$repo\native\lists\created-pipelines.bin"
        $saw2 = "$((& $start 'setup' '').EnvironmentVariables['XIAOHU_NATIVE_LISTS'])"; [IO.File]::Delete("$repo\native\lists\created-pipelines.bin")
        Test-That ($saw2.EndsWith("$repo\native\lists")) "and the setup is started with it ($saw2)"
        $r = & $setup 'fails' $false
        Test-That ($r.End.Action -eq 'failed' -and $r.End.Why -eq 'the disk is full') "a setup that fails says why ($($r.End.Why))"
        $r = & $setup 'slow' $true
        Test-That ($r.End.Action -eq 'stopped' -and $r.Seconds -lt 15) 'Stop ends it at once, and that is no fault'
        # The window is gone: it says more than a pipe holds before it can clear away.
        [void][IO.Directory]::CreateDirectory("$(Split-Path $exe -Parent)\native")
        $nat = @{ Exe = $exe; State = (New-NativeProgress); Proc = [Diagnostics.Process]::Start((& $start 'setup' 'chatty')); Lines = (New-Object 'System.Collections.Concurrent.ConcurrentQueue[string]') }
        $nat.Reads = Start-ProcessLineReads $nat.Proc; $line = ''
        for ($i = 0; $i -lt 100 -and $nat.State.Label -notmatch 'build'; $i++) { [void](Read-ProcessLines $nat.Proc $nat.Reads $nat.Lines); while ($nat.Lines.TryDequeue([ref]$line)) { Add-NativeLine $nat.State $line }; Start-Sleep -Milliseconds 50 }
        $clock = [Diagnostics.Stopwatch]::StartNew(); Stop-NativeSetup $nat 12
        Test-That ($nat.State.Label -match 'build' -and [IO.File]::Exists("$(Split-Path $exe -Parent)\cleared.txt") -and $nat.Proc.HasExited -and $clock.Elapsed.TotalSeconds -lt 11) "a setup whose window has gone can still clear away ($([int]$clock.Elapsed.TotalSeconds) s)"
        $nat.Proc.Dispose(); [IO.File]::Delete("$(Split-Path $exe -Parent)\native\preparing.stop")
        $r = & $setup 'old' $false
        Test-That ($r.End.Action -eq 'go') 'a program without that command is started and prepares by itself'
        & $clear
        $p = [Diagnostics.Process]::Start((& $start 'run' '')); $reads = Start-ProcessLineReads $p; $q = New-Object System.Collections.Queue; $st = New-NativeProgress
        [void]$p.WaitForExit(10000); [void](Read-ProcessLines $p $reads $q -ToEnd); while ($q.Count) { Add-NativeLine $st $q.Dequeue() }
        Test-That ($p.ExitCode -eq 1 -and (Split-NativeWhy $st).Why -ceq 'this card has no mesh shaders' -and (Split-NativeWhy $st).Log -ceq 'C:\a b\n.log') "a start that fails: its reason and its log ($((Split-NativeWhy $st).Why))"
        $p.Dispose()
        $env:XIAOHU_NATIVE_TEST = 'hangs'
        $p = [Diagnostics.Process]::Start((New-NativeStart $exe 'config' $place ''))
        $mine = @(); for ($i = 0; $i -lt 40 -and -not $mine.Count; $i++) { Start-Sleep -Milliseconds 100; $mine = @(Get-NativeProcesses $exe) }
        Test-That ($mine.Count -eq 1 -and $mine[0].Id -eq $p.Id -and $mine[0].Starter -and -not (Test-NativeGameRunning $mine)) 'its programs are found by their folder; the one that starts the game is not the game'
        Stop-NativeTree $p; [void]$p.WaitForExit(5000)
        Test-That ($p.HasExited) 'a program we started is ended by its number'
        $p.Dispose()
    }
    & $clear

    # ---- Progress in words ----
    $st = New-NativeProgress; $t0 = [datetime]'2026-12-28T12:00:00'
    foreach ($l in @('step 1 2 shaders.programs 0 0', 0), @('step 1 2 shaders.programs 0 1000', 1), @('noise', 5), @('step 1 2 shaders.programs 100 1000', 61), @('step 1 2 shaders.programs 90 1000', 61)) { Add-NativeLine $st $l[0] $t0.AddSeconds($l[1]) }
    $t = Get-NativeProgressText $st 'en'
    Test-That ($t.What -ceq $NativeEnglish.step_programs -and $t.How -ceq '10 % of step 1 of 2, about 10 min left' -and $t.About -ceq $NativeEnglish.prepare_about) "how far it is, and how long still ($($t.How))"
    Add-NativeLine $st 'step 2 2 preload.step.build 0 10 0 99' $t0.AddSeconds(700)
    $t = Get-NativeProgressText $st 'en'
    Test-That ($t.What -ceq $NativeEnglish.step_pipelines -and $t.How -ceq '0 % of step 2 of 2') "the next step begins at nought ($($t.How))"
    Test-That ($null -eq (ConvertFrom-NativeLine 'step one of many') -and $null -eq (ConvertFrom-NativeLine '')) 'other words are no progress'
    # A hanging pipeline freezes ETA and tells the player what is going on, then clears once progress moves again.
    $st = New-NativeProgress
    Add-NativeLine $st 'step 1 1 preload.step.build 0 1000' $t0
    Add-NativeLine $st 'step 1 1 preload.step.build 100 1000' $t0.AddSeconds(60)
    $t1 = Get-NativeProgressText $st 'en'
    Add-NativeLine $st 'step 1 1 preload.step.build 100 1000' $t0.AddSeconds(120)
    $t2 = Get-NativeProgressText $st 'en'
    $hangLine = 'native         a pipeline takes this driver too long (10 of 100 are made): it is made alone or left out, and the others go on'
    Add-NativeLine $st $hangLine $t0.AddSeconds(360)
    $t3 = Get-NativeProgressText $st 'en'
    Add-NativeLine $st 'step 1 1 preload.step.build 120 1000' $t0.AddSeconds(380)
    $t4 = Get-NativeProgressText $st 'en'
    Test-That ($t1.How -ceq '10 % of step 1 of 1, about 9 min left' -and $t2.How -ceq '10 % of step 1 of 1' -and $t2.About -ceq $NativeTestEnglish.step_waiting -and $t3.About -ceq $NativeTestEnglish.step_waiting -and $t3.How -ceq '10 % of step 1 of 1' -and $t4.About -ceq $NativeEnglish.prepare_about) "a hanging pipeline is shown in words and stops the ETA from climbing ($($t2.How); $($t3.About))"
    Add-NativeLine $st 'native         the program that makes the pipelines crashed (exit code: 0xc0000005) when it had made 5 of 9; it goes on' $t0.AddSeconds(390)
    $t5 = Get-NativeProgressText $st 'en'
    Test-That ($t5.About -ceq $NativeTestEnglish.step_restarted -and $t5.About -notmatch '0x') 'a crash of the compiler is told in plain words'
    # Half a minute without a step says nothing.
    $st = New-NativeProgress; foreach ($s in @(0, 0), @(100, 60), @(100, 90)) { Add-NativeLine $st "step 1 1 preload.step.build $($s[0]) 1000" $t0.AddSeconds($s[1]) }
    Test-That (-not $st.Stalled -and (Get-NativeProgressText $st 'en').How -like '*about 9 min left') 'half a minute without a step is nothing to tell'
    Test-That (-not (Test-NativeCanSkipPrepare $exe $place)) 'cannot offer play-without-pipelines before pack and game program exist'

    # ---- Room on the disk ----
    $d = Get-DriveRootFromPath $repo
    $s = Get-NativeSetup $exe $place @{ $d = 50000 }
    Test-That (-not $s.Pack -and -not $s.Pipelines -and $s.NeedMB -eq 10240 -and -not $s.Short) "the first setup asks for both parts together ($($s.NeedMB) MB)"
    $s = Get-NativeSetup $exe $place @{ $d = 9000 }
    Test-That ($s.Short.Drive -eq $d -and $s.Short.NeedMB -eq 10240 -and $s.Short.FreeMB -eq 9000) 'too little room is seen before anything begins'
    Put "$(Split-Path $exe -Parent)\native\render.pack"
    $bare = (Get-NativeSetup $exe $place @{ $d = 50000 }).Pack
    Put "$(Split-Path $exe -Parent)\native\render.pack.by-hand" ''; $hand = (Get-NativeSetup $exe $place @{ $d = 50000 }).Pack
    [IO.File]::Delete("$(Split-Path $exe -Parent)\native\render.pack.by-hand"); Put "$(Split-Path $exe -Parent)\native\render.pack.from"
    Test-That (-not $bare -and $hand -and (Get-NativeSetup $exe $place @{ $d = 50000 }).Pack) 'a pack counts only with the note of what it was made from'
    Put "$($place.Cache)\pipelines\pc\pipelines.list"
    $cut = Get-NativeSetup $exe $place @{ $d = 10 }
    Put "$(Split-Path $exe -Parent)\native\prepared.txt"; Put "$($place.Cache)\pipelines\pc\pipelines.list" ('x' * 64); Put "$($place.Cache)\pipelines\pc\pipelines.bin" ('x' * 64)
    $empty = Get-NativeSetup $exe $place @{ $d = 10 }
    Put "$(Split-Path $exe -Parent)\native\$NativeGameProgram" 'MZ'
    $canSkipEmpty = Test-NativeCanSkipPrepare $exe $place
    Test-That (-not $cut.Pipelines -and $cut.NeedMB -eq 7168 -and $cut.DriverMB -eq 5120 -and -not $empty.Pipelines) 'pipelines broken off in the middle, or emptied, count as missing'
    foreach ($f in 'list', 'bin') { Put "$($place.Cache)\pipelines\pc\pipelines.$f" ('x' * 65) }
    $s = Get-NativeSetup $exe $place @{ $d = 10 }
    Test-That ($s.Pipelines -and $s.NeedMB -eq 0 -and $s.DriverMB -eq 1024 -and $canSkipEmpty -and -not (Test-NativeCanSkipPrepare $exe $place)) 'made once, it asks for nothing more, and the skip choice is only for missing pipelines'
    [IO.File]::Delete("$(Split-Path $exe -Parent)\native\$NativeGameProgram")
    # The note that all is made, after another driver or another build of Xiaohu.
    $in = "$(Split-Path $exe -Parent)\native"; $before = 'NVIDIA GeForce RTX 4070 32.0.16.2147'; $after = 'NVIDIA GeForce RTX 4070 32.0.16.3000'
    $ready = { param($card = '') $q = Get-NativeSetup $exe $place @{ $d = 50000 } $card; "$([int]$q.Pipelines)/$($q.NeedMB)/$($q.DriverMB)" }
    Put "$in\xiaohu_native.dll" 'one'; Put "$in\prepared.txt" 'aa 10 70 70'
    $said = @((& $ready), [IO.File]::Exists("$in\prepared.seen"), (& $ready $before), (& $ready $before), (& $ready)) -join ' '
    Test-That ($said -ceq '1/0/1024 False 1/0/1024 1/0/1024 1/0/1024') "a note nobody has looked at yet is believed ($said)"
    $said = @((& $ready $after), (& $ready $after), (& $ready $before), (& $ready $after)) -join ' '
    Test-That ($said -ceq '0/7168/5120 0/7168/5120 1/0/1024 0/7168/5120') "after another driver there is room to ask for, until it is made again ($said)"
    Put "$in\prepared.txt" 'bb 10 70 70'
    $said = @((& $ready), (& $ready $after), (& $ready $before)) -join ' '
    Test-That ($said -ceq '1/0/1024 1/0/1024 0/7168/5120') "made again, it is of the new driver ($said)"
    [void](& $ready $after); Put "$in\xiaohu_native.dll" 'another'
    $said = @((& $ready), (& $ready $after)) -join ' '; Put "$in\prepared.txt" 'cc 10 70 70'; $said += " $(& $ready) $(& $ready $after)"
    Test-That ($said -ceq '0/7168/5120 0/7168/5120 1/0/1024 1/0/1024') "so with another build, for the page too ($said)"
    # The first setup of all, and the driver changed before the second start.
    [IO.File]::Delete("$in\prepared.seen"); [IO.File]::Delete("$in\prepared.txt")
    $said = "$(& $ready $before)"; Put "$in\prepared.txt" 'dd 10 70 70'; $said += " $(& $ready $after)"
    Test-That ($said -ceq '0/7168/5120 0/7168/5120') "a new driver right after the first setup is seen as well ($said)"
    $pcNow = @{ Cards = @(@{ Name = 'NVIDIA GeForce RTX 4070'; MB = [int64]12000; Driver = '32.0.16.2147' }); Named = ''; CommitNowMB = [int64]0; PageDrives = @() }
    $q = Get-NativeRoom $exe $place $pcNow @{ $d = 50000 } $root
    $pcNow.Cards[0].Driver = '32.0.16.3000'; $q2 = Get-NativeRoom $exe $place $pcNow @{ $d = 8000 } $root
    Test-That (-not $q.Short -and $q.Setup.Pipelines -and -not $q2.Setup.Pipelines -and $q2.Short.NeedMB -eq 12288) "the look before a start asks with the card's driver ($($q2.Short.NeedMB) MB)"
    Put "$in\prepared.seen" "junk"; $said = & $ready $before
    Test-That ($said -ceq '1/0/1024') "a broken look is no reason to make anything again ($said)"
    [IO.File]::Delete("$in\prepared.seen")
    Put "$(Split-Path $exe -Parent)\native\render.pack.damaged"
    Test-That (-not (Get-NativeSetup $exe $place @{ $d = 10 }).Pack) 'a pack that came to harm counts as missing'

    # ---- Watching a start ----
    $see = { param([hashtable]$h) $r = Resolve-NativeWatchStep @h; "$($r.Action)$(if ($r.Stable) { '+' })" }
    $said = @((& $see @{ StarterAlive = $true; SinceStart = 30 }), (& $see @{ StarterCode = 1; SinceStart = 3 }), (& $see @{ GameAny = $true; SinceStart = 40 }), (& $see @{ GameAny = $true; SinceStart = 200 }), (& $see @{ Idle = 9; SinceStart = 20 }),
        (& $see @{ GameWindow = $true; WithWindow = 5; CloseWhilePlaying = $true }), (& $see @{ GameWindow = $true; WithWindow = 61; CloseWhilePlaying = $true }), (& $see @{ GameWindow = $true; WithWindow = 61; CloseWhilePlaying = $true; StarterAlive = $true }), (& $see @{ GameWindow = $true; WithWindow = 61 })) -join ' '
    Test-That ($said -ceq 'starting failed starting failed failed running close+ running+ running+') "a start is watched until it is a good one ($said)"
    $said = @((& $see @{ Seen = $true; Reason = 'the card is gone'; Idle = 1 }), (& $see @{ Seen = $true; Idle = 3 }), (& $see @{ Seen = $true; Idle = 30 }), (& $see @{ Seen = $true; Stable = $true; Reason = 'late'; Idle = 30 }), (& $see @{ Seen = $true; Stable = $true; Idle = 3; GameAny = $true })) -join ' '
    Test-That ($said -ceq 'failed grace ended ended+ grace+') "an end soon after the start with a reason is a failed start, any other end is none ($said)"

    $said = @((& $see @{ GameAny = $true; SinceStart = 600; LogQuiet = 20 }), (& $see @{ GameAny = $true; SinceStart = 600; CpuQuiet = 5 }), (& $see @{ GameAny = $true; SinceStart = 1300; CpuQuiet = 5 }), (& $see @{ GameAny = $true; SinceStart = 600; LogQuiet = 130; CpuQuiet = 70 })) -join ' '
    Test-That ($said -ceq 'starting starting failed failed') "while it works it is waited for ($said)"
    $t0 = [datetime]'2026-12-28T12:00:00'
    $a = Add-NativeAwake 10 $t0 $t0.AddSeconds(0.5); $b = Add-NativeAwake 10 $t0 $t0.AddHours(8); $c = Add-NativeAwake 10 $t0 $t0.AddHours(-1)
    Test-That ($a -eq 10.5 -and $b -eq 15 -and $c -eq 10) "a night asleep is no slow start ($a $b $c)"

    # ---- What this PC can run: the decision alone, from facts made up here ----
    $card = { param($name, $mb = 8151, $driver = '32.0.16.2147') @{ Name = $name; MB = [int64]$mb; Driver = $driver } }
    $pcOf = {
        param([hashtable]$with = @{})
        $o = @{ Missing = @(); Build = 26100; Avx2 = 'ok'; Cards = @((& $card 'NVIDIA GeForce RTX 4070' 12000)); Named = ''; AnyCard = $false; VcMissing = @(); Game = 'ok'; Files = @{ State = 'ok'; Name = '' }; Slow = @(); Refused = ''; SmartApp = $false
            RamMB = [int64]32000; CommitMB = [int64]64000; CommitNowMB = [int64]40000; PageDrives = @('C:\'); Hags = 'on'; OnBattery = $false; Dlss = $true; Fsr = $true; Microcode = '' }
        foreach ($k in $with.Keys) { $o[$k] = $with[$k] }
        $o
    }
    $wide = @{ Short = $null; Tight = $null }
    $judge = { param([hashtable]$with, $room = $wide) $r = Test-NativePc (& $pcOf $with) $room 'en'; "$($r.Stop)|$(@($r.Ask | ForEach-Object { $_.Id }) -join ',')" }
    $begins = { param($key) ($NativeEnglish[$key] -split '\{\d\}' | Sort-Object Length -Descending)[0] }
    Test-That ((& $judge @{}) -ceq '|') "a PC that has everything is asked nothing ($(& $judge @{}))"
    foreach ($case in @(
            @('pc_files', @{ Missing = @('xiaohu_native.dll') }), @('pc_windows', @{ Build = 18363 }),
            @('pc_no_nvidia', @{ Cards = @((& $card 'AMD Radeon RX 6700 XT' 12272)) }), @('pc_no_nvidia', @{ Cards = @((& $card 'Intel(R) Arc(TM) A770 Graphics' 16000)) }),
            @('pc_other_card', @{ Cards = @((& $card 'NVIDIA GeForce RTX 4070' 12000), (& $card 'AMD Radeon RX 6700 XT' 12272)); Named = 'Radeon' }),
            @('pc_old_card', @{ Cards = @((& $card 'NVIDIA GeForce GTX 1080 Ti' 11264)) }), @('pc_old_card', @{ Cards = @((& $card 'NVIDIA GeForce MX350' 2048)) }), @('pc_old_card', @{ Cards = @((& $card 'NVIDIA TITAN Xp' 12288)) }),
            @('pc_small_card', @{ Cards = @((& $card 'NVIDIA GeForce GTX 1650' 3937)) }), @('pc_small_card', @{ Cards = @((& $card 'NVIDIA GeForce RTX 3050' 3964)) }),
            @('pc_driver', @{ Cards = @((& $card 'NVIDIA GeForce RTX 3060' 12000 '31.0.15.2824')) }), @('pc_vc', @{ VcMissing = @('MSVCP140.dll') }),
            @('pc_cloud', @{ Files = @{ State = 'cloud'; Name = 'levels.rpf' } }), @('pc_incomplete', @{ Files = @{ State = 'incomplete'; Name = 'shaders.rpf' } }),
            @('pc_version', @{ Game = 'other' }), @('pc_refused', @{ Refused = 'C:\Program Files\Xiaohu' }))) {
        $got = & $judge $case[1]
        Test-That ($got.Contains((& $begins $case[0])) -and $got -notmatch '\{\d\}' -and $got.EndsWith('|')) "$($case[0]) stops the start ($($got.Substring(0, [Math]::Min(90, $got.Length))))"
    }
    Test-That ((& $judge @{ Avx2 = 'no' }) -match 'AVX2') 'a processor without AVX2 stops the start'
    Test-That ((& $judge @{} @{ Short = @{ Drive = 'C:'; NeedMB = 5120; FreeMB = 1024 }; Tight = $null }).StartsWith('Not enough free disk space on C: 5 GB')) "a full drive stops the start ($(& $judge @{} @{ Short = @{ Drive = 'C:'; NeedMB = 5120; FreeMB = 1024 }; Tight = $null }))"
    $ok = @('NVIDIA GeForce GTX 1660 SUPER', 'NVIDIA GeForce RTX 2060', 'NVIDIA GeForce RTX 5060 Laptop GPU', 'NVIDIA TITAN RTX', 'NVIDIA RTX A2000', 'NVIDIA GeForce RTX 9999' | Where-Object { (& $judge @{ Cards = @((& $card $_ 5991)) }) -cne '|' })
    Test-That ($ok.Count -eq 0) "every GTX 16 and RTX with 6 GB may start, and one nobody knows yet ($($ok -join ', '))"
    Test-That ((& $judge @{ Cards = @((& $card 'AMD Radeon RX 6700 XT' 12272)); AnyCard = $true }) -ceq '|' -and (& $judge @{ Cards = @(); Avx2 = ''; Build = 0; Game = '' }) -ceq '|') 'what could not be read stops nobody, nor does the switch for any card'
    # ---- A Radeon, with the switch for any card ----
    # Made-up PCs in both orders: what is chosen, and the name Native gets of it, which its own order cannot change.
    $rx = & $card 'AMD Radeon RX 7800 XT' 16368; $rx66 = & $card 'AMD Radeon RX 6600' 8176; $amdSmall = & $card 'AMD Radeon(TM) Graphics' 512; $amdLarge = & $card 'AMD Radeon 780M Graphics' 16384
    $rtx = & $card 'NVIDIA GeForce RTX 4070' 12282; $uhd = & $card 'Intel(R) UHD Graphics 770' 128
    $both = {
        param($of, $any, $named = '')
        (@(foreach ($cards in $of, @($of[($of.Count - 1)..0])) { $p = & $pcOf @{ Cards = @($cards); AnyCard = $any; Named = $named }; $c = Select-NativeCard $p; "$($c.Name)=$(Get-NativeCardToName $p $c)" }) | Select-Object -Unique) -join ' or '
    }
    $said = @((& $both @($rx, $amdSmall) $true), (& $both @($rx66, $amdLarge) $true), (& $both @($rtx, $amdSmall) $true), (& $both @($rx, $uhd) $true), (& $both @($rx, $rtx) $true), (& $both @($rx, $rtx) $false)) -join '; '
    Test-That ($said -ceq ('{0}={0}; {1}={1}; {2}={2}; {0}={0}; {0}={0}; {2}={2}' -f $rx.Name, $rx66.Name, $rtx.Name)) "a card of its own before one in the processor, then the larger; and Native is told which ($said)"
    $said = @((& $both @($rx, $rtx) $true '#2'), (& $both @($rx, $rtx) $true '4070'), (& $both @(, $rx) $true)) -join '; '
    Test-That ($said -ceq ('{0}={0}; {1}=; {0}=' -f $rx.Name, $rtx.Name)) "a number of Classic's is no choice, a name is, and one card alone needs none ($said)"
    # A starter file: always a Radeon, also beside a larger card of NVIDIA's and whatever Classic has named; and never a small one Native does not see.
    $rtx90 = & $card 'NVIDIA GeForce RTX 4090' 24564; $unsaid = & $card 'AMD Radeon RX 6800' 0
    $env:XIAOHU_NATIVE_TRY = 'radeon'
    try {
        $said = @((& $both @($rtx90, $rx) $true), (& $both @($rtx, $rx66, $amdSmall) $true), (& $both @($rtx90, $rx) $true '4090'), (& $both @($rtx90, $rx, $rx66) $true '6600'), (& $both @($rtx90, $rx) $true '#1'), (& $both @($rtx, $unsaid) $true), (& $both @(, $rx) $true)) -join '; '
        $none = @((& $judge @{ Cards = @($rtx, $amdSmall); AnyCard = $true }), (& $judge @{ Cards = @(, $rtx); AnyCard = $true }), (& $judge @{ Cards = @(, $amdSmall); AnyCard = $true })) -join '; '
    } finally { Remove-Item Env:XIAOHU_NATIVE_TRY }
    Test-That ($said -ceq ('{0}={0}; {1}={1}; {0}={0}; {1}={1}; {0}={0}; {2}={2}; {0}=' -f $rx.Name, $rx66.Name, $unsaid.Name)) "a starter file takes the Radeon and names it ($said)"
    $env:XIAOHU_NATIVE_TRY = 'radeon-rays'
    try { $small = @($rx66, $rx, $unsaid | ForEach-Object { "$((Get-NativeClosed (& $pcOf @{ Cards = @(, $_); AnyCard = $true })).Key)" }) -join '|' } finally { Remove-Item Env:XIAOHU_NATIVE_TRY }
    $env:XIAOHU_NATIVE_TRY = 'radeon'
    try { $small += "/$((Get-NativeClosed (& $pcOf @{ Cards = @(, $rx66); AnyCard = $true })).Key)" } finally { Remove-Item Env:XIAOHU_NATIVE_TRY }
    Test-That ($small -ceq 'try_rays_small||/') "the file with rays asks for 12 GB, the other does not ($small)"
    Test-That ($none -ceq ('{0}|; {0}|; |' -f ($NativeTestEnglish.try_no_radeon -f $rtx.Name))) "without a Radeon Native can draw with it says so ($none)"
    $old = @('AMD Radeon RX 5700 XT', 'AMD Radeon RX 5500M', 'AMD Radeon RX 580 Series', 'Radeon RX 550X', 'AMD Radeon RX Vega 56', 'AMD Radeon(TM) Vega 8 Graphics', 'AMD Radeon(TM) RX Vega 11 Graphics', 'AMD Radeon VII', 'AMD Radeon R9 390', 'AMD Radeon(TM) R7 Graphics', 'AMD Radeon HD 7970', 'AMD Radeon Pro W5700', 'Radeon Pro WX 7100')
    $new = @('AMD Radeon RX 6400', 'AMD Radeon RX 6500 XT', 'AMD Radeon RX 6950 XT', 'AMD Radeon RX 7900 XTX', 'AMD Radeon RX 7700S', 'AMD Radeon RX 9070 XT', 'AMD Radeon RX 9060 XT', 'AMD Radeon(TM) Graphics', 'AMD Radeon(TM) 780M', 'AMD Radeon Pro W6800', 'AMD Radeon PRO W7900', 'NVIDIA GeForce RTX 5060', 'NVIDIA GeForce RTX 5070 Ti')
    $wrong = @($old | Where-Object { -not (Test-NativeOldRadeon $_) }) + @($new | Where-Object { Test-NativeOldRadeon $_ })
    $shut = & $judge @{ Cards = @((& $card 'AMD Radeon RX 5700 XT' 8176)); AnyCard = $true }
    Test-That ($wrong.Count -eq 0 -and $shut -ceq "AMD Radeon RX 5700 XT$($NativeTestEnglish.pc_old_radeon.Substring(3))|") "a Radeon without mesh shaders is refused in plain words, no other ($($wrong -join ', '); $shut)"
    Test-That ((& $judge @{ Cards = @((& $card 'AMD Radeon RX 9070 XT' 16304 '32.0.21030.2001')); AnyCard = $true; Hags = 'off'; Dlss = $false }) -ceq '|') 'a Radeon hears nothing of NVIDIA''s driver, DLSS or its frame generation'
    $line = { param($mode, $mb) Get-NativePlayLine $mode 'medium' $mb 32000 '' '' $true }
    $said = @((& $line '1' 16368), (& $line '3' 16368), (& $line '1' 8176)) -join ' '
    Test-That ($said -ceq 'console=series-x;resolution=2560x1440;upscaler_mode=balanced;frame_generation=off;upscaler=fsr;ray_tracing=off console=series-s;resolution=1920x1080;upscaler_mode=balanced;frame_generation=off;upscaler=fsr;ray_tracing=off console=series-s;resolution=1920x1080;upscaler_mode=balanced;frame_generation=off;ray_tracing=off;upscaler=fsr') "a Radeon begins with FSR, no rays and no generated frames ($said)"
    # The starter files: what they ask for goes to Native's programs, whatever the lines say; the two differ in the rays alone.
    $asked = {
        param($try, $more = @{})
        $env:XIAOHU_NATIVE_TRY = $try
        try {
            $menu = @{ XIAOHU_NATIVE_ANY_CARD = '0'; XIAOHU_NATIVE_RAY_TRACING = 'software' }; foreach ($k in $more.Keys) { $menu[$k] = $more[$k] }
            $v = (New-NativeStart $exe 'setup' $place 'D:\My Game' @{} $repo $menu).EnvironmentVariables
            "$(Test-NativeAnyCard $menu) $($v['XIAOHU_NATIVE_ANY_CARD']) $($v['XIAOHU_NATIVE_RAY_TRACING']) $($v['XIAOHU_NATIVE_FRAME_GENERATION']) $($v['XIAOHU_NATIVE_RECORD'])/$($v.ContainsKey('XIAOHU_NATIVE_TRY'))"
        } finally { Remove-Item Env:XIAOHU_NATIVE_TRY -ErrorAction SilentlyContinue }
    }
    $said = @((& $asked 'radeon'), (& $asked 'radeon-rays'), (& $asked ''), (& $asked 'anything')) -join '; '
    Test-That ($said -ceq 'True 1 off off rays-off/False; True 1 hardware off rays-on/False; False 0 software  /False; False 0 software  /False') "a starter file counts for its own start alone ($said)"
    foreach ($f in @('PLAY-NATIVE-RADEON.cmd', 'radeon'), @('PLAY-NATIVE-RADEON-RAYS.cmd', 'radeon-rays')) {
        $text = [IO.File]::ReadAllText((Join-Path $tree $f[0]))
        Test-That ($text.Contains("set `"XIAOHU_NATIVE_TRY=$($f[1])`"") -and $text.Contains('call "%~dp0Xiaohu-Launcher.cmd"') -and $text -notmatch '[^\x00-\x7F]' -and $text -notmatch 'setx|victory-settings') "$($f[0]) opens the launcher and writes nothing"
    }
    $env:XIAOHU_NATIVE_ANY_CARD = '1'; $a = "$(Test-NativeAnyCard @{}) $(Test-NativeAnyCard @{ XIAOHU_NATIVE_ANY_CARD = '0' }) $(Test-NativeAnyCard $null)"; Remove-Item Env:XIAOHU_NATIVE_ANY_CARD
    Test-That ($a -ceq 'True False True') "the switch is read as Native gets it: the line, then the window ($a)"
    # AMD's files.
    $fsr = Join-Path $repo 'amd-sdk\FidelityFX\bin'
    $handed = { "$(Test-NativeFsr $repo @{})/$([bool](New-NativeStart $exe 'run' $place '' @{} $repo @{}).EnvironmentVariables['XIAOHU_NATIVE_FSR_PATH'])" }
    $said = @(& $handed); foreach ($f in 'loader', 'framegeneration', 'upscaler') { Put "$fsr\amd_fidelityfx_$($f)_dx12.dll"; $said += & $handed }
    # (Native needs two of them; and a folder named for Classic that lacks one does not hide it.)
    [IO.File]::Delete("$fsr\amd_fidelityfx_framegeneration_dx12.dll"); $said += & $handed
    $env:XIAOHU_FSR_PATH = Join-Path $root 'old fsr'; foreach ($f in 'loader', 'framegeneration') { Put "$env:XIAOHU_FSR_PATH\amd_fidelityfx_$($f)_dx12.dll" }
    $said += "$(& $handed)=$((Get-NativeFsrDir $repo) -ceq $fsr)"; Remove-Item Env:XIAOHU_FSR_PATH
    [IO.Directory]::Delete((Join-Path $repo 'amd-sdk'), $true)
    # (In a folder so deep that Windows PowerShell needs the long form of its path.)
    $part = 'a long folder name of forty letters, so'; $deep = Join-Path $root ((@($part) * 6) -join '\'); $far = Join-Path $deep 'amd-sdk\FidelityFX\bin'
    [void][IO.Directory]::CreateDirectory("\\?\$far"); foreach ($f in 'loader', 'framegeneration', 'upscaler') { [IO.File]::WriteAllText("\\?\$far\amd_fidelityfx_$($f)_dx12.dll", 'x') }
    $said += Test-NativeFsr $deep @{}
    [IO.Directory]::Delete("\\?\$(Join-Path $root $part)", $true)
    Test-That (($said -join ' ') -ceq 'False/False False/False False/True True/True True/True True/True=True True') "FSR is there only with the upscaler's file ($said)"
    # The card was lost: Native's own mark beside its settings.
    $said = @(Test-NativeCardLost $place); Put "$($place.Title)\watch-the-card.txt" '1'; $said += Test-NativeCardLost $place; [IO.File]::Delete("$($place.Title)\watch-the-card.txt"); $said += Test-NativeCardLost $place
    Test-That (($said -join ' ') -ceq 'False True False') "a lost card is known until Native starts again ($said)"
    # The records: the newest of each kind, whole, and without names.
    $to = Join-Path $root 'sent'; [void][IO.Directory]::CreateDirectory($to)
    $many = (@(1..3000 | ForEach-Object { "$_.000  frame  one line" }) -join "`n")
    foreach ($f in 'rays-off-20281228-100000', 'rays-off-20281229-090000', 'rays-on-20281228-235959', 'setup-20281228-080000') { Put "$($place.Logs)\record-$f.txt" "0.000  word  $f`n$many`n9.000  text  of $env:USERPROFILE\x`n" }
    Put "$($place.Logs)\record-of-something.txt"; Put "$($place.Logs)\xiaohu.log"
    $got = @(Copy-NativeRecords $place $to); $text = [IO.File]::ReadAllText("$to\record-rays-off-20281229-090000.txt")
    # A user or a PC with a word for a name: the words stay, a path loses it.
    $keep = @($env:USERNAME, $env:COMPUTERNAME); $env:USERNAME = 'Max'; $env:COMPUTERNAME = 'AMD'
    try {
        Put "$($place.Logs)\record-rays-on-20281230-000000.txt" '1.0 AMD Radeon RX 7800 XT, max 12.0 ms, D:\Max\x, \\AMD\share'
        [void](Copy-NativeRecords $place $to); $words = [IO.File]::ReadAllText("$to\record-rays-on-20281230-000000.txt")
        $env:COMPUTERNAME = 'DESKTOP-1AB'; Put "$($place.Logs)\record-rays-on-20281230-000001.txt" 'on desktop-1ab, C: and <'
        [void](Copy-NativeRecords $place $to); $words += "|$([IO.File]::ReadAllText("$to\record-rays-on-20281230-000001.txt"))"
    } finally { $env:USERNAME, $env:COMPUTERNAME = $keep }
    Test-That ($words -ceq '1.0 AMD Radeon RX 7800 XT, max 12.0 ms, D:\<user>\x, \\<PC>\share|on <PC>, C: and <') "a name that is a word spoils no record ($words)"
    foreach ($f in [IO.Directory]::GetFiles($to, 'record-rays-on-20281230*')) { [IO.File]::Delete($f) }
    Test-That (($got -join ' ') -ceq 'record-rays-off-20281229-090000.txt record-rays-on-20281228-235959.txt record-setup-20281228-080000.txt' -and @([IO.Directory]::GetFiles($to)).Count -eq 3) "the newest record of each kind goes with the report ($got)"
    Test-That ($text.Split("`n").Count -eq 3003 -and -not $text.Contains($env:USERPROFILE) -and $text.Contains('of <profile>')) 'a record is whole, and no profile stands in it'
    foreach ($f in [IO.Directory]::GetFiles($place.Logs)) { [IO.File]::Delete($f) }

    $two = @((& $card 'AMD Radeon(TM) 780M Graphics' 16000), (& $card 'NVIDIA GeForce RTX 4060 Laptop GPU' 8188))
    Test-That ((Select-NativeCard (& $pcOf @{ Cards = $two })).Name -like '*4060*' -and (& $judge @{ Cards = $two }) -ceq '|') 'of two cards in a laptop it takes NVIDIA''s'
    $soft = & $judge @{ SmartApp = $true; Build = 19045; Cards = @((& $card 'NVIDIA GeForce RTX 4070' 12000 '32.0.15.7270')); CommitMB = [int64]20000; Slow = @('E:'); Hags = 'off'; OnBattery = $true } @{ Short = $null; Tight = @{ Drive = 'C:'; NeedMB = 9000; FreeMB = 7000 } }
    Test-That ($soft -ceq '|smartapp,driver,memory,page,slow,hags,battery') "what only may go wrong is asked, not forbidden ($soft)"
    $old = @((& $card 'NVIDIA GeForce RTX 3060' 12000 '32.0.15.7270')); $gtx = @((& $card 'NVIDIA GeForce GTX 1660' 5991 '32.0.15.7270'))
    $soft = @((& $judge @{ Dlss = $false }), (& $judge @{ Cards = $old }), (& $judge @{ Cards = $old; Dlss = $false }), (& $judge @{ Cards = $old; Build = 19045 }), (& $judge @{ Cards = $gtx; Dlss = $false })) -join ' '
    Test-That ($soft -ceq '|dlss |dlss_driver |dlss |driver |') "DLSS without its files or with an old driver is said once, and only to a card that has it ($soft)"
    Test-That ((& $judge @{ Hags = 'off'; Cards = @((& $card 'NVIDIA GeForce RTX 3060' 12000)) }) -ceq '|' -and (& $judge @{ Hags = 'off'; Cards = @((& $card 'NVIDIA GeForce RTX 4060' 8188)) }) -ceq '|') 'and only where it matters'

    $shut = { param([hashtable]$with) "$((Get-NativeClosed (& $pcOf $with)).Key)" }
    $said = @((& $shut @{}), (& $shut @{ Avx2 = 'no' }), (& $shut @{ Build = 18363 }), (& $shut @{ Cards = @((& $card 'AMD Radeon RX 7800 XT' 16368)) }), (& $shut @{ Cards = @((& $card 'NVIDIA GeForce RTX 3060' 12000 '31.0.15.2824')) }), (& $shut @{ Cards = @() }), (& $shut @{ Cards = $two })) -join ','
    Test-That ($said -ceq ',no_avx2,pc_windows,pc_no_nvidia,,,') "closed only for what no driver and no setting cures ($said)"
    Test-That ((Get-EngineChoice @{}) -eq 'classic' -and (Get-EngineChoice @{ XIAOHU_ENGINE = '' }) -eq 'classic' -and (Get-EngineChoice @{ XIAOHU_ENGINE = 'something' }) -eq 'classic' -and (Get-EngineToStart @{} $repo) -eq 'classic') 'Classic is the engine for everybody who has chosen nothing, Native lying beside it or not'

    $soft = @((& $judge @{ CommitMB = [int64]31800; PageDrives = @() }), (& $judge @{ CommitMB = [int64]31800 }), (& $judge @{ CommitMB = [int64]64000; PageDrives = @() }), (& $judge @{ CommitMB = [int64]0; PageDrives = @() }), (& $judge @{ Microcode = 'old microcode' })) -join ' '
    Test-That ($soft -ceq '|memory | | | |microcode') "no page file at all is told with 32 GB too, and an Intel processor's old microcode ($soft)"
    Test-That ((& $judge @{ Cards = @((& $card 'NVIDIA GeForce RTX 3060' 12000 '31.0.15.3179')) }).Contains((& $begins 'pc_driver')) -and (& $judge @{ Cards = @((& $card 'NVIDIA GeForce RTX 3060' 12000 '31.0.15.3598')); Build = 19045 }) -ceq '|driver') 'a driver Native cannot start with stops it, with the reason'

    # ---- Room on every drive ----
    $far = @{ Data = 'E:\n\data'; Cache = 'E:\n\cache' }
    $none = & $pcOf @{ CommitNowMB = [int64]20000; PageDrives = @('C:\') }
    $r = Get-NativeRoom 'D:\app\target\native\xiaohu-native.exe' $far $none @{ 'C:' = 30000; 'D:' = 30000; 'E:' = 30000 } 'C:\Users\x\AppData\Local'
    Test-That ($r.Needs['D:'] -eq 3072 -and $r.Needs['E:'] -eq 7168 -and $r.Needs['C:'] -eq 5120 -and -not $r.Short -and -not $r.Tight) "each drive is asked for its own part ($(@($r.Needs.Keys | Sort-Object | ForEach-Object { "$_ $($r.Needs[$_])" }) -join ', '))"
    $r = Get-NativeRoom 'D:\app\target\native\xiaohu-native.exe' $far $none @{ 'C:' = 4000; 'D:' = 30000; 'E:' = 30000 } 'C:\Users\x\AppData\Local'
    Test-That ($r.Short.Drive -eq 'C:' -and $r.Short.NeedMB -eq 5120) 'the drive of Windows may be the full one'
    $r = Get-NativeRoom 'D:\app\target\native\xiaohu-native.exe' $far $none @{ 'C:' = 9000; 'D:' = 30000; 'E:' = 18000 } 'C:\Users\x\AppData\Local'
    Test-That (-not $r.Short -and $r.Tight.Drive -eq 'C:' -and $r.Tight.NeedMB -eq 5120 + 12768) "a page file that grows is counted, and only asked about ($($r.Tight.NeedMB))"

    # ---- What a card and its memory get ----
    $line = { param($mode, $mb, $ram = 32000, $name = '') Get-NativePlayLine $mode 'medium' $mb $ram $name }
    $six = & $line '1' 5991; $eight = & $line '1' 8151; $ten = & $line '1' 10240; $twelve = & $line '1' 12000
    Test-That ($six -ceq 'console=series-s;resolution=1920x1080;upscaler_mode=performance;frame_generation=off;ray_tracing=off;launcher_card6_profile=1') "6 GB ($six)"
    Test-That ($eight -ceq 'console=series-s;resolution=1920x1080;upscaler_mode=balanced;frame_generation=2x;ray_tracing=off' -and $ten -like 'console=series-x;*;ray_tracing=off' -and $twelve -ceq (Get-NativePlayLine '1' 'medium')) "8, 10 and 12 GB ($eight)"
    Test-That ((& $line '3' 12000 16000) -like '*;launcher_ram16_profile=1' -and (& $line '3' 12000 32000 'NVIDIA GeForce RTX 4070') -like '*;env_adapter=NVIDIA GeForce RTX 4070' -and (& $line '3' 12000 32000 'a;b=c') -notmatch 'env_adapter') 'and what 16 GB of memory and a second card need'
    Test-That (@('1', '3', '7', '16' | Where-Object { (& $line $_ 5991 16000 'X') -match 'dstorage|texture_store' }).Count -eq 0) 'unpacked textures on disk are the player''s to turn on: nothing is said of them'
    $models = @('NVIDIA GeForce RTX 2060', 'NVIDIA GeForce RTX 2080 Ti', 'NVIDIA GeForce RTX 3050', 'NVIDIA GeForce RTX 3060 Ti', 'NVIDIA GeForce RTX 3070', 'NVIDIA GeForce RTX 3070 Laptop GPU', 'NVIDIA GeForce RTX 3080', 'NVIDIA GeForce RTX 4070', 'NVIDIA GeForce RTX 5060', 'NVIDIA RTX 2000 Ada Generation', 'NVIDIA GeForce GTX 1660', 'AMD Radeon RX 6700 XT' | ForEach-Object { $x = Get-NativeDlssModel $_; if ($x) { $x } else { '-' } }) -join ''
    Test-That ($models -ceq 'eeeekek-----' -and (Get-NativePlayLine '1' 'medium' 12000 32000 '' 'k') -like '*;dlss_preset=k' -and (Get-NativePlayLine '1' 'medium' 12000 32000) -notmatch 'dlss_preset') "DLSS's model by the card, as in Classic ($models)"
    if ([IO.File]::Exists($real)) {
        $rows = @("$(& $line '16' 5991 16000 'X');dlss_preset=e" -split ';' | ForEach-Object { ($_ -split '=')[0] })
        $lost = @($rows | Where-Object { -not $every.ContainsKey($_) -and -not $every.ContainsKey("env_$_") })
        Test-That ($lost.Count -eq 0) "every word of the line is a row of the table ($($lost -join ', '))"
    }
    Test-That ((Test-NativeModeCut '1' 8151) -and -not (Test-NativeModeCut '3' 8151) -and -not (Test-NativeModeCut '1' 12000) -and -not (Test-NativeModeCut '1' 0)) 'the player is told only where he gets less than he chose'

    # ---- The game's files ----
    $gd = Join-Path $root 'game files'
    Put "$gd\game_scarlett_master.exe" ('x' * 1048580); Put "$gd\levels.rpf"
    $a = Get-NativeGameFiles $gd
    Put "$gd\shaders.rpf"; $b = Get-NativeGameFiles $gd
    Put "$gd\data\far\one.rpf"; [IO.File]::SetAttributes("$gd\data\far\one.rpf", [IO.FileAttributes]::Offline); $c = Get-NativeGameFiles $gd
    $d2 = Get-NativeGameFiles (Join-Path $root 'nowhere')
    Test-That ("$($a.State) $($a.Name) $($b.State) $($c.State) $($c.Name) $($d2.State)" -ceq 'incomplete shaders.rpf ok cloud one.rpf missing') "files that are missing, or only in the cloud, are seen ($($a.State) $($b.State) $($c.State) $($d2.State))"
    # What stands for the whole of it here: it reads this PC without a fault.
    $read = Read-NativePc $repo $place $gd @{}
    Test-That ($read.Files.State -eq 'cloud' -and $read.Missing.Count -ge 2 -and $read.Build -gt 0 -and $read.Avx2 -in 'ok', 'no' -and $read.RamMB -gt 0) "this PC can be read ($($read.Avx2), build $($read.Build), $(@($read.Cards).Count) cards, $($read.RamMB) MB)"

    # ---- NVIDIA's room for shaders, and a virus scanner ----
    $h1 = ConvertFrom-NativeHeap 'nxiaohu.exe: profile "Metrologic X4Metrolog", matched application "x*metrolog.exe", shader heap not set (512 MiB)'
    $h2 = ConvertFrom-NativeHeap "victory.exe: in no profile`nnxiaohu.exe: in no profile, shader heap not set"
    $h3 = ConvertFrom-NativeHeap 'nxiaohu.exe: profile "Some Game", matched application "nxiaohu.exe", shader heap 2048 MiB'
    $h4 = ConvertFrom-NativeHeap 'nvapi64.dll is not here'
    Test-That ($h1.Low -and $h1.ByChance -and -not $h1.Ours -and $h2.Low -and $h2.Ours -and $h3.Checked -and -not $h3.Low -and -not $h3.ByChance -and -not $h4.Checked -and -not $h4.Low) "what the driver says of its program ($($h1.HeapMB) $($h1.Profile))"
    # The tool that sets it, with a stand-in for victory.exe that keeps what it is told in a file. It runs without an administrator:
    # only its own step for this program is taken out of it.
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $scripts 'fix-nvidia-shader-heap.ps1'), [ref]$null, [ref]$null)
    $step = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Set-NativeHeap' }, $true).Extent.Text
    $fake = Join-Path $root 'fake\victory.ps1'
    Put $fake ('$at = Join-Path $PSScriptRoot "state.txt"; $has = @([IO.File]::ReadAllLines($at)); Add-Content -LiteralPath (Join-Path $PSScriptRoot "asked.txt") -Value ($args -join " ")' + "`n" +
        'if ($args -contains "--mb") { if ($has[2] -eq "deaf") { "refused"; return }; if ($has[1] -ne "ours" -and $args -notcontains "--allow-existing-profile") { "refused"; return }; $has[0] = $args[2]; [IO.File]::WriteAllLines($at, $has); return }' + "`n" +
        '$heap = if ($has[0] -eq "0") { "not set (512 MiB)" } else { "$($has[0]) MiB" }' + "`n" +
        'if ($has[3]) { $has[3] }' + "`n" +
        'switch ($has[1]) { "ours" { "nxiaohu.exe: in no profile, shader heap $heap" } "chance" { "nxiaohu.exe: profile `"X4`", matched application `"x*metrolog.exe`", shader heap $heap" } "other" { "nxiaohu.exe: profile `"Some Game`", matched application `"nxiaohu.exe`", shader heap $heap" } }')
    $tool = {
        param([string[]]$state, [int]$rc = 0)
        [IO.File]::WriteAllLines((Join-Path $root 'fake\state.txt'), $state); [IO.File]::Delete((Join-Path $root 'fake\asked.txt'))
        $r = & { param($victory, $MB, $rc) . ([scriptblock]::Create($step)); Set-NativeHeap $rc } $fake 2048 $rc 6>$null
        "$r/$([IO.File]::ReadAllLines((Join-Path $root 'fake\state.txt'))[0])/$(@([IO.File]::ReadAllLines((Join-Path $root 'fake\asked.txt')) | Where-Object { $_ -match '--mb' }).Count)"
    }
    $said = @((& $tool @('0', 'ours', '', '')), (& $tool @('0', 'chance', '', '')), (& $tool @('2048', 'chance', '', '')), (& $tool @('0', 'other', '', '')), (& $tool @('0', 'ours', 'deaf', '')), (& $tool @('0', 'ours', '', '') 3), (& $tool @('0', 'nobody', '', ''))) -join ' '
    Test-That ($said -ceq 'True/2048/1 False/0/0 True/2048/0 False/0/0 False/0/1 False/0/0 False/0/0') "an entry that is not ours is never changed, and it is set only where the driver says so afterwards ($said)"
    Test-That ($step -notmatch 'allow-existing') 'the tool has no way to change another program''s entry for this one'
    $hint = { param($why) [bool](Get-NativeScannerHint $why $repo 'en') }
    Test-That ((& $hint 'writing: Access is denied. (os error 5)') -and (& $hint 'starting C:\a b\native\nxiaohu.exe: The system cannot find the file specified. (os error 2)') -and (& $hint 'starting C:\a b\native\xiaohu-native.exe: not found (os error 2)') -and (& $hint 'native         the game is running already') -and -not (& $hint 'reading C:\x.rpf: not found (os error 2)') -and -not (& $hint 'the disk is full (os error 112)') -and -not (& $hint 'os error 53')) 'a file a virus scanner took is said in words, other faults are not laid on it'

    # Under its new name and under the old one it is ours; a program of that name elsewhere is not.
    $dirs = @("$(Split-Path $exe -Parent)\native", (Join-Path $root 'elsewhere')); $made = @()
    foreach ($d in $dirs) { [void][IO.Directory]::CreateDirectory($d); foreach ($n in 'nxiaohu.exe', 'xiaohu-native.exe') { if ([IO.File]::Exists($exe)) { [IO.File]::Copy($exe, "$d\$n", $true) } } }
    $was3 = $env:XIAOHU_NATIVE_TEST; $env:XIAOHU_NATIVE_TEST = 'hangs'
    try {
        foreach ($d in $dirs) { foreach ($n in 'nxiaohu.exe', 'xiaohu-native.exe') { $made += [Diagnostics.Process]::Start((New-NativeStart "$d\$n" 'config' $place '')) } }
        $seen = @(); for ($i = 0; $i -lt 40 -and $seen.Count -lt 2; $i++) { Start-Sleep -Milliseconds 100; $seen = @(Get-NativeProcesses $exe) }
        Test-That ($seen.Count -eq 2 -and @($seen | Where-Object { $_.Id -in $made[0].Id, $made[1].Id -and -not $_.Starter }).Count -eq 2) "the game's program is known by its new name and by the old one, and only in our folder ($($seen.Count))"
    } finally { foreach ($p in $made) { Stop-NativeTree $p; [void]$p.WaitForExit(5000); $p.Dispose() }; [Environment]::SetEnvironmentVariable('XIAOHU_NATIVE_TEST', $was3) }
    [IO.File]::Delete("$($dirs[0])\nxiaohu.exe"); [IO.File]::Delete("$($dirs[0])\xiaohu-native.exe")

    $free = ConvertFrom-NativeHeap "victory.exe: profile `"Xiaohu`", shader heap 2048 MiB`nnxiaohu.exe: in no profile, shader heap not set (the driver's 512 MiB), dxcache dir not set (driver default); lookup `"nxiaohu.exe`""
    Test-That ((Test-NativeHeapAsk $free) -and (Test-NativeHeapAsk $free 'yes') -and -not (Test-NativeHeapAsk $free 'no') -and -not (Test-NativeHeapAsk $h1) -and -not (Test-NativeHeapAsk $h3) -and -not (Test-NativeHeapAsk $h4) -and -not (Test-NativeHeapAsk $null)) 'with the driver''s own 512 MB the player is asked before the start, and a No is kept'
    Test-That ((Get-NativeScannerHint 'starting C:\a\nxiaohu.exe: blocked (os error 4551)' $repo 'en') -ceq $NativeEnglish.ask_smartapp) 'what Smart App Control stops is said by its name'
    Test-That ((& $hint 'starting the program that makes the pipelines: The system cannot find the file specified. (os error 2)') -and -not (& $hint 'reading the list of pipelines: not found (os error 2)')) 'the game''s program gone before the pipelines: a scanner, in words'
    $NativeLanguage = 'en'; $sac = Get-NativeBlockedText (New-Object ComponentModel.Win32Exception(4551)); $gone = Get-NativeBlockedText (New-Object ComponentModel.Win32Exception(2)); $NativeLanguage = ''
    Test-That ($sac -ceq $NativeEnglish.ask_smartapp -and $gone.StartsWith($NativeEnglish.folder_unsure)) 'Smart App Control does not hide behind the folders'

    # ---- What a virus scanner holds, and what still works behind the game ----
    $held = Join-Path $root 'held one'; Put "$held\a.txt"
    $ps = [PowerShell]::Create(); [void]$ps.AddScript('param($f) $s = [IO.File]::Open($f, "Open", "Read", "None"); Start-Sleep -Milliseconds 900; $s.Dispose()').AddArgument("$held\a.txt"); $job = $ps.BeginInvoke()
    for ($i = 0; $i -lt 100; $i++) { try { [IO.File]::Open("$held\a.txt", 'Open', 'Read', 'None').Dispose(); Start-Sleep -Milliseconds 20 } catch { break } }
    $first = ''; try { [IO.Directory]::Move($held, "$held 2") } catch { $first = 'refused' }
    Move-NativeFolder $held "$held 2"; [void]$ps.EndInvoke($job); $ps.Dispose()
    $never = ''; $s2 = [IO.File]::Open("$held 2\a.txt", 'Open', 'Read', 'None'); try { Move-NativeFolder "$held 2" $held 3 } catch { $never = 'told' } finally { $s2.Dispose() }
    Test-That ($first -eq 'refused' -and [IO.File]::Exists("$held 2\a.txt") -and $never -eq 'told') 'a folder a scanner holds for a moment is renamed all the same; one that stays held is told'
    $lockFile = "$(Split-Path $exe -Parent)\native\preparing.lock"; $stopFile = "$(Split-Path $exe -Parent)\native\preparing.stop"
    Put $lockFile ''; [IO.File]::Delete($stopFile)
    $idle = "$(Test-NativeBackground $exe)/$(Wait-NativeBackground $exe)/$([IO.File]::Exists($stopFile))"
    $s2 = [IO.File]::Open($lockFile, 'Open', 'ReadWrite', 'None')
    try { $clock = [Diagnostics.Stopwatch]::StartNew(); $busy = "$(Test-NativeBackground $exe)/$(Wait-NativeBackground $exe 1)/$([IO.File]::Exists($stopFile))"; $took = $clock.Elapsed.TotalSeconds } finally { $s2.Dispose() }
    $pumps = @{ N = 0 }; $s2 = [IO.File]::Open($lockFile, 'Open', 'ReadWrite', 'None'); try { [void](Wait-NativeBackground $exe 1 { $pumps.N++ }) } finally { $s2.Dispose() }
    [IO.File]::SetAttributes($lockFile, [IO.FileAttributes]::ReadOnly); $only = Test-NativeBackground $exe; [IO.File]::SetAttributes($lockFile, [IO.FileAttributes]::Normal)
    Test-That ($pumps.N -ge 10 -and -not $only) "the window lives while it waits, and a file that is only read-only is held by nobody ($($pumps.N) $only)"
    [IO.File]::Delete($lockFile); [IO.File]::Delete($stopFile)
    Test-That ($idle -ceq 'False/True/False' -and $busy -ceq 'True/False/True' -and $took -lt 8) "what works behind a closed game is asked to stop and waited for, not for ever ($idle, $busy)"
    $a = Request-NativeSetupStop $exe @{ Label = 'native.step.programs' }; $b = [IO.File]::Exists($stopFile); $c = Request-NativeSetupStop $exe @{ Label = 'preload.step.build' }
    Test-That (-not $a -and -not $b -and $c -and [IO.File]::Exists($stopFile)) 'a setup that compiles is asked to end by itself'
    [IO.File]::Delete($stopFile)
    $sys = Join-Path $root 'sys32'; Put "$sys\VCRUNTIME140.dll"; Put "$sys\MSVCP140.dll"
    $some = @(Get-NativeMissingRuntime $sys) -join ','; Put "$sys\VCRUNTIME140_1.dll"
    Test-That ($some -ceq 'VCRUNTIME140_1.dll' -and -not @(Get-NativeMissingRuntime $sys).Count -and @(Get-NativeMissingRuntime (Join-Path $root 'none')).Count -eq 3) "only what Windows itself has counts as there ($some)"
    # The new saves are in their place, and the old folder cannot get its name: that is no failure.
    ${function:realMove} = ${function:Move-NativeFolder}
    try {
        ${function:Move-NativeFolder} = { param($From, $To, $Tries) if ($To -like '*.before-*') { throw 'held' }; realMove $From $To 1 }
        $k = New-Case 'aside held'
        Put-Save "$($k.Real)\$user\$(& $of 'SARC0001')\v3" 'SARC0001' 'one', 'b'
        $one = Copy-Case $k; $two = Copy-Case $k -Again
    } finally { ${function:Move-NativeFolder} = ${function:realMove} }
    Test-That ($one.State -eq 'copied' -and $two.State -eq 'copied' -and $two.Aside -like '*.swap-*') "new saves in place are never called failed ($($one.State) $($two.State) $($one.Why) $($two.Why))"

    # ---- Its logs, and the report ----
    Test-That ((Get-NativeLogBytes $place ([datetime]::MinValue)) -eq 0) 'no log yet'
    Test-That ((Get-NativeReason $place).Log -eq '' -and @(Get-NativeReportLines @{} $repo).Count -eq 0) 'never used: the report says nothing of it'
    $log = "$($place.Logs)\xiaohu-play-20261228-120000-1-native.log"
    Put $log ("$([char]27)[32mINFO$([char]27)[0m card: AMD Radeon RX 6600`r`nINFO opening C:\Users\Bob Secret\Documents\x.bin`r`nWARN one thing`r`n" + ("INFO filler line`r`n" * 50) + "ERROR start: the game cannot start: no room for C:\Users\Bob Secret\y`r`nINFO gone`r`n")
    $size = (New-Object IO.FileInfo($log)).Length
    $hold = New-Object IO.FileStream($log, [IO.FileMode]::Append, [IO.FileAccess]::Write, [IO.FileShare]::ReadWrite)
    try { $hold.Write((New-Object byte[] 7), 0, 7); $hold.Flush(); $grown = Get-NativeLogBytes $place (Get-Date).AddMinutes(-1) } finally { $hold.SetLength($size); $hold.Dispose() }
    Test-That ($grown -eq $size + 7 -and (Get-NativeLogBytes $place (Get-Date).AddMinutes(5)) -eq 0) "a log that is being written is seen to grow ($size, $grown)"
    $r = Get-NativeReason $place (Get-Date).AddMinutes(-1)
    Test-That ($r.Why -like 'no room for *' -and $r.Log -eq $log) "the reason comes out of its log ($($r.Why))"
    $mark = { param($m) (Get-Date).AddMinutes($m).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ') }
    $b1 = Test-NativeStartBad (& $mark -5) $place
    Put $log "INFO fine`r`n"
    $b2 = Test-NativeStartBad (& $mark -5) $place; $b3 = Test-NativeStartBad (& $mark -1) $place; $b4 = Test-NativeStartBad 'nonsense' $place
    [IO.File]::SetLastWriteTime($log, (Get-Date).AddHours(-1)); $b5 = Test-NativeStartBad (& $mark -5) $place
    Test-That ($b1.Bad -and $b1.Why -and -not $b2.Bad -and $b3.Bad -and -not $b4.Bad -and $b5.Bad) 'the next launcher knows of a start that froze the PC, and not of one that ran'
    Test-That (@(Get-NativeReportLines @{} $repo)[0] -like 'Engine:*Classic is chosen*' -and @(Get-NativeReportLines @{} $repo -Now (Get-Date).AddDays(20)).Count -eq 0) 'Classic is chosen and it ran lately: it is in the report, later not'
    if (-not $NoReport) {
        $who = 'Bob Secret'
        Put $log ("INFO card: AMD Radeon RX 6600`r`nINFO opening C:\Users\$who\Documents\x.bin`r`nWARN user $env:USERNAME on $env:COMPUTERNAME`r`nINFO data in $($place.Data)\saves mail bob@example.org`r`nERROR start: the game cannot start: no room for C:\Users\$who\y`r`n")
        foreach ($sub in 'scripts', 'locales') { [void][IO.Directory]::CreateDirectory("$repo\$sub") }
        foreach ($f in 'launch-checks.ps1', 'launcher-native.ps1', 'report.ps1') { [IO.File]::Copy("$scripts\$f", "$repo\scripts\$f", $true) }
        [IO.File]::Copy("$tree\locales\en.json", "$repo\locales\en.json", $true)
        Put "$repo\victory-settings.txt" "XIAOHU_ENGINE=native`r`n"
        $shell = [Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
        $ErrorActionPreference = 'Continue'
        $out = @(& $shell -NoProfile -ExecutionPolicy Bypass -File "$repo\scripts\report.ps1" -NoSave -Utf8 2>&1 | ForEach-Object { "$_" }) -join "`n"
        $ErrorActionPreference = 'Stop'
        Test-That ($out -match 'Engine:\s+Native \(beta\) is chosen' -and $out -match 'ended: no room for' -and $out -match 'AMD Radeon RX 6600') 'the report has the second engine and its log in it'
        Test-That ($out -notmatch 'Secret' -and $out -notmatch 'example\.org' -and $out -notmatch "(?i)\b$([regex]::Escape($env:COMPUTERNAME))\b" -and $out -notmatch "(?i)\\Users\\$([regex]::Escape($env:USERNAME))" -and $out -notmatch [regex]::Escape($place.Data)) 'without names, folders or addresses'
        if ($All) { Write-Host $out }
    }

    # ---- Words ----
    $used = @([regex]::Matches($text + [IO.File]::ReadAllText((Join-Path $scripts 'launcher-gui.ps1')), "Get-NativeText '([a-z_]+)'") | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
    $lacks = @($used | Where-Object { -not $NativeEnglish.ContainsKey($_) -and -not $NativeTestEnglish.ContainsKey($_) })
    Test-That ($lacks.Count -eq 0) "every word asked for is there ($($lacks -join ', '))"
    Test-That (@($NativeTestEnglish.Keys | Where-Object { $NativeEnglish.ContainsKey($_) }).Count -eq 0 -and (Get-NativeText 'try_card' @('X') 'de') -ceq 'It draws with the X.') 'the words of the Radeon test are English in every language'
    foreach ($f in [IO.Directory]::GetFiles("$tree\locales", '*.json')) {
        $m = ([IO.File]::ReadAllText($f, [Text.Encoding]::UTF8) | ConvertFrom-Json).messages
        $bad = @($NativeEnglish.Keys | Where-Object {
                $l = [string]$m."launcher.native.$_"
                -not $l -or (@([regex]::Matches($l, '\{\d\}') | ForEach-Object { $_.Value } | Sort-Object) -join '') -cne (@([regex]::Matches($NativeEnglish[$_], '\{\d\}') | ForEach-Object { $_.Value } | Sort-Object) -join '') -or ($f -like '*\en.json' -and $l -cne $NativeEnglish[$_])
            })
        Test-That ($bad.Count -eq 0) "$([IO.Path]::GetFileName($f)) has all its words ($($bad -join ', '))"
    }
} catch {
    Test-That $false "the test came to its end: $($_.Exception.Message) at $($_.InvocationInfo.ScriptLineNumber)"
} finally {
    & $clear
    foreach ($k in $kept.Keys) { [Environment]::SetEnvironmentVariable($k, $kept[$k]) }
    $env:LOCALAPPDATA = $keptLocal
    try { [IO.Directory]::Delete($root, $true) } catch { Write-Host "left behind: $root" }
}
Write-Host "launcher-native: $($script:count - $script:fails) of $($script:count) ok"
exit $(if ($script:fails) { 1 } else { 0 })
