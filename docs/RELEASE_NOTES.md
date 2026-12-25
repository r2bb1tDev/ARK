# ARK technical preview — release notes

**Historical 0.5.0 candidate notes (superseded by the dated verification records below).** This candidate packages the locally verified 0.4.35 functionality with multilingual release documentation, explicit source provenance, and a checksummed dependency-notice companion. The final candidate requires the complete Windows verification workflow. The 0.4.35 evidence is not evidence that 0.5.0 passed.

- Offline technical archive, original 3D atlas, portable signed knowledge capsules, exact-byte recovery, local Core pilot, independent Pocket reader, and HoloStation program modules.
- CAL-001 educational digital geometry and observations; physical printing and measurement unverified.
- Three repository languages: English, Russian, Swedish.
- Apache-2.0 for original software; preserved third-party licensing and MPL source archives. See [asset provenance](ASSET_PROVENANCE.md) and [notices](../third-party/README.md).
- Windows x64; unsigned preview, WebView2 Runtime required. Separate-device deployment and physical AIRR image are not yet established. No claim of true volumetric holography or engineering certification.

## Русский

Первый технический кандидат 0.5.0 ещё не собран и не опубликован. Он объединяет проверенный программный функционал 0.4.35 с трёхъязычной документацией, происхождением активов и проверяемым комплектом сторонних лицензий. Перед выпуском нужна полная проверка Windows. Физические образцы, воздушное изображение, объёмная голография и независимое развёртывание не подтверждены. Требуется WebView2 Runtime; сборка не подписана. Собственный код Apache-2.0; сторонние лицензии сохранены.

## Svenska

Den första tekniska kandidaten 0.5.0 har ännu inte byggts eller publicerats. Den kombinerar funktionerna i lokalt verifierade 0.4.35 med trespråkig dokumentation, dokumenterat materialursprung och kontrollerbar licensinformation. Windows-verifiering krävs före publicering. Fysiska modeller, luftbilder, volymetriska hologram och installation på separata enheter är ännu inte verifierade. WebView2 Runtime krävs; programmet är osignerat. Egen kod omfattas av Apache-2.0; tredjepartslicenser bevaras.

## ARK 0.5.1 — development candidate
This branch adds an optional, manually requested update channel to the verified 0.5.0 core. The public channel is deliberately disabled in unsigned development builds. A real update requires a separately controlled publisher key, signed version-bound package, and an authorized release feed. No user archive or peer identity is sent to GitHub. Not yet native-verified or released.

Русский: добавлена отдельная разработка обновлений с проверкой подписанной версии; публичный канал отключён до проверки и разрешения на выпуск.

Svenska: en separat utvecklingskandidat med manuella uppdateringar och versionsbunden signaturkontroll; den offentliga kanalen är avstängd tills verifiering och publiceringsbeslut.

- Development candidate: MECH-001, four-part original civil educational pivot, read-only capsule and trilingual source; native verification pending.

- H2: camera-free interactive gesture rehearsal using the same clutch as real tracking, mirrored to local display; local optional staging validates pinned SDK, both WASM variants and model before import. Native and live-camera verification pending.

- Offline node contact cards: independently verifiable Ed25519 proof of possession, no private metadata, separate fingerprint confirmation and explicit local pin; native tests pending.

## 2026-12-25 18:25 — release acceptance only, no production key
- The 0.5.1 private CI candidate a65d68d passed all configured native verification, exact artifact and 239 manifest-listed files checked; local NSIS 4,795,632 bytes SHA-256 2A060AA954318D97B23D0F16B93671100DC703F33EA87E5879595536BECA1B03. It is not Authenticode-signed or installed.
- tools/test-release-signing-disposable.mjs exercised the actual Tauri CLI with ephemeral test-only keys and a non-executable synthetic file. Independent Node Ed25519 verification accepted the valid signature and rejected modified bytes, wrong key, different announced version, missing signed version, and forged trusted comment. Private keys removed; public-only fixture tools/release-signature-test.json. The production plugin's actual offline Update::verify test is added and awaits CI; it uses mock runtime, no network/installer or vault.
- Optional one-shot hosted Windows install-acceptance job tests previously verified 0.5.0 and 0.5.1 binaries on a fresh runner profile. It reconstructs separate compact NSIS installers from exact source commits and verified artifacts (not the same local setup-byte hash), checks installed binaries, real initial SQLite startup, synthetic journal/file retention during silent /UPDATE and default uninstall. No user machine changes, no release publication, no offline-network disconnection, production signing, or physical second-device claim. The job depends on the earlier private GitHub artifacts being retained; run only as explicitly selected.

## 2026-12-25 18:49 — native signature and installer acceptance
- Private GitHub Actions run 51822016791, commit b43af111f02414a88931b1738666749918418cbf: both jobs SUCCESS. Verify job 160210968272: 18m35s, 62 Rust tests passed, 1 ignored, actual updater verification test included. Positive Tauri CLI signature and adversarial fixture checks, version-bound signature, downgrade protection, 236 notice files.
- Install job 160210967845: 1m18s. Reconstructed NSIS packages, exact retained 0.5.0 and 0.5.1 application binaries; automated fresh hosted Windows profile. Package 0.5.0 4369221 bytes SHA256 6A50D87ED6385FCF196E91F452E577B53416280589E766F000A8D4EB5735869A; package 0.5.1 4801249 bytes SHA256 EAE13AC99A8E65A2B579F146DBE165D1D634C074D6422F3B50AA91349F9198D5. Actual installed EXE checked; initial SQLite startup, synthetic journal and separate file survived silent /UPDATE, normal startup and default uninstall; integrity_check=ok. Different installer hashes from local copies, same exact application payloads.
- Not a disconnected clean OS, independent physical node test, Authenticode signature, production-key signed GitHub download, or release publication. The local 0.5.1 installer remains untouched.
- Disclosure review of seven private branch commits and current 446 tracked paths: no history-only paths; no SQLite/DB, .env, private credential/key file formats, or matched owner personal email/profile path/private key/token patterns in project text (not a comprehensive secret scan; third-party license text and lockfile excluded from this specific search). Asset rights, CI log exposure and production key custody remain explicit gates.

## 2026-12-25 19:10 — release preparation tooling
- Added offline feed staging tool with independent checks of owner public-key fingerprint, version-bound Tauri signature (including trusted comment), verified exact compact installer SHA-256, canonical GitHub URL and non-overwriting local output. Synthetic fixture validation passes; no real release or production key.
- Explicit private CI workflow input for owner **public** key + independent fingerprint. The native CLI receipt verifies whether the build is enabled and reports only the compiled public-key fingerprint. Default preview disabled; separate artifact names distinguish builds. No private key in CI. Native compilation and actual release-enabled build remain pending.
- Physical two-device testing explicitly deferred by owner until the second PC is available. The digital loopback and hosted Windows acceptance evidence remain separate. No claim of independent physical exchange or production signed upgrade.

## 2026-12-25 — full offline 0.5.1 installer
- Prepared a standalone compact-independent offline NSIS setup from exact verified 0.5.1 application commit a65d68dbd1712ca2e6d726d1fb5396565c56b6b8 (separate detached clean worktree, no patch/recompile). Exact EXE SHA-256 66AFB09BAD695581F682EF2AA62529B21ECC67B06217087CF16AAA7F8795857D, installed binary provenance retained.
- ARK-0.5.1-windows-x64-offline-setup.exe: 303891062 bytes (289.81 MiB), SHA-256 4E4B0D0FF66AEBAA4ABA4318E73D3318074BB5CE279DBD961FAB92830613717E; ProductVersion 0.5.1, Authenticode NotSigned. Local staging only; not run.
- Bundled official standalone WebView2 Runtime installer: 295200992 bytes, SHA-256 3676000D661EF2532B384D985C4E508862F3F7C0426A9E7C66895C28D9F0C8AC, Authenticode Valid, Microsoft Corporation, ProductVersion 1.3.329.19. Deployment reference: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution ; applicable Microsoft terms remain separate, not Apache-2.0. No permission to distribute or publish runtime inferred.
- This is packaging evidence, not actual first installation on a clean disconnected Windows system. The compact installer remains the preferred small package for systems with WebView2 already installed. No user's live archive or software touched.

## 2026-12-25 — owner-key signed technical preview 0.5.1
- Private Windows verification [run #5](https://github.com/r2bb1tDev/ARK/actions/runs/51828479348), exact source commit 2272520f4475914a3f6c88e4a3d7a106ccab81ba, SUCCESS (18m11s). Artifact 17865497614, ZIP 6,795,261 bytes, SHA-256 fc45b13f98161f0ab20e988ca9fb647f3250ceb3d062e3430f7dc32de1a63651; every one of 240 manifest-listed files verified. Application EXE 17,038,848 bytes SHA-256 96e4894e6aec9333cccf6447c8ae04e2ee27b4c960dcb4c478ea84ff999071e1. Native receipt: version 0.5.1, updates enabled, automatic_network=false, expected publisher fingerprint c097c7ecc0125b6d28babb40094f7f27f83b9e9150f12a3ae9ab3475618d1ab5.
- Exact CI binary packaged without patching or recompiling. Compact setup 4,855,252 bytes, SHA-256 46d4bc8e034760d0c634f1a537dbf688f0fb5df0060f88686de3569e2aed5a56. Tauri version-bound detached update signature generated with the owner-controlled encrypted signing key; independent offline verification of original bytes, public key and signed version succeeded. Local stage contains setup, signature, latest.json and SHA256.txt; original package SHA unchanged. Not Authenticode signed. No installer executed on owner's PC, no public feed/release or live signed upgrade.
- Disclosure review: all five private workflow run log archives available (20 text entries, 646,602 characters total); no matches for targeted personal-profile/email, private-key markers or common credential/token patterns. This targeted scan is not an exhaustive security or license audit. Public release still requires explicit owner authorization and asset rights confirmation. Independent physical and disconnected clean-OS tests remain separate; physical HoloStation optics are research.
- RU: подписанный пакет обновлений 0.5.1 подготовлен и независимо проверен; публичного выпуска, подписи Authenticode и реального обновления через GitHub пока нет.
- SV: det signerade uppdateringspaketet 0.5.1 är förberett och oberoende verifierat. Ingen offentlig version, Authenticode-signatur eller verklig uppdatering via GitHub har ännu genomförts.

## 2026-12-25 - public technical preview authorization

Owner approved public distribution of the exact reviewed signed candidate, under Apache-2.0 subject to third-party notices. Binary source commit: 2272520f4475914a3f6c88e4a3d7a106ccab81ba. Later commits change documentation only. The first release is not proof of a real signed upgrade or physical optics.
