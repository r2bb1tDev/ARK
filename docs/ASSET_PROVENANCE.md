# Release asset provenance — 0.4.35 review

This inventory is evidence of project origin and exact-byte checks, not a legal opinion or a blanket assertion of copyright.

| Asset | Evidence | Review |
|---|---|---|
| CAL-001 GLB, three STL, reference text | Source generator tools/generate-cal-001.mjs defines original box geometry and numerical dimensions; GLB identifies ARK CAL-001 as generator. | Original project-generated educational sample; physical manufacturing unverified. |
| EDU-001 GLB | GLB generator metadata “ARK original educational atlas”; 12 named groups, no images or external texture payload; matches independent educational capsule fixtures. Project development record describes original educational stand. | Exact bytes verified; original standalone generator not located in current source tree. No external origin claimed; owner must confirm rights before release. |
| HoloStation diagram and nested kit | Original vector primitives, stand generator, profiles, SCAD/OBJ/STL geometry and checksum manifests within the 19-entry kit. No private identity matches in inspected text entries. | Procedural project assets; separate physical verification required. |
| HoloStation Phone calibration and model PNGs | Matching project HTML built from a local template and EDU-001 geometry. Static PNGs intended as educational display markers. | Exact bytes verified; standalone PNG generation history is not available in the candidate. Confirm rights before release. |
| ARK icon ICO | Exact project asset, independent ARK branding; current application uses it. | Standalone artwork-generation record not located. Confirm rights before release; do not claim independent trademark clearance. |
| Pocket and optical HTML | Local templates, build scripts and embedded project geometry; matching duplicate outputs verified for Pocket, Phone and Lightfield. | Pocket includes vendored MIT fzstd: preserve its original notice; optional external hand-tracking assets excluded. |
| EDU-001 capsules / Core catalogue fixtures | Independent decoding confirms exact educational model and source hashes; private_included=false, serial/location unknown, notes empty, no personal-identity matches in decoded records. Core generator stages educational fixture. | Test keys / signatures not trusted production identity; educational samples only. |
| Documents | Public-facing experimental summaries replace internal personal conversation logs, with original private documentation preserved outside distribution. | Publish only explicit reviewed allowlist. |

## Selected asset SHA-256
- EDU-001 GLB: 9966b234cb846f7a06bca7516ea3f012dca5e8edc650c7126f36094c401dbedf
- CAL-001 GLB: 81f80034502fde0efaebe53f1f6d3b8c7096f10cac65551090ef48bbd64e30a5
- HoloStation diagram: 9c6b8f977d61ad8f98a642d6461d7372bcc6158db2338c1d2d3779e8754d8b08
- HoloStation kit: 76ee9b6a85cb554def6beea63742cc8c423a6f9d822ff22bece64f7ff985b646
- ARK icon: aa10ddab3d1c66fa1c13ebb09d8c51afcdb3e1a7adf4872013276aedc852a3a0

Fonts referenced by system name are not font binaries distributed with the project. Original work and external works are not presumed to have the same license. See LICENSE_SCOPE.md.

**Release gate:** finish author/asset rights confirmation, nested notices and exact release-package checks. Nothing in this inventory authorizes public distribution.

- MECH-001 original procedural educational geometry, generator tools/generate-mech-001.mjs, GLB SHA-256 31cef532826a729c61b39920034890b22fc13723878f272280220beb9947d1a7, source and geometry receipt alongside model. No third-party model; physical validation and manufacturing approval not established.

## 2026-12-25 18:49 — native signature and installer acceptance
- Private GitHub Actions run 51822016791, commit b43af111f02414a88931b1738666749918418cbf: both jobs SUCCESS. Verify job 160210968272: 18m35s, 62 Rust tests passed, 1 ignored, actual updater verification test included. Positive Tauri CLI signature and adversarial fixture checks, version-bound signature, downgrade protection, 236 notice files.
- Install job 160210967845: 1m18s. Reconstructed NSIS packages, exact retained 0.5.0 and 0.5.1 application binaries; automated fresh hosted Windows profile. Package 0.5.0 4369221 bytes SHA256 6A50D87ED6385FCF196E91F452E577B53416280589E766F000A8D4EB5735869A; package 0.5.1 4801249 bytes SHA256 EAE13AC99A8E65A2B579F146DBE165D1D634C074D6422F3B50AA91349F9198D5. Actual installed EXE checked; initial SQLite startup, synthetic journal and separate file survived silent /UPDATE, normal startup and default uninstall; integrity_check=ok. Different installer hashes from local copies, same exact application payloads.
- Not a disconnected clean OS, independent physical node test, Authenticode signature, production-key signed GitHub download, or release publication. The local 0.5.1 installer remains untouched.
- Disclosure review of seven private branch commits and current 446 tracked paths: no history-only paths; no SQLite/DB, .env, private credential/key file formats, or matched owner personal email/profile path/private key/token patterns in project text (not a comprehensive secret scan; third-party license text and lockfile excluded from this specific search). Asset rights, CI log exposure and production key custody remain explicit gates.

## 2026-12-25 — owner-key signed technical preview 0.5.1
- Private Windows verification [run #5](https://github.com/r2bb1tDev/ARK/actions/runs/51828479348), exact source commit 2272520f4475914a3f6c88e4a3d7a106ccab81ba, SUCCESS (18m11s). Artifact 17865497614, ZIP 6,795,261 bytes, SHA-256 fc45b13f98161f0ab20e988ca9fb647f3250ceb3d062e3430f7dc32de1a63651; every one of 240 manifest-listed files verified. Application EXE 17,038,848 bytes SHA-256 96e4894e6aec9333cccf6447c8ae04e2ee27b4c960dcb4c478ea84ff999071e1. Native receipt: version 0.5.1, updates enabled, automatic_network=false, expected publisher fingerprint c097c7ecc0125b6d28babb40094f7f27f83b9e9150f12a3ae9ab3475618d1ab5.
- Exact CI binary packaged without patching or recompiling. Compact setup 4,855,252 bytes, SHA-256 46d4bc8e034760d0c634f1a537dbf688f0fb5df0060f88686de3569e2aed5a56. Tauri version-bound detached update signature generated with the owner-controlled encrypted signing key; independent offline verification of original bytes, public key and signed version succeeded. Local stage contains setup, signature, latest.json and SHA256.txt; original package SHA unchanged. Not Authenticode signed. No installer executed on owner's PC, no public feed/release or live signed upgrade.
- Disclosure review: all five private workflow run log archives available (20 text entries, 646,602 characters total); no matches for targeted personal-profile/email, private-key markers or common credential/token patterns. This targeted scan is not an exhaustive security or license audit. Public release still requires explicit owner authorization and asset rights confirmation. Independent physical and disconnected clean-OS tests remain separate; physical HoloStation optics are research.
- RU: подписанный пакет обновлений 0.5.1 подготовлен и независимо проверен; публичного выпуска, подписи Authenticode и реального обновления через GitHub пока нет.
- SV: det signerade uppdateringspaketet 0.5.1 är förberett och oberoende verifierat. Ingen offentlig version, Authenticode-signatur eller verklig uppdatering via GitHub har ännu genomförts.

## 2026-12-25 - owner authorization

The project owner confirmed distribution rights for EDU-001, the original project icon and both HoloStation Phone test PNGs and approved public distribution of the reviewed 0.5.1 technical preview. This does not constitute independent trademark clearance or an industrial safety certification.
