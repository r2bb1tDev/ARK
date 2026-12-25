# ARK-POCKET-NOTE-1 — personal observation exchange (P2)
An observation is not an authoritative document, approved procedure, technical recommendation, sender identity or physical evidence by itself. A local review queue is independent from registry, source knowledge and shared packages.

## Input
UTF-8 JSON object, exactly these fields (no duplicate/unknown fields):
- schema: "ARK-POCKET-NOTE-1"
- capsule_manifest_sha256: 64 lowercase hex characters, exact ARK-CAPSULE-1 manifest
- object_sha256: 64 lowercase hex characters, exact capsule object envelope
- created_at: ISO UTC YYYY-MM-DDTHH:mm:ss.sssZ, calendar-checked, supplied by author and unverified
- note: 1–4096 UTF-8 bytes, nonblank; newline, tab and carriage return permitted; other control characters refused
- trust: "UNVERIFIED_OBSERVATION"
- archive_imported: false (this is an external note, not a verified archive record)
Entire input <=16 KiB, SHA-256 taken over the exact original bytes including whitespace. Duplicate exact digest not admitted a second time. No filename or local path stored.

## Workstation admission
The selected regular capsule preview (not shelf-only) must be verified, private flag off, manifest and object digest must match. Current capsule file SHA and model SHA are recorded. Repacking the same model into a new manifest does not authorize reassociation. Preview is read-only. Explicit confirm checks the expected note SHA, exact selected capsule and unchanged preview, then atomically writes note record and a journal entry containing its digest only. Queue record preserves original bytes in canonical base64; original SHA, received timestamp, exact capsule/model SHA and status pending_review. Source time is never represented as locally verified. At most 64 notes / 2 MiB validated queue. Exact JSON recovery has no overwrite. Retain the original capsule separately.

Private queue is stored in protected local workspace settings, excluded from portable ARK Vault package, deltas and capsules. Private workspace backup includes queue and journal, validates every original record on clean restoration. A backup with P2 records requires software that understands this setting; an older application must refuse unknown setting instead of silently dropping it. No third-party transmission, automatic approval, automatic signer or user key inclusion.

CLI: --inspect-pocket-note NOTE.json CAPSULE.arkcapsule EXPECTED_MANIFEST_SHA256
Reads only required files, verifies and presents the unverified note; no database open, import or file write. Later review decisions (keep, decline, separate draft with sources) should preserve original bytes and record decision history; Core distribution remains a separate future stage.
### P4 — частный черновик по рассмотренному наблюдению (0.4.24-dev)
После решения retained_for_study и открытия той же обычной капсулы с точным хешем файла, манифеста, объекта и модели пользователь может написать собственный текст. Workstation дополнительно извлекает уже проверенные байты встроенного исходного текста, связывает их SHA-256 с неизменённым наблюдением и последним событием рецензии. Отдельный предварительный просмотр показывает текст и хеши. Экспорт ARK-PRIVATE-KNOWLEDGE-DRAFT-1 требует явного подтверждения и сохранения в выбранное место (без перезаписи), повторно сверяет капсулу и состояние очереди. Без сохранения не меняется архив; черновик остаётся PRIVATE_UNVERIFIED_DRAFT, не подписан, не опубликован и не утверждён. Документ с проверенными байтами не означает экспертно подтверждённое содержание. Различие между личной гипотезой и подтверждённым знанием сохраняется. Экспертная проверка и отдельное принятие знания — последующий этап.
