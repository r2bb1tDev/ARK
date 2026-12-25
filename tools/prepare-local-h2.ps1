param([Parameter(Mandatory=$true)][string]$ProviderDirectory,[Parameter(Mandatory=$true)][string]$OutputDirectory)
$ErrorActionPreference='Stop'
$source=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$provider=(Resolve-Path -LiteralPath $ProviderDirectory).Path
$stage=[IO.Path]::GetFullPath($OutputDirectory)
$parent=Split-Path -Parent $source
$prefix=$parent+[IO.Path]::DirectorySeparatorChar
if(!$stage.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase) -or $stage.StartsWith($source+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase) -or $stage -eq $source){throw 'Stage must be a fresh sibling under the source parent'}
if(Test-Path -LiteralPath $stage){throw 'Gesture stage already exists'}
$files=[ordered]@{
 'package/vision_bundle.mjs'='40F4123DFCD75CFA58ADD046919CC6F52FDE66F009FF582997C09BA54C6BA27C'
 'package/wasm/vision_wasm_internal.js'='4A97E2520BA506C680ECD6BA6ACFB146888AFA0E2746D57F205352BC6EBB82EB'
 'package/wasm/vision_wasm_internal.wasm'='F00EC4731FAA23B3E714D00E88D4D10E2DF5C0A427D3A2B4AE6E3526FDD14EF7'
 'package/wasm/vision_wasm_nosimd_internal.js'='927DEF7B465C51B86E4B3060F93646ACA4E27121F4B8FC0483786E407EA9CF1F'
 'package/wasm/vision_wasm_nosimd_internal.wasm'='3821EA9B1F7FB8C549EF2A064EF5C85750BF375C545A49FD6EEA0DF44A95F1F4'
 'hand_landmarker.task'='FBC2A30080C3C557093B5DDFC334698132EB341044CCEE322CCF8BCF3607CDE1'
 
 'APACHE-LICENSE.txt'='8707EEF0533987EFC5B155D64761EEB6E20793F50B9BD1A68DAD1CF4719D0ED8'
}
foreach($relative in $files.Keys){$p=Join-Path $provider $relative;if((Get-FileHash -LiteralPath $p).Hash -ne $files[$relative]){throw "Provider hash differs: $relative"}}
New-Item -ItemType Directory -Path $stage|Out-Null
$manifestPath=Join-Path $source 'SOURCE_SHA256.txt'
$seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach($line in Get-Content -LiteralPath $manifestPath){
 if($line -notmatch '^([A-F0-9]{64})  ([A-Za-z0-9_./+-]+)$'){throw "Invalid source inventory"}
 $digest=$Matches[1];$relative=$Matches[2];if($relative -split '/' -contains '..' -or $relative.StartsWith('/') -or !$seen.Add($relative)){throw 'Unsafe or duplicate source entry'}
 $from=(Resolve-Path -LiteralPath (Join-Path $source $relative)).Path
 if(!$from.StartsWith($source+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase) -or (Get-FileHash -LiteralPath $from).Hash -ne $digest){throw "Source entry mismatch: $relative"}
 $to=Join-Path $stage $relative;New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to)|Out-Null;Copy-Item -LiteralPath $from -Destination $to
}

$target=Join-Path $stage 'frontend/gesture-provider'
New-Item -ItemType Directory -Path (Join-Path $target 'wasm') -Force|Out-Null
foreach($relative in $files.Keys){$out=$relative -replace '^package/','';Copy-Item -LiteralPath (Join-Path $provider $relative) -Destination (Join-Path $target $out)}
$utf=[Text.UTF8Encoding]::new($false)
$manifest=@{schema='ARK-GESTURE-PROVIDER-1';version='0.10.21';model_sha256=$files['hand_landmarker.task'].ToLowerInvariant();qa_sample=$false;scope='Local technical preview; no camera automatically activated; no publication'}|ConvertTo-Json -Compress
[IO.File]::WriteAllText((Join-Path $target 'manifest.json'),$manifest,$utf)
$notice=@"
MediaPipe Tasks Vision @mediapipe/tasks-vision 0.10.21 (Google), Apache-2.0 according to package.json.
Source: https://www.npmjs.com/package/@mediapipe/tasks-vision/v/0.10.21
Upstream: https://github.com/google-ai-edge/mediapipe
HandLandmarker Full model provenance: https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full
Official model SHA-256: $($files['hand_landmarker.task'])
Apache-2.0 text included. This is a local technical preview, not a completed redistribution/third-party notices audit.
No private QA image is included.
No camera is started automatically. Model and runtime are local with network restricted by application policy.
"@
[IO.File]::WriteAllText((Join-Path $target 'ARK-PROVIDER-NOTICE.txt'),$notice,$utf)
if((Test-Path -LiteralPath (Join-Path $target 'hand_model.png'))){throw 'Private QA sample must not enter local packaged variant'}
$config=Join-Path $stage 'src-tauri/tauri.conf.json';$s=[IO.File]::ReadAllText($config);$anchor="script-src 'self'; img-src 'self' data:;";if(!$s.Contains($anchor)){throw 'CSP anchor missing'}
$s=$s.Replace($anchor,"script-src 'self' 'wasm-unsafe-eval'; media-src 'self' blob:; img-src 'self' data:;")
[IO.File]::WriteAllText($config,$s,$utf)
# Stage inventory is distinct from the original compact source manifest.
$stageRows=Get-ChildItem -LiteralPath $stage -Recurse -File | ForEach-Object { $r=$_.FullName.Substring($stage.Length+1).Replace('\','/'); "$( (Get-FileHash -LiteralPath $_.FullName).Hash)  $r" } | Sort-Object
[IO.File]::WriteAllLines((Join-Path $stage 'SOURCE_SHA256.txt'),[string[]]$stageRows,$utf)
"GESTURE_STAGE=$stage"
"PROVIDER_BYTES=$((Get-ChildItem -LiteralPath $target -Recurse -File|Measure-Object -Property Length -Sum).Sum)"
