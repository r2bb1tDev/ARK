# Clean hosted Windows acceptance only. Never run on the owner's working system.
param([Parameter(Mandatory)][string]$Cli)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_OS -cne 'Windows' -or !$env:RUNNER_TEMP -or !$env:GH_TOKEN){throw 'Requires disposable GitHub Windows runner and read-only Actions token'}
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$temp=(Resolve-Path -LiteralPath $env:RUNNER_TEMP).Path
$stage=Join-Path $temp 'ark-install-acceptance'
if(Test-Path -LiteralPath $stage){throw 'Acceptance staging already exists'}
$vault=Join-Path $env:APPDATA 'com.ark.workstation'
$install=Join-Path $stage 'installed'
$exe=Join-Path $install 'ark-workstation.exe'
if((Test-Path -LiteralPath $vault) -or (Get-Process -Name 'ark-workstation' -ErrorAction SilentlyContinue)){throw 'Not a clean ARK user profile'}
New-Item -ItemType Directory -Path $stage|Out-Null
function Get-Package($version,$commit,$run,$expectedExeHash) {
  $src=Join-Path $stage ("source-"+$version)
  $artifact=Join-Path $stage ("artifact-"+$version)
  & git -C $repo worktree add --detach $src $commit | Out-Host
  if($LASTEXITCODE -ne 0 -or (& git -C $src rev-parse HEAD) -cne $commit){throw 'Wrong source commit'}
  & gh run download $run --repo $env:GITHUB_REPOSITORY --name ARK-Windows-x64-verified-preview --dir $artifact | Out-Host
  if($LASTEXITCODE){throw 'Artifact download failed'}
  $artifact=(Resolve-Path -LiteralPath $artifact).Path
  $manifest=Join-Path $artifact 'SHA256.txt'
  $allowed=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
  foreach($line in Get-Content -LiteralPath $manifest){
    if($line -notmatch '^([a-fA-F0-9]{64})  ([A-Za-z0-9._+/ \-]+)$'){throw 'Invalid artifact manifest'}
    $hash=$Matches[1];$rel=$Matches[2]
    if($rel.Split('/') -contains '..' -or $rel.StartsWith('/') -or !$allowed.Add($rel)){throw 'Invalid artifact path'}
    $f=(Resolve-Path -LiteralPath (Join-Path $artifact $rel)).Path
    if(!$f.StartsWith($artifact+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase) -or (Get-Item -LiteralPath $f).Attributes -band [IO.FileAttributes]::ReparsePoint -or (Get-FileHash -LiteralPath $f).Hash -ne $hash){throw 'Artifact mismatch'}
  }
  $actual=@(Get-ChildItem -LiteralPath $artifact -Recurse -File -Force|Where-Object {$_.FullName -ne $manifest}|ForEach-Object {$_.FullName.Substring($artifact.Length+1).Replace('\','/')})
  if(@(Compare-Object @($allowed|ForEach-Object {$_}) $actual).Count){throw 'Unexpected artifact files'}
  $exeName="ARK Workstation $version.exe"
  $original=Join-Path $artifact $exeName
  if(!$allowed.Contains($exeName) -or (Get-FileHash -LiteralPath $original).Hash -cne $expectedExeHash){throw 'Wrong verified executable'}
  $target=Join-Path $stage ("bundle-"+$version)
  $release=Join-Path $target 'release'
  New-Item -ItemType Directory -Path $release -Force|Out-Null
  $binary=Join-Path $release 'ark-workstation.exe'
  Copy-Item -LiteralPath $original -Destination $binary
  $resources=@{};foreach($rel in $actual|Where-Object {$_ -like 'third-party/*'}){$resources[(Join-Path $artifact $rel)]=$rel}
  if(!$resources.Count -or !$resources.ContainsKey((Join-Path $artifact 'third-party/SHA256.txt'))){throw 'Notice resources missing'}
  $config=@{bundle=@{active=$true;targets=@('nsis');resources=$resources;windows=@{webviewInstallMode=@{type='downloadBootstrapper'};nsis=@{installMode='currentUser'}}}}
  $overlay=Join-Path $stage ("bundle-"+$version+".json")
  [IO.File]::WriteAllText($overlay,($config|ConvertTo-Json -Depth 10),[Text.UTF8Encoding]::new($false))
  $env:CARGO_TARGET_DIR=$target
  $savedToken=$env:GH_TOKEN
  Remove-Item Env:GH_TOKEN
  Push-Location -LiteralPath $src
  try { & $Cli bundle --bundles nsis --config $overlay --ci --no-sign --no-binary-patching | Out-Host; if($LASTEXITCODE){throw 'NSIS bundle failed'} }finally{Pop-Location; $env:GH_TOKEN=$savedToken}
  if((Get-FileHash -LiteralPath $binary).Hash -cne $expectedExeHash){throw 'Bundler changed binary'}
  $setup=@(Get-ChildItem -LiteralPath (Join-Path $release 'bundle/nsis') -File -Filter '*-setup.exe')
  if($setup.Count -ne 1 -or $setup[0].VersionInfo.ProductVersion -ne $version){throw 'Wrong installer'}
  Write-Host "PACKAGE $version $((Get-FileHash -LiteralPath $setup[0].FullName).Hash) $($setup[0].Length) bytes"
  return $setup[0].FullName
}
function Invoke-Setup($path,$arguments){
  $p=Start-Process -FilePath $path -ArgumentList $arguments -WindowStyle Hidden -PassThru
  if(!$p.WaitForExit(120000)){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue;throw 'Installer timeout'}
  if($p.ExitCode -ne 0){throw "Installer exit $($p.ExitCode)"}
}
function Wait-ForFile($path,$present){
  $limit=(Get-Date).AddSeconds(30)
  do {if((Test-Path -LiteralPath $path) -eq $present){return}; Start-Sleep -Milliseconds 500}while((Get-Date) -lt $limit)
  throw "File state timeout: $path"
}
$db=Join-Path $vault 'ark-vault.sqlite'
function Launch-Installed(){
  if(Get-Process -Name 'ark-workstation' -ErrorAction SilentlyContinue){throw 'Unexpected running ARK'}
  $p=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
  try {
    Wait-ForFile $db $true
    Start-Sleep -Seconds 4
    if($p.HasExited){throw "Installed application exited early ($($p.ExitCode))"}
    $p.Refresh(); if(!$p.CloseMainWindow() -or !$p.WaitForExit(15000)){Stop-Process -Id $p.Id; if(!$p.WaitForExit(10000)){throw 'Installed app did not exit'}}
  }finally{if(!$p.HasExited){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue}}
}
$hash050='20B2107B6197F38348397E274BB00EE15CB951C5DAC04A4AC88C4097CC8EAA87'
$hash051='66AFB09BAD695581F682EF2AA62529B21ECC67B06217087CF16AAA7F8795857D'
$setup050=Get-Package '0.5.0' 'a4a13269663fb77fe1a6a756ac700e1845450d24' '51804297266' $hash050
$setup051=Get-Package '0.5.1' 'a65d68dbd1712ca2e6d726d1fb5396565c56b6b8' '51817700460' $hash051
Remove-Item Env:GH_TOKEN
Invoke-Setup $setup050 "/S /D=$install"
Wait-ForFile $exe $true
if((Get-FileHash -LiteralPath $exe).Hash -cne $hash050){throw 'Wrong installed baseline EXE'}
Launch-Installed
$probe=Join-Path $stage 'sqlite-probe.py'
$py=@'
import sqlite3, sys
p, operation = sys.argv[1:]
db=sqlite3.connect(p)
assert db.execute("PRAGMA integrity_check").fetchone()==("ok",)
marker="ARK synthetic upgrade retention test; not user data"
if operation=="insert":
    db.execute("INSERT INTO journal(date,message) VALUES (?,?)",("2026-12-25",marker))
    db.commit()
assert db.execute("SELECT COUNT(*) FROM journal WHERE message=?",(marker,)).fetchone()==(1,)
db.close()
'@
[IO.File]::WriteAllText($probe,$py,[Text.UTF8Encoding]::new($false))
& python $probe $db insert
if($LASTEXITCODE){throw 'Baseline database fixture failed'}
$markerFile=Join-Path $vault 'ARK-acceptance-marker.txt'
[IO.File]::WriteAllText($markerFile,'Synthetic local file retained during installation.',[Text.UTF8Encoding]::new($false))
$markerHash=(Get-FileHash -LiteralPath $markerFile).Hash
Invoke-Setup $setup051 "/S /UPDATE /D=$install"
if((Get-FileHash -LiteralPath $exe).Hash -cne $hash051){throw 'Wrong upgraded EXE'}
& python $probe $db verify
if($LASTEXITCODE -or (Get-FileHash -LiteralPath $markerFile).Hash -cne $markerHash){throw 'Upgrade lost synthetic data'}
Launch-Installed
& python $probe $db verify
if($LASTEXITCODE){throw 'Post-upgrade startup corrupted database'}
$uninstall=Join-Path $install 'uninstall.exe'
Invoke-Setup $uninstall '/S'
Wait-ForFile $exe $false
& python $probe $db verify
if($LASTEXITCODE -or (Get-FileHash -LiteralPath $markerFile).Hash -cne $markerHash){throw 'Default uninstall lost synthetic data'}
Write-Output 'ARK INSTALL ACCEPTANCE PASS: clean hosted profile, exact prior binaries, silent update mode, SQLite retained, default uninstall retained data. Not a disconnected OS or production signed update.'
