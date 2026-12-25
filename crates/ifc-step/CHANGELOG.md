# Changelog -- ifc-step

All notable changes to the `ifc-step` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

## [0.6.6] - 2026-12-25

### Added (#708)

- `write_patch` and `read_patch`: a stable text form of an `ifc_model::ModelPatch`, one line per instance followed by the new records as a STEP file.

Semver: minor (additive).

## [0.6.5] - 2026-11-09

### Fixed (#668)

- Moved to `openbim-step` 0.11.4. A lenient read's recovery now stops before
  the next `#id =`, so a record missing its `;` no longer swallows the
  record after it: that record is kept, and a conflicting duplicate id among
  them is reported as a `DuplicateId` diagnostic. Unit resolution therefore
  refuses it as damaged instead of trusting it or calling the model
  incomplete.

### Fixed (#626)

- Two records sharing one instance id are reported on every read, not only
  under `check_references(true)`. A strict read now refuses the file with
  `StepError::DuplicateId` (`ModelError::DuplicateId` through the codec),
  naming the id and, in `StepError`, the later record's offset (public through
  `Index::scan`; `ModelError` carries the id alone): this is a
  behaviour change, a strict read of such a file used to succeed silently with
  the later record. `Index::scan` refuses such a file too. A lenient read keeps the later record, as it does under
  `check_references(true)`, and reports a `DuplicateId` diagnostic carrying
  the instance, span, position and excerpt. `StepReader::check` refuses the
  same files. Detection happens on insert, with no second pass over a
  duplicate-free file. `SyntaxLocation::of_step_error` locates the error.
  Semver: patch (behaviour change: a strict read of a file with duplicate ids
  now fails).

## [0.6.4] - 2026-11-04

### Changed (#627)

- Require `openbim-step` 0.11.3. A skipped record's diagnostic names the id
  the substrate read (`Diagnostic::instance`) instead of reading it from the
  record's bytes. It now names that id also when a record that was read holds
  it (a damaged duplicate, or the rest of a record cut at a `;`), where it
  named none before. A skip that swallowed several records still names only
  the first (openbimrs/step#20, #668).
  A diagnostic may therefore name an id a kept record also holds; a
  consumer must not treat such a diagnostic as harmless.

Semver: patch

## [0.6.3] - 2026-11-03

### Added (#614)

- A read's diagnostics carry their kind, the instance at fault, the record
  holding a dangling reference, their line and column and a quote of up to
  120 characters of the bytes they cover.

Semver: patch (additive)

### Added (#616)

- `StepReader::try_read_owned` and `StepCodec::try_read_owned`: on failure
  the input comes back uncopied in a `ReadFailure` with the error.
  `SyntaxLocation`: line, column and a quote of at most 120 characters of the
  offending line (`ReadFailure::location`, `SyntaxLocation::locate`).
  `StepReader::check(bytes)`: whether `read_bytes` would succeed, and its
  error, without building a model.

Semver: patch (additive)

### Fixed (#616)

- A strict read refusing a record the IFC model cannot represent reports that
  record's byte offset instead of 0. `StepError` implements `Clone`.

Semver: patch

### Fixed (#617)

- After a read, `Model::next_id` is above every id the file declared, skipped
  records included, and every id it references, so a new entity never takes
  the id of a dangling reference or a skipped record. Applies to strict
  reads too. `u64::MAX` is no instance id: a strict read refuses it, a
  lenient read skips the record.

Semver: patch

## [0.6.2] - 2026-10-28

### Changed

- Require `openbim-step` 0.11.2, the dual-licensed release
  (`AGPL-3.0-or-later OR LicenseRef-Commercial`) (#583).
- Copyright holder in NOTICE and licence texts is rheonda.

## [0.6.1] - 2026-10-28

### Changed

- Licence: `AGPL-3.0-or-later OR LicenseRef-Commercial` (was `AGPL-3.0-or-later`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.6.0] - 2026-10-27

## [0.5.0] - 2026-10-03

### Changed (breaking)

- Requires `openbim-step` `=0.11.0` (was `=0.8.0`; #288). `ParseOptions`
  and `OnMalformed`, re-exported here and taken by `StepCodec::with_options`
  and `StepReader::new`, are now that release's types, as is the source of
  `From<openbim_step::StepError> for StepError`. Code that names
  `openbim_step` 0.8 types alongside this crate must move to 0.11. The
  0.9 owned-model changes (`Str`, `Instance`, boxed parameter lists) stay
  inside this crate: no `openbim-step` model type is part of its API.

### Added

- Lenient reading (`StepCodec::lenient`) accepts a REAL written without
  its decimal point (`1E-05`, `-2E3`, `3e+2`), as buildingSMART's IFC4.x
  alignment test files do (#285). ISO 10303-21 requires the point (`REAL =
  [sign] digit {digit} "." {digit} [exponent]`); the meaning of such a
  token is not in doubt, so the read takes it as the REAL it spells and
  reports one located model diagnostic per token instead of skipping the
  record. Recognising the token is `openbim-step`'s
  `ParseOptions::accept_real_without_point`, which `ParseOptions::lenient()`
  includes (#288); this crate only words the diagnostic. Text in strings is
  never touched; a token that is not a number (`1E`, `1EE2`) is still
  skipped as a malformed record. The writer still always emits the point.
- `ParseOptions::strict().accept_real_without_point(true)` keeps the abort
  policy and reads lazily: each record is validated under the read's
  options and its diagnostics are added in file order, exactly as the
  eager read adds them. `ParseOptions::strict().on_malformed_record(Skip)`
  does not accept such tokens; it skips their records, as 0.4.0 did.
- `StepError::RealWithoutDecimalPoint { offset, token }`: a strict read
  (lazy or eager, and `Index::entity`) refuses such a token as before, now
  with an error naming it; through `Codec` it surfaces as
  `ModelError::Syntax` at the token's offset with the token in the detail.
  `StepError` is `#[non_exhaustive]`, so this is not breaking.

## [0.4.0] - 2026-09-29

## [0.3.0] - 2026-09-26

### Changed (lazy loading)

- A strict read loads lazily (ADR 0015). Every record is framed with
  `openbim_step::scan`, parsed from its own span and checked against every
  rule the IFC conversion enforces -- in parallel on inputs of 4 MB and
  more -- but no value is built; each entity is decoded on first access by
  the same conversion the eager read uses. The model keeps the source
  bytes. On seven real IFC files (18-109 MB) opening is 2.1-4.6x faster at
  35-76% less peak memory; decoding everything afterwards on 8 threads is
  still 1.3-2.5x faster than the eager read at the same memory. Results are
  unchanged: lazy and eager models (and errors) are identical on the 2,273
  files of the parse-limits corpus, and any record that fails validation
  sends the whole file through the eager reader, so an error is always the
  eager reader's error. `StepReader::eager` keeps the old behaviour;
  recovery and reference-check options read eagerly.
- `read_path` reads the file into a buffer the model owns instead of
  memory-mapping it: a lazy model decodes from its source for its whole
  lifetime, and a mapping of a file changed meanwhile is undefined
  behaviour. The mapped read is the new `unsafe`
  `StepReader::read_path_mapped`, whose contract says so.
- `Index` is rebuilt on `openbim_step::scan` (breaking). Framing is strict
  -- junk between records, a missing `ENDSEC` or a second appended file are
  errors instead of being skipped -- and ids are found by binary search
  instead of a linear scan. `Index::scan`, `materialize` and
  `materialize_closure` return `Result`, and `Index::entity` returns
  `Result<Option<Entity>>`, where they used to swallow decode failures (a
  failed `materialize` returned an empty model). Subsets carry the file's
  header instead of a synthetic IFC4 one, and `Index::header` exposes it.
- Requires `openbim-step` 0.8.0.

### Added

- `StepReader::eager`, `StepReader::read_path_mapped` (unsafe) and
  `Codec::read_owned` for both codec types.

### Changed

- Requires `openbim-step` 0.7.0, matching `ifc-schema`. Both pin the parser
  exactly, so the pair must move together.
- Reading STEP builds the model from `openbim-step`'s borrowed events, so
  each value is allocated once, directly in its model form, instead of
  once as a parser `String` and again as the model's `Arc<str>`; records
  are consumed instead of cloned. The model is identical (checked over
  2,273 files); reading takes 22-40% fewer instructions and 13-35% fewer
  cycles on seven real IFC files, with resident memory unchanged.

## [0.2.1] - 2026-09-23

### Changed

- Requires `openbim-step` 0.5.1, matching `ifc-schema` 0.2.1. Both pin the
  parser exactly, so the pair must move together.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/ifc-step-v0.6.6...HEAD
[0.6.6]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.6
[0.6.5]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.5
[0.6.4]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.4
[0.6.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.3
[0.6.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.2
[0.6.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.1
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.6.0
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.5.0
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.3.0
[0.2.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-step-v0.2.1
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
