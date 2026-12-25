<p align="center"><b>ARK</b><br>Autonomous Repository of Knowledge</p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.sv.md">Svenska</a></p>

# ARK — Autonomous Repository of Knowledge

**Keep technical knowledge alive, independent of the cloud.**

ARK is an offline-first technical knowledge platform designed to preserve, inspect, recover and share technical documentation, original 3D models and the evidence behind them. It is intended for civil engineering education, workshops, research, remote expeditions and future autonomous habitats.

A technical document alone is rarely enough. ARK connects the source, revision, 3D model, procedures, verification history, and observations in a portable knowledge capsule. A recipient can inspect the contents locally, without a permanent Internet connection or dependence on a central server.

**Status:** Windows x64 technical preview 0.5.1, approved for public distribution. [Download the release](https://github.com/r2bb1tDev/ARK/releases/tag/v0.5.1). Native verification passed; an earlier fresh hosted Windows profile passed installation, upgrade, startup and default uninstall with synthetic SQLite/file retention. The 4.86 MB compact setup was built from exact CI bytes and its ARK updater signature was independently verified. Not Authenticode-signed; live signed upgrade, independent physical devices, disconnected clean-OS acceptance and physical optics remain unverified. This is not a certified industrial system.

## Architecture and capabilities

| Module | What it does |
|---|---|
| Workstation | Local SQLite/FTS archive, document originals, searchable knowledge records, equipment passports, review queue, inventory and journal. |
| Vault | Lossless content-defined deduplication and Zstandard compression, SHA-256 integrity checks, backup and exact-byte recovery. Savings vary with the data; no universal compression ratio is promised. |
| Capsules / Noosphere | Portable packages with exact originals, provenance, independent readers, Ed25519 signatures, explicit trusted fingerprints and manual exchange. TLS 1.3 exchange has been tested between processes on one computer, not yet across independent physical devices. |
| Technical Atlas | Interactive static GLB models, individual elements, rotation, zoom, exploded views and links to the source. |
| Pocket | Standalone offline HTML viewer and local capsule library; observations and measurements can be exported for review. No cloud account is required. Native mobile packaging and cross-device acceptance remain ahead. |
| Core | Local catalogue pilot, CLI and loopback HTTP, role-based access and signed indexes. Not an enterprise production deployment. |
| HoloStation | A modular display station with synchronized model output, calibration, an interactive assembly guide and downloadable printable educational support geometry (STL/3MF). |
| CAL-001 | An original three-part educational sample with dimension-checked digital geometry and source data. Physical manufacturing and measurement remain unverified. |

## How to use ARK

1. Open a self-contained educational capsule without importing into your personal archive.
2. Inspect its source, revision, original model and integrity receipt; verify a signature against a separately known fingerprint.
3. Recover the exact original bytes using Workstation or the independent Node reader.
4. Open the same capsule in Pocket; explore the geometry, record actual observations and export a note for review.
5. Where appropriate, export the separate CAL-001 educational STL files. They are noncritical demonstration parts, not certified production drawings.
6. Exchange a selected capsule manually with another authorized node. Keep independent backup copies.

## HoloStation — from a screen to spatial visualization

ARK separates three distinct technologies. The budget P0 prototype uses transparent reflection; the AIRR P1 experiment seeks a real **planar aerial image** using optics. Neither is free-space volumetric holography. True multi-view volumetric visualization is a long-term research objective, not a feature proven by the current software.

The station's intent is to let people adapt its size, inspect its assembly, print applicable supports, calibrate the image and control ARK's visual modules. Software models and simulations are available; physical optics, gesture sensing and optical performance still require experiments. No laser-based or hazardous optical experiment is required by the preview.

## Build and verification

Windows x64: Rust, MSVC build tools, Node.js 24 (including built-in Zstd), Microsoft WebView2 Runtime and PowerShell. Use versions pinned in the build workflow.

```powershell
pwsh -File tools/ci-check.ps1
```

With a complete local Cargo cache add `-Offline`. The current 0.4.35 local build passed the native and independent-format checks, including 57 Rust tests and 327 native UI checks, exact CAL-001 export, synthetic Pocket observation compatibility, recovery and local TLS exchange. These checks are not an external security audit, real-device optical acceptance or certification.

The compact preview does not require external AI services or a GitHub account. Installing prerequisites may require the Internet. Windows x64 is the locally verified platform; other platforms are not claimed.

## Documentation

- [First-run guide (Russian)](ARK_FIRST_RUN_RU.md)
- [ARK capsule format](docs/ARK_CAPSULE_FORMAT_V1.md)
- [Pocket observation format](docs/ARK_POCKET_NOTE_FORMAT_V1.md)
- [Pocket guide (Russian)](ARK-Pocket-P1/README_RU.md)
- [Core guide (Russian)](ARK-Core-P0/README_RU.md)

## Roadmap

- **0.5.0:** first honest technical preview, release documentation, source and binary notices, recovery and independent-device validation where available.
- **Next:** improve portable knowledge exchange, reproducible deployment, verified observational workflows and practical station assembly.
- **Research:** low-cost aerial images, better viewing geometry, accessibility, optional hands-free controls and eventually multi-view spatial display. Results will be measured and published only when verified.
- **Long term:** autonomous local knowledge networks for education, research and isolated civil infrastructure, including remote and future space habitats.

## Security, privacy and limitations

Local data remains local until the user explicitly selects exchange. A checksum, signature or source link is evidence of integrity/provenance, not evidence that a claim is true or a component is safe. Keep independent backups. Do not rely on this preview for irreplaceable information, safety-critical manufacturing, weapons, or unsupervised control.

GitHub is intended for source, releases and CI, not as the required permanent storage or server for ARK nodes.

## License

Original ARK software: [Apache-2.0](LICENSE), subject to the [license scope](LICENSE_SCOPE.md) and [NOTICE](NOTICE). Third-party software, including embedded fzstd, retains its original terms. User data is not licensed by ARK. The final release-specific notices and asset provenance are being reviewed.

ARK is an independent project. Its original branding and software are distinct from fictional universes that inspired the concept.

- [Release candidate notes](docs/RELEASE_NOTES.md)
- [Asset provenance](docs/ASSET_PROVENANCE.md)
- [Release notices](third-party/README.md)
