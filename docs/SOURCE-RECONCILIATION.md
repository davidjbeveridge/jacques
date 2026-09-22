# JACQUES source-specification reconciliation

## Status

Closed for the authoritative source revision recorded below.

## Authoritative source

- File: `agentic-jacques-toolkit-spec.md`
- Google Drive file ID: `1-2137h6xbpwDlU-dkK7r-p6gwK9YAt8o`
- Source URL: <https://drive.google.com/file/d/1-2137h6xbpwDlU-dkK7r-p6gwK9YAt8o/view?usp=drivesdk>
- MIME type: `text/markdown`
- Drive modified time: 2026-08-27T02:07:08.983Z
- Retrieved: 2026-08-26 America/Denver
- Raw byte length reported by Drive: 106,412
- Checked-in byte length: 106,814
- Checked-in SHA-256: `92816e11f98e1358527cbf206abdf0f0508071a1abb05290d154f34af06c6e01`

`docs/JACQUES-SPEC.md` is the complete user-supplied specification with an authorized
mechanical naming migrations applied on 2026-09-15 and 2026-09-22. Original source bytes remain
in Git history; the checked-in digest records the renamed version. It is now the authoritative JACQUES specification.

## Reconciliation result

The previous local document was an explicitly labeled working reconstruction
because the referenced ChatGPT response was clipped by the conversation reader.
It has been replaced with the supplied complete source. The prior reconstruction
must not be used to infer, narrow, or override requirements.

The exact source materially expands and specifies the build scope, including a
local daemon, six specialist skills, an installable Codex-first plugin,
lockfile/change-packet/review-bundle contracts, a broad adapter and interop
matrix, OptionLab as a reference implementation, fuzzing and mutation testing,
and the full production-release definition of done.

## Required follow-through

1. Completed: replace the reconstruction-era 24-entry marker ledger with the
   source-preserving 98-block reconciled ledger in `docs/requirements.yaml`.
   The original imported Markdown remains unmodified.
2. Completed: rebase the build plan and create the section-75/76 release-gate
   index. The plan now explicitly retains Tauri, daemon, plugins, source
   intake, all native adapters, OptionLab migration, distribution, fuzzing,
   mutation testing, and novice validation.
3. In progress: classify lower-case and delivery-language commitments as
   independent requirements, linked restatements, explanatory text, or release
   gates before public contracts are frozen.
4. Record every new or changed public schema, adapter, skill, and release
   decision against this source.

No additional user approval is required for this source revision. A future
source revision must update this record with its Drive provenance, byte length,
hash, scope delta, and migration impact.
