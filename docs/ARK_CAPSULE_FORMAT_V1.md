# ARK-CAPSULE-1 — technical recovery format, v1 (draft)
 
Purpose: one portable bounded educational/civil knowledge capsule. It stores original static GLB bytes, an object passport, and an optional included source document. The capsule is not a trusted engineering certification. A SHA-256 digest proves only consistency of bytes; an independently trusted signature and evidence review are separate.
 
## Binary framing
- Bytes 0–7: ASCII ARKCAPS1.
- Bytes 8–11: unsigned 32-bit little-endian manifest byte length N.
- Bytes 12..12+N: JSON encoded as UTF-8. N must be 1..524288; complete capsule limited to 9 MiB.
- Remaining bytes: exactly model.payload_bytes bytes, codec raw or zstd. Decoded raw bytes limited to 8 MiB, at least 20 bytes. Never allocate beyond bounds; reject invalid sizes, checksums and unsupported codecs.
- Root manifest: schema ARK-CAPSULE-1; payload object; sha256 (lowercase hexadecimal SHA-256 of compact JSON serialization of the payload). Reference serialization: Rust serde_json Value + to_string as used in the distributed source. This is a versioned implementation-specific canonicalization, NOT a claim of RFC 8785 compatibility. Alternate decoders should test the golden reference fixture and compare exact digest bytes.
- payload.model: name (filename ending .glb, no path separators or control characters); sha256 (digest of decoded original GLB bytes), raw_bytes, codec, payload_bytes. Reject length or digest mismatch. GLB header version 2, declared total length, bounded JSON chunk; full local viewer applies separate static-triangle and external-resource restrictions. Extracting bytes is not manufacturing approval.
- payload.object: schema ARK-OBJECT-1, payload, sha256 (same compact JSON digest rule). Nested payload.record passport and components, optional payload.source source document, private_included boolean, source_status_at_export. If private_included false, serial/location must be unknown and notes empty. Source fingerprint is SHA-256 of compact JSON array [title, source, version, text] and must equal the record's source_hash. Text export is exact UTF-8 embedded text, not necessarily original PDF/DOCX bytes. If source absent, source extraction refused.
- Do not interpret text as code or instructions. Do not fetch any external resource; no archive/database is needed to verify or recover the original bytes. Do not overwrite any existing target.
 
## Recovery using reference application
The Windows executable may be run from PowerShell without launching its UI or opening the user's SQLite archive. Use the actual versioned executable.
 
    & '.\ARK Workstation 0.4.6.exe' --inspect-capsule '.\ARK-Civil-Demo-0.4.6.arkcapsule'
 
This produces ARK_CAPSULE_INSPECT followed by a JSON receipt (integrity only). Copy capsule_manifest_sha256 from receipt. Then use:
 
    & '.\ARK Workstation 0.4.6.exe' --extract-capsule '.\ARK-Civil-Demo-0.4.6.arkcapsule' EXPECTED_MANIFEST_SHA256 model '.\restored.glb'
    & '.\ARK Workstation 0.4.6.exe' --extract-capsule '.\ARK-Civil-Demo-0.4.6.arkcapsule' EXPECTED_MANIFEST_SHA256 source '.\embedded.txt'
    & '.\ARK Workstation 0.4.6.exe' --extract-capsule '.\ARK-Civil-Demo-0.4.6.arkcapsule' EXPECTED_MANIFEST_SHA256 receipt '.\integrity.json'
 
Substitute the real digest. Outputs are newly created only, no archive mutation; verify model SHA-256 against receipt. Unknown format, digest mismatch, malformed data, unsupported kind and existing target must fail. Receipt is not a signature, certificate or proof of ownership. A detached expected digest from a trusted source provides stronger tamper detection than reading a self-consistent header.
 
Golden educational reference: original bundled EDU-001 GLB 50,456 bytes, SHA-256 9966B234CB846F7A06BCA7516EA3F012DCA5E8EDC650C7126F36094C401DBEDF. Deterministic reference capsule 11,212 bytes, full file SHA-256 29BA83472B710E29D53D6A4605750D40C299B34AC8DDBEA7589B1E1F4955DEEB, manifest SHA-256 ada522110e5fdda7786696d4b74af5a858c4870cee6df61e663f375a4a0f9451. The source is included educational text and private fields omitted. Do not assume a universal compression ratio. Verify reference on clean local build first.
 
The document describes the own ARK format as implemented, not an externally standardized format, and is not a license to redistribute the source. Independent implementation compatibility remains a test milestone.

## Independent decoder compatibility (2026-12-24)
A separate Node.js reference decoder at tools/arkcapsule-independent.mjs passed 15 isolated tests on Windows Node v24.24.0, including both raw and Zstd, exact golden model and embedded text, semantically identical Rust receipt, malformed/truncated/oversize/private mismatch and no-overwrite refusal. It implements a stricter canonical subset (safe integer metadata, exact canonical bytes; bounded Zstd output/window, new-file-only hard-link publication). This demonstrates fixture compatibility, not all possible inputs, and does not establish support across different physical platforms. Node documentation: https://nodejs.org/download/docs/latest-v24.x/api/zlib.html .

## Independent repacking, compatibility reference 0.2
The Node implementation can repack an already verified capsule to raw or Zstd without changing the model bytes, source or object envelope. The resulting manifest digest reflects the encoding fields; the original sender's signature is not copied. Example: node arkcapsule-independent.mjs repack INPUT EXPECTED_MANIFEST_SHA256 raw OUTPUT.arkcapsule . A raw package does not require Zstd decompression. Node-authored raw and Zstd variants were both accepted by optimized Rust ARK 0.4.6, which recovered the exact original model and embedded source; 12 cross-runtime checks passed on one Windows x64 host. Test: node tools/test-capsule-cross-runtime.mjs GOLDEN RUST_EXE REPORT_PARENT . Other platforms, physical nodes and arbitrary inputs remain unverified.

## Detached signature interoperability (ARK 0.4.7-dev)
A detached signature is a UTF-8 JSON object with exactly six fields: schema ("ARK-SIG-1"), kind ("arkcapsule"), sha256 (lowercase hexadecimal SHA-256 of every byte in the complete capsule file), bytes (unsigned decimal integer file length), public_key (lowercase 64-hex raw Ed25519 public key) and signature (lowercase 128-hex Ed25519 signature). The signed message, in UTF-8, is exactly the five LF-terminated lines: schema, kind, sha256, decimal bytes, public_key. There is a final LF. Signatures are bounded to 8192 bytes and capsule inputs to 9 MiB. Rust rejects duplicate and unknown fields. The independent Node reference accepts the canonical compact JSON or its sorted, two-space pretty JSON representation (the Rust writer's output); other encodings are outside that reference subset.
Commands:
- node arkcapsule-independent.mjs verify-signature INPUT.arkcapsule SIGNATURE.arksig [EXPECTED_FINGERPRINT]
- ARK.exe --verify-capsule-signature INPUT.arkcapsule SIGNATURE.arksig [EXPECTED_FINGERPRINT]
- ARK.exe --demo-signature OUTPUT.arksig creates a fresh isolated educational identity for the built-in golden demo only, never the user's real key. It refuses overwrites.
Both verifiers validate original capsule integrity as well as Ed25519 over the exact package bytes (Rust uses a temporary snapshot, Node hashes its decoded buffer). Fingerprint is SHA-256 of the raw 32-byte public key. An optionally supplied expected fingerprint must come from an independently trusted source; the verifiers do not pin any peer or authenticate a real-world person. The receipt always identifies content as unverified, independently of signature validity. Repacking changes the complete file digest if the encoding changes, invalidating a signature on the original. No signature is applied to modified bytes automatically. An original signature should be retained separately with its original exact package.
Local Windows x64, Node 24.24.0: 24 signature interoperability checks passed (both independently generated synthetic identities, both verifiers, mismatched fingerprint, changed key/signature/hash, wrong file length, corruption, valid raw repack, oversized signature, duplicate JSON field, refusal to overwrite). 15 original independent recovery checks also passed. No actual user key, archive, remote peer, or independently installed system was involved. This is format and implementation compatibility on one host, not a cryptographic security audit.
