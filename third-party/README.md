# ARK release notices companion — review candidate

For ARK Workstation 0.4.35 / Windows x64, locked dependency inventory. This locally prepared review bundle includes the project's selected Apache-2.0 license, exact upstream license texts, conservative nested notices (including potentially non-linked platform fixtures), and five exact MPL source archives. It is not a legal opinion, definitive linked-crate audit or permission to publish.

- THIRD_PARTY_NOTICES.md and INDEX.json: exact target dependency inventory and original license text references. This historical draft predates the Apache-2.0 choice.
- NESTED_INDEX.json and nested-notices/: eight additional cached nested source notices preserved byte-for-byte, including regex Unicode tables, ring, Zstandard, sqlcipher and rfd. The latter two platform/feature entries are conservative; no claim that these compile into the Windows executable.
- mpl-sources/: exact unmodified registry source archives matching Cargo.lock.
- LICENSE, NOTICE and LICENSE_SCOPE.md: original project license decision and scope.
- SHA256.txt: exact checksums for every companion file other than the manifest itself.

Do not relicense third-party work or distribute WebView2 Runtime or optional hand-tracking SDK/model without separate review. Final release contents, rights and source accessibility must be reviewed before distribution.