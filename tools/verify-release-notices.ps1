param([string]$ArtifactDirectory)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$source=Join-Path $root 'third-party'
if(!(Test-Path -LiteralPath $source -PathType Container)){throw 'Missing release-specific notices'}
$source=(Resolve-Path -LiteralPath $source).Path
$manifest=Join-Path $source 'SHA256.txt'
$expected=[System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach($line in Get-Content -LiteralPath $manifest){
 if($line -notmatch '^([a-f0-9]{64})  ([A-Za-z0-9._+/\-]+)$'){throw 'Invalid third-party manifest row'}
 $hash=$Matches[1];$rel=$Matches[2]
 if($rel.Split('/') -contains '..' -or $rel.StartsWith('/') -or !$expected.Add($rel)){throw 'Unreviewed or duplicate path'}
 $f=(Resolve-Path -LiteralPath (Join-Path $source $rel)).Path
 if(!$f.StartsWith($source+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Notice path escaped'}
 if((Get-Item -LiteralPath $f).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Reparse point denied'}
 if((Get-FileHash -LiteralPath $f).Hash -ne $hash){throw "Notice digest mismatch: $rel"}
}
$actual=@(Get-ChildItem -LiteralPath $source -File -Recurse -Force|ForEach-Object {$_.FullName.Substring($source.Length+1).Replace('\','/')})
if(@(Compare-Object (@($expected | ForEach-Object {$_})+@('SHA256.txt')) $actual).Count){throw 'Notice companion contains unreviewed files'}
if((Get-FileHash -LiteralPath (Join-Path $root 'LICENSE')).Hash -ne (Get-FileHash -LiteralPath (Join-Path $source 'LICENSE')).Hash){throw 'Project license mismatch'}
if($ArtifactDirectory){
 $base=(Resolve-Path -LiteralPath (Join-Path $root 'ci-output')).Path
 $artifact=(Resolve-Path -LiteralPath $ArtifactDirectory).Path
 if(!$artifact.StartsWith($base+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Artifact path outside CI'}
 $out=Join-Path $artifact 'third-party'
 if(Test-Path -LiteralPath $out){throw 'Release notices already exist'}
 New-Item -ItemType Directory -Path $out|Out-Null
 foreach($rel in $actual){
  $dest=Join-Path $out $rel
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest)|Out-Null
  $f=Join-Path $source $rel
  Copy-Item -LiteralPath $f -Destination $dest
  if((Get-FileHash -LiteralPath $f).Hash -ne (Get-FileHash -LiteralPath $dest).Hash){throw 'Notice copy mismatch'}
 }
}
Write-Output "RELEASE NOTICES PASS ($($actual.Count) files)"
