param([switch]$Offline,[switch]$DebugBuild,[string]$OutputDirectory='ci-output')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location -LiteralPath $root
& (Join-Path $PSScriptRoot "verify-release-notices.ps1")
$target=[IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
$ciRoot=Join-Path $root 'ci-output';if($target -ne $ciRoot -and !$target.StartsWith($ciRoot+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'CI output must stay under ci-output'}
if(Test-Path -LiteralPath (Join-Path $target 'artifact')){throw 'Use a fresh CI output directory'}
New-Item -ItemType Directory -Force -Path $target | Out-Null
$env:CARGO_BUILD_JOBS='2'
$env:CARGO_TERM_COLOR='never'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$found=Get-Command cargo -ErrorAction SilentlyContinue;$cargo=if($found){$found.Source}else{Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe'};if(!(Test-Path -LiteralPath $cargo)){throw 'Rust Cargo unavailable'}
$flags=@('--locked','--manifest-path','src-tauri/Cargo.toml');if($Offline){$flags=@('--offline')+$flags}
foreach($file in Get-ChildItem -LiteralPath 'frontend' -Filter '*.js' -File){& node --check $file.FullName;if($LASTEXITCODE -ne 0){throw "JS syntax failure ($($file.Name))"}}
& node tools/test-gesture-controller.mjs
if($LASTEXITCODE -ne 0){throw 'Gesture controller test failed'}
& node tools/test-gesture-ui.cjs
if($LASTEXITCODE){throw 'Gesture UI test failed'}
& node tools/test-contact-card.mjs
if($LASTEXITCODE){throw 'Contact card test failed'}
& node tools/test-release-update-ui.cjs
if($LASTEXITCODE -ne 0){throw 'Release update UI test failed'}
& node tools/test-prepare-release-feed.mjs
if($LASTEXITCODE -ne 0){throw 'Release feed staging test failed'}
& $cargo test @flags
if($LASTEXITCODE -ne 0){throw 'Rust tests failed'}
$profile='release';$buildFlags=@('--release')
if($DebugBuild){$profile='debug';$buildFlags=@()}
& $cargo build @flags @buildFlags
if($LASTEXITCODE -ne 0){throw 'Native build failed'}
$targetRoot=if($env:CARGO_TARGET_DIR){[IO.Path]::GetFullPath($env:CARGO_TARGET_DIR)}else{Join-Path $root 'src-tauri/target'};$exe=(Resolve-Path (Join-Path $targetRoot "$profile/ark-workstation.exe")).Path
function Test-Native([string]$flag,[string]$name){
  $stdout=Join-Path $target "$name.out";$stderr=Join-Path $target "$name.err"
  $p=Start-Process -FilePath $exe -ArgumentList $flag -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
  if(!$p.WaitForExit(180000)){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue;throw "Native $flag timed out"}
  Get-Content -LiteralPath $stdout,$stderr -Encoding UTF8
  if($p.ExitCode -ne 0){throw "Native $flag failed with exit $($p.ExitCode)"}
}
Test-Native '--release-channel-info' 'release-channel'
$channelRaw=(Get-Content -LiteralPath (Join-Path $target 'release-channel.out') -Raw).Trim() -replace '^ARK_RELEASE_CHANNEL ',''
$channel=$channelRaw|ConvertFrom-Json
$expectEnabled=$env:ARK_ENABLE_PUBLIC_UPDATES -ceq 'yes'
if($channel.schema -ne 'ARK-RELEASE-CHANNEL-1' -or $channel.enabled -ne $expectEnabled -or $channel.automatic_network -ne $false){throw 'Release channel receipt mismatch'}
if($expectEnabled -and (!$env:ARK_EXPECTED_PUBLISHER_FINGERPRINT -or $channel.publisher_fingerprint -cne $env:ARK_EXPECTED_PUBLISHER_FINGERPRINT)){throw 'Embedded publisher fingerprint mismatch'}
if(!$expectEnabled -and $channel.publisher_fingerprint){throw 'Unexpected publisher key in preview'}
Test-Native '--self-check' 'vault'
Test-Native '--node-self-check' 'node'
Test-Native '--peer-tls-self-check' 'peer-tls'
Test-Native '--ui-self-check' 'ui'
Test-Native '--holo-lifecycle-check' 'lifecycle'
$fab=Join-Path $target 'fabricator-demo';Test-Native ('--fabricator-demo "'+$fab+'"') 'fabricator';& (Join-Path $PSScriptRoot 'verify-fabricator.ps1') -Directory $fab
if(!(Select-String -LiteralPath (Join-Path $target 'lifecycle.out') -SimpleMatch 'ARK_HOLO_LIFECYCLE PASS main and both local displays destroyed')){throw 'Display lifecycle success marker missing'}
$version=(Get-Content 'src-tauri/tauri.conf.json' -Raw | ConvertFrom-Json).version
$artifact=Join-Path $target 'artifact'
New-Item -ItemType Directory -Path $artifact|Out-Null
[IO.File]::WriteAllText((Join-Path $artifact 'release-channel.json'),$channelRaw+[Environment]::NewLine,[Text.UTF8Encoding]::new($false))
$name="ARK Workstation $version.exe"
Copy-Item -LiteralPath $exe -Destination (Join-Path $artifact $name)
$demoName='ARK-Civil-Demo.arkcapsule';$demoPath=Join-Path $artifact $demoName
Test-Native ('--demo-capsule "'+$demoPath+'"') 'demo'
if(!(Test-Path -LiteralPath $demoPath)){throw 'Demo capsule missing'}
$recover=Join-Path $target 'recovered-edu.glb'
Test-Native ('--inspect-capsule "'+$demoPath+'"') 'recover-inspect'
$receipt=(Get-Content -LiteralPath (Join-Path $target 'recover-inspect.out') -Raw).Trim() -replace '^ARK_CAPSULE_INSPECT ',''
$r=$receipt|ConvertFrom-Json
if($r.integrity -ne 'VERIFIED_BYTES_ONLY' -or $r.content_trust -ne 'UNVERIFIED_CONTENT'){throw 'Invalid capsule receipt'}
Test-Native ('--extract-capsule "'+$demoPath+'" '+$r.capsule_manifest_sha256+' model "'+$recover+'"') 'recover-model'
if((Get-FileHash -LiteralPath $recover).Hash -ne $r.model_sha256.ToUpperInvariant()){throw 'Recovered original hash mismatch'}
$source=Join-Path $target 'recovered-embedded.txt'
Test-Native ('--extract-capsule "'+$demoPath+'" '+$r.capsule_manifest_sha256+' source "'+$source+'"') 'recover-source'
if((Get-FileHash -LiteralPath $source).Hash -ne $r.embedded_source_text_sha256.ToUpperInvariant()){throw 'Recovered embedded text hash mismatch'}
function Test-Reject([string]$flag,[string]$name){$p=Start-Process -FilePath $exe -ArgumentList $flag -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $target ($name+'.out')) -RedirectStandardError (Join-Path $target ($name+'.err'));if(!$p.WaitForExit(30000)){Stop-Process -Id $p.Id -ErrorAction SilentlyContinue;throw "Recovery rejection timed out"};if($p.ExitCode -eq 0){throw "Recovery unexpectedly accepted $name"}}
Test-Reject ('--extract-capsule "'+$demoPath+'" wrong model "'+(Join-Path $target 'must-not-exist.glb')+'"') 'recover-wrong-digest'
Test-Reject ('--extract-capsule "'+$demoPath+'" '+$r.capsule_manifest_sha256+' model "'+$recover+'"') 'recover-overwrite'
if(Test-Path -LiteralPath (Join-Path $target 'must-not-exist.glb')){throw 'Wrong digest created file'}
Write-Output 'CAPSULE RECOVERY CLI PASS exact originals and rejection checks'
& node tools/test-independent-capsule-reader.mjs $demoPath $target
if($LASTEXITCODE -ne 0){throw 'Independent reader test failed'}
& node tools/test-capsule-cross-runtime.mjs $demoPath $exe $target
if($LASTEXITCODE -ne 0){throw 'Cross-runtime capsule test failed'}
& node tools/test-capsule-signature.mjs $demoPath $exe $target
if($LASTEXITCODE -ne 0){throw 'Cross-runtime signature test failed'}
Write-Output 'INDEPENDENT SIGNATURE AND RECOVERY PASS'
$pocketRoot=Join-Path $root 'ARK-Pocket-P1'
New-Item -ItemType Directory -Force -Path (Join-Path $pocketRoot 'reports')|Out-Null
& node (Join-Path $pocketRoot 'build.mjs')
if($LASTEXITCODE -ne 0){throw 'Pocket build failed'}
if((Get-FileHash -LiteralPath (Join-Path $pocketRoot 'ARK-Pocket-P1.html')).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root 'frontend/assets/ark-pocket-p1.html')).Hash){throw 'Embedded Pocket stale'}
foreach($script in @('test-pocket.mjs','test-library.mjs','test-zstd-profile.mjs','test-library-cli.mjs')){& node (Join-Path $pocketRoot $script);if($LASTEXITCODE -ne 0){throw "Pocket test failed: $script"}}
$pocketRaw=Join-Path $target 'pocket-demo.arkcapsule';$pocketReader=Join-Path $target 'ARK-Pocket-P1.html'
Test-Native ('--demo-pocket-capsule "'+$pocketRaw+'"') 'pocket-raw'
Test-Native ('--export-pocket-reader "'+$pocketReader+'"') 'pocket-reader'
Test-Reject ('--demo-pocket-capsule "'+$pocketRaw+'"') 'pocket-raw-existing'
Test-Reject ('--export-pocket-reader "'+$pocketReader+'"') 'pocket-reader-existing'
& node tools/test-pocket-native.mjs $demoPath $pocketRaw $pocketReader
if($LASTEXITCODE -ne 0){throw 'Workstation to Pocket compatibility failure'}
Write-Output 'WORKSTATION TO POCKET PASS'
& node tools/test-pocket-note-native.mjs $demoPath $pocketRaw $exe
if($LASTEXITCODE -ne 0){throw 'Pocket observation cross-runtime test failed'}
& node (Join-Path $pocketRoot 'test-calibration.mjs') $exe
if($LASTEXITCODE -ne 0){throw 'CAL-001 Pocket to Workstation compatibility failure'}
Write-Output 'POCKET OBSERVATION NATIVE VALIDATION PASS'
& node ARK-Core-P0/test-core.mjs
if($LASTEXITCODE -ne 0){throw 'Core local catalogue test failed'}
Test-Native ('--inspect-core-index "'+(Join-Path $root 'ARK-Core-P0/fixtures/ARK-Core-Civil-Demo.arkcoreindex')+'"') 'core-index'
Write-Output 'CORE OFFLINE INDEX AND LOOPBACK PASS'
$historyDemo=Join-Path $target 'ARK-Synthetic-Private-History.json'
Test-Native ('--demo-knowledge-history "'+$historyDemo+'"') 'history-demo'
& node tools/knowledge-history-independent.mjs inspect $historyDemo
if($LASTEXITCODE -ne 0){throw 'Independent private revision chain failed'}
Test-Reject ('--demo-knowledge-history "'+$historyDemo+'"') 'history-no-overwrite'
& node tools/test-revision-compare.cjs
if($LASTEXITCODE -ne 0){throw 'Revision comparison test failed'}
& node tools/test-knowledge-history-independent.mjs
if($LASTEXITCODE -ne 0){throw 'Independent history tamper test failed'}
Write-Output 'PRIVATE HISTORY CROSS-RUNTIME PASS'
$hash=(Get-FileHash -LiteralPath (Join-Path $artifact $name) -Algorithm SHA256).Hash
$demoHash=(Get-FileHash -LiteralPath $demoPath -Algorithm SHA256).Hash
[IO.File]::WriteAllLines((Join-Path $artifact 'SHA256.txt'),[string[]]@("$hash  $name","$demoHash  $demoName"),[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $artifact 'README.txt'),"ARK $version ($profile), unsigned Windows x64 technical preview. Requires WebView2 Runtime. All native self-checks passed on the build host. Includes a deterministic unsigned educational capsule; no private workspace data included. Not an independently verified offline installation or production release."+[Environment]::NewLine,[Text.UTF8Encoding]::new($false))
& (Join-Path $PSScriptRoot 'verify-release-notices.ps1') -ArtifactDirectory $artifact
$all=@(Get-ChildItem -LiteralPath $artifact -File -Recurse -Force|Where-Object {$_.FullName -ne (Join-Path $artifact 'SHA256.txt')}|Sort-Object FullName|ForEach-Object {"$((Get-FileHash -LiteralPath $_.FullName).Hash)  $($_.FullName.Substring($artifact.Length+1).Replace('\','/'))"})
[IO.File]::WriteAllLines((Join-Path $artifact 'SHA256.txt'),[string[]]$all,[Text.UTF8Encoding]::new($false))
Write-Output "CI PASS $version $profile; artifact $artifact"
