# Changelog -- openbim-ifc-cli

All notable changes to the `openbim-ifc-cli` crate, which installs the
`openbim-ifc` command, are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.
The command line (commands, flags, exit codes and the JSON and SARIF
documents) is this crate's public interface.

## [Unreleased]

<<<<<<< HEAD
## [0.6.3] - 2026-12-25

### Fixed (#824)

- `doctor` no longer reports a model whose positions are written into the shapes as lying apart from the others; it says that the position was not compared, and `--format json` lists those objects in `unplaced`.

Semver: patch.

### Changed

- Built on `openbim-ifc` 0.45: `export` refuses products of a file whose length or angle unit contradicts itself, and reads units defined through others (#590).

Semver: patch.

## [0.6.2] - 2026-12-25

### Changed

- The prebuilt binaries, Debian packages and the Homebrew formula include the geometry backend, so `export` writes glTF, GLB and OBJ without a build from source. `cargo install` still needs `--features mesh`.

Semver: minor (additive).

## [0.6.1] - 2026-12-25

### Added (#471)

- `patch absolute-coordinates`: far-off coordinates out of the shapes, into the placements.

### Added (#477)

- `export-cobie FILE OUTPUT`: the COBie 2.4 handover sheets as a workbook or as CSV files, with what they lack reported; `--strict` fails the run on gaps.

Semver: minor (additive).

### Added (#466)

- `patch migrate --to ifc2x3|ifc4|ifc4x3`: the model in another release, with what does not carry over listed.

Semver: minor (additive).

### Added (#475)

- `import-plan` and `export-plan`: work schedules from and to Microsoft Project XML and Primavera P6 XML.

Semver: minor (additive).

### Added (#476)

- `import-costs` and `export-costs`: cost schedules from and to CSV, TSV and XLSX tables.

Semver: minor (additive).

### Added (#734)

- `doctor`: compare models with a reference, report what is wrong and which fixes fit, and write a fixed model with `--fix`.

Semver: minor (additive).

### Added (#471)

- `patch extract`, `patch split` and `patch merge`: keep selected elements, write a model for each storey, and join models.

Semver: minor (additive).

### Added (#471)

- `patch`: change the whole model by a recipe, `purge`, `global-ids`, `move`, `origin` or `context-origin`, into a new file or in place, with a dry run and a JSON report.

Semver: minor (additive).

### Changed (#535)

- Validation checks INVERSE cardinality by default, not only with an EXPRESS schema.

Semver: minor (more findings).

### Added (#754)

- `edit --si` and `import-table --si` read numbers as SI values. The report says so in `input_units` and shows changes in the model's units.

### Added (#473)

- `convert` and `export` take `--include` and `--exclude` selectors, repeatable, and `--log-format json`. `convert` removes the other elements with what only they use.
- `export` takes `--rotate`, `--offset`, `--center` and `--threads`. The thread count never changes the output.

### Added (#460, #457)

- `export IN OUT`: each product's mesh as glTF, GLB or OBJ, with its placement, name, `GlobalId` and colour. `--include` and `--exclude` choose products, `--gross` keeps openings, `--context` takes shapes from named representation contexts. A product that cannot be meshed is reported and the run exits 1.
- Feature `mesh`, off by default, links the geometry backend `export` needs. A build without it refuses the command with `unsupported`.

Semver: minor (additive).

### Changed (#600)

- Relationship listings build the reverse index once per run instead of once per object.

Semver: patch.
=======
### Added (#568)

- `--seed <U128>` option for `edit` and `import-table` to produce
  reproducible `GlobalId` values for newly created entities.
>>>>>>> fb908431 (cli: add --seed option for reproducible edit and import-table)

## [0.6.0] - 2026-10-28

### Changed (#585)

- A model without a declared, readable length unit now refuses each
  product's placement or geometry with `invalid-model` instead of placing it
  in metres.

Semver: patch (behaviour fix; no signature changes).

## [0.5.2] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.5.1] - 2026-10-28

### Changed

- Licence: `(AGPL-3.0-or-later OR LicenseRef-Commercial) AND CC-BY-ND-4.0` (was `AGPL-3.0-or-later`; the embedded or shipped catalog stays `CC-BY-ND-4.0`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.5.0] - 2026-10-27

### Changed (#573)

- `edit` and `import-table` draw their seed from the operating system's
  generator and exit with kind `unsupported` if it refuses.

Semver: patch.

### Changed (#559)

- `edit` and `import-table` derive the `GlobalId`s of the sets and
  relationships they create from a seed drawn per run, no longer from the
  file's next free id. Behaviour change: the output of `edit` and
  `import-table` is no longer reproducible between runs; the same edit of
  the same file gives new `GlobalId`s on each run.

Semver: patch (commands, flags, exit codes and documents unchanged; only
the `GlobalId`s of newly created records differ per run).

### Added (#538, EXPRESS rules)

- `validate --express FILE.exp` (repeatable, one file per release)
  evaluates every WHERE, type and global rule of each file's release from
  the EXPRESS text you supply. A file with no matching `--express` is
  refused with the new kind `express-mismatch`; a file that does not parse
  is `invalid-express`. Both exit 2.
- The JSON summary gains `indeterminate`, always present; the human summary
  adds it when `--express` is given. An indeterminate rule never fails the
  run.

Semver: minor (additive; exit codes keep their meaning).

### Changed (#537)

- `validate` also reports the `property.undeclared_member` and
  `property.member_type` warnings for the members of a catalog set, when
  the build carries the property catalog.

Semver: no code change; patch when released.

## [0.4.0] - 2026-10-20

### Added (#469)

- `convert-units INPUT OUTPUT --unit UNIT [--keep-area-volume]
  [--keep-replaced-units] [--dry-run] [--format human|json] [--force]`:
  the facade's `convert_length_unit` on a file, written as STEP. A value
  the conversion cannot carry refuses the run (exit 2) with each one
  named, and nothing is written.

Semver: minor (a new command).

### Added (#472, #474)

- `edit FILE QUERY --set PATH VALUE... (-o FILE | --in-place | --dry-run)`
  writes values by path on the entities a selector selects, as one
  checked transaction, each value read as its target's type; `--dry-run`
  lists the changes and writes nothing; the input is never changed
  without `--in-place`, which keeps its format; `--null` names the text of
  `$`; `--format json` reports changes and refusals as one document.
- `export-table FILE QUERY [-c PATH]... [-o FILE] [--to csv|tsv|xlsx]
  [--key global-id|id] [--null TEXT]` writes the selected entities as a
  table, one column per value path.
- `import-table FILE TABLE (-o FILE | --in-place | --dry-run) [--from
  csv|tsv|xlsx] [--key ...] [--null TEXT]` applies a table back by key as
  one checked transaction; an unchanged table writes an identical model.
- Exit code 3: `edit` or `import-table` refused a planned change; every
  refusal is printed with its entity and path or its row and column and a
  kind (`invalid-text`, `type-mismatch`, `not-settable`,
  `conflicting-write`, `property-edit`, `invalid-header` with its span,
  `unknown-key`, `ragged-row`, ...), and nothing is written.
- `relations FILE ENTITY [--traverse-up]` lists what one entity is related
  to by kind (container, parent, type or occurrences, material and
  materials, classification, groups, openings, fillings, voided element)
  and every relationship naming it; `--traverse-up` the chain of parents.
- `materials FILE [QUERY]` shows each selected entity's material
  definition with its layers, profiles, constituents or list members.
- `cost FILE [--depth N]` shows every cost schedule as a tree of cost items
  with their values, direct total and rolled-up total; `schedule FILE
  [--depth N]` every work schedule and work plan as a tree of tasks with
  their scheduled times. All four write `--format human` or `json`.
- The command now checks `Pset_` and `Qto_` writes against the embedded
  PSD/QTO catalog (facade feature `property-catalog`), which grows the
  binary.

Semver: minor (additive; exit codes 0, 1 and 2 keep their meaning).

## [0.3.0] - 2026-10-14

### Added (#464)

- `select FILE QUERY [--value PATH]... [--format table|json|csv]` lists
  the entities a selector selects, in ascending id order, with their
  class, `GlobalId`, `Name` and one column per value path. JSON carries
  the query in canonical form and the grammar version. A selector or path
  that does not parse, or names a class or attribute the declared release
  lacks, is refused with the new kind `invalid-selector` and its byte
  span (exit 2).

Semver: minor (additive).

## [0.2.0] - 2026-10-13

### Added (#450)

- `convert` reads and writes ifcZIP: an input archive is recognized by its
  ZIP signature on every command, and an output ending in `.ifczip`, or
  `--to ifczip`, is written as one Deflate entry named after the output
  file, STEP unless `--inner ifcxml` (with `--layout`) asks for ifcXML.
  An archive without exactly one model, or whose entry is in another
  format, is refused as `parse`; an encrypted entry or another compression
  method as `unsupported`; an entry past the decompression budget as
  `budget-exceeded`. `info` reports the format as `STEP in ifcZIP
  (model.ifc)`.

### Fixed

- A native-layout ifcXML document whose attributes are named by position
  (`a0`, as the bindings' `write_ifcxml` writes it) reads, with the
  declared release's tables resolving both kinds of name; a strict read
  refused it.

Semver: minor (additive).

### Changed (#463)

- An entity named by `GlobalId` is found with the facade's `by_guid`
  instead of the command's own scan. A `GlobalId` several entities carry
  still exits 2 naming every holder (previously the first two), and a
  22-character reference outside IFC's `GlobalId` alphabet or range is a
  usage error rather than a lookup that finds nothing.

Semver: patch.

## [0.1.0] - 2026-10-09

### Added (#329, the first part)

- The `openbim-ifc` command, over the `openbim-ifc` facade only:
  - `validate FILE...`: each file against the schema its header declares;
    `--format human|json|sarif`, `--max-findings`, `--deny-warnings`,
    `--include-unsupported`. Exit 0 when every file passes, 1 on an error,
    an evaluation error, a truncated report or (with `--deny-warnings`) a
    warning, 2 when a file could not be validated.
  - `convert IN OUT`: STEP to ifcXML and back, the output format from the
    extension or `--to`; `--layout native|xsd` for ifcXML output;
    `--input-layout auto|native|xsd`; `-` writes standard output.
  - `info FILE`: header, declared schema and whether it is bundled, entity
    and per-type counts; `--format human|json`.
  - `psets FILE ENTITY`: the exactly resolved property and quantity sets of
    an object or type object, by `#id` or `GlobalId`, occurrence and
    inherited; `--format table|json|csv`.
  - `tree FILE`: the spatial structure with element counts or (`--elements`)
    the elements, and the anomalies the tree found; `--format human|json`.
  - `lint FILE...`: products no model viewer will draw (exit 1 on a
    finding); `--format human|json|sarif`.
- Typed refusals with a stable kind on stderr (`usage`, `io`, `parse`,
  `unsupported-schema`, `unsupported`, `missing-entity`,
  `wrong-entity-type`, `missing-reference`, `invalid-model`,
  `budget-exceeded`, `write`) and exit code 2.
- Prebuilt binaries on each `openbim-ifc-cli-v*` GitHub release for Linux
  (x86_64, aarch64; static musl), macOS (x86_64, arm64) and Windows
  (x86_64), with `SHA256SUMS`; `install.sh` and a Homebrew formula
  generated for the release; `cargo binstall` metadata.

### Added (#376, #377, #378)

- Debian packages `openbim-ifc_<version>_amd64.deb` and `_arm64.deb` on
  each release, packed from the same static binaries by
  `scripts/package.py deb` (the binary in `/usr/bin`, the README and the
  licence in `/usr/share/doc/openbim-ifc/`, no dependencies) and listed in
  `SHA256SUMS`; `scripts/check-deb.sh` inspects them and installs, runs and
  removes them with `dpkg` on Ubuntu 22.04 (x86_64 and aarch64) in CI and
  in every release build. No apt repository.
- A Nix flake at the repository root: `packages.<system>.openbim-ifc`
  (and `default`) built from source with the pinned toolchain and
  `Cargo.lock`, and `apps.<system>.default`, so
  `nix run github:openbimrs/ifc -- --version` works on x86_64 and aarch64
  Linux and macOS; checked in `.github/workflows/nix.yml`.
- `install.ps1` for Windows (`irm .../install.ps1 | iex`): picks the x64 or
  Arm64 archive, refuses a checksum mismatch, installs to
  `%LOCALAPPDATA%\Programs\openbim-ifc\bin` (or `-Prefix`) and offers to
  add it to the user `PATH`; honours `OPENBIM_IFC_BASE_URL` like
  `install.sh`. `scripts/check-install.ps1` tests it on Windows in CI and in
  every release build, and the release attaches it.
- A Windows Arm64 binary (`aarch64-pc-windows-msvc`) on each release.

Semver: a new crate, first release 0.1.0.

[Unreleased]: https://github.com/openbimrs/ifc/compare/openbim-ifc-cli-v0.6.3...HEAD
[0.6.3]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.6.3
[0.6.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.6.2
[0.6.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.6.1
[0.6.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.6.0
[0.5.2]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.5.2
[0.5.1]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.5.1
[0.5.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.5.0
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.4.0
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.3.0
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.2.0
[0.1.0]: https://github.com/openbimrs/ifc/releases/tag/openbim-ifc-cli-v0.1.0
