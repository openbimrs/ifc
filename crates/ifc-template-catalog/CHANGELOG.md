# Changelog -- ifc-template-catalog

All notable changes to the `ifc-template-catalog` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

## [0.4.6] - 2026-12-24

### Added (#628)

- `PatchOperation::NameEnumeration`: names an enumeration published without a name; refused when the property is not enumerated or already names one.
- The corrected IFC4 ADD2 TC1 profile names the enumerations of the 35 properties whose PSD XML has an empty `<EnumList />` (`Pset_BeamCommon.Status`: `PEnum_ElementStatus`), from the specification's own page of each set. The official snapshot is unchanged.

Semver: minor (additive).

## [0.4.5] - 2026-11-09

Semver: minor (new `PatchOperation` and `PatchError` variants).

### Added

- `PatchOperation::ReplaceQuantityKind` and `PatchOperation::ReplacePropertyKind` replace the kind of one named member and fail as stale unless the member currently has the `expected` kind. `PatchError` gains `NotAQuantitySet` and `UnknownMember`.

### Fixed (#553)

- The corrected profiles declare `Qto_BuildingElementProxyQuantities.NetSurfaceArea` an area and `.NetVolume` a volume (IFC4 ADD2 TC1 and IFC4X3 ADD2; patches NEH-IFC4-QTO-0002..0003, NEH-IFC4X3-QTO-0012..0013). The source PSD XML declares both `Q_COUNT`, so ArchiCAD's `IfcQuantityVolume` and `IfcQuantityArea` drew a member-type warning.
- The IFC4X3 corrected profile declares `ProcessItem` of `Pset_CargoCommon` and `Pset_ProcessCapacity` an enumerated value of `PEnum_ProcessItem` (TEU, CGT, BARREL, TONNE, PASSENGER, VEHICLE) instead of a single value (patches NEH-IFC4X3-PSD-0006..0007). The official snapshots are unchanged.

## [0.4.4] - 2026-11-03

### Fixed

- The corrected profiles give `Pset_ElementAssemblyCommon`, `Pset_CivilElementCommon`, `Pset_SpatialZoneCommon` (IFC4, IFC4X3), `Pset_MarineFacilityTransportation` and 11 IFC4X3 `Qto_*` sets the applicable entity their published XML omits (patches NEH-IFC4-PSD-0001..0003, NEH-IFC4X3-PSD-0002..0005, NEH-IFC4X3-QTO-0001..0011, #622). `Pset_ElectricFlowStorageDevicePHistory` stays empty because no buildingSMART source names its entity. The official snapshots, container and TSV exports are unchanged; the TSVs still show the published empty `applicable_entity`.

## [0.4.3] - 2026-10-28

### Changed

- Copyright holder in NOTICE and licence texts is rheonda.

## [0.4.2] - 2026-10-28

### Changed

- Licence: `(AGPL-3.0-or-later OR LicenseRef-Commercial) AND CC-BY-ND-4.0` (was `AGPL-3.0-or-later AND CC-BY-ND-4.0`); a commercial licence is available from the copyright holder. See LICENSING.md.

Semver: patch.

## [0.4.1] - 2026-10-27

### Fixed (#537)

- The XML importer trims `DataType@type` and `reftype`: about 100 IFC2X3
  entries (`IfcBoolean `) and one IFC4X3 entry (`IfcDuration `) carried
  trailing spaces and so named no type. The embedded container, the IFC2X3
  and IFC4X3 snapshot pins and TSV exports are regenerated from the
  pinned sources (source digests unchanged).

Semver: patch.

## [0.4.0] - 2026-10-04

### Changed (#317)

- The embedded snapshots are one container, `data/catalog.bin` (snapshot
  format 3), instead of three bincode files: 1,423,604 bytes instead of
  3,648,573 (547,657 instead of 966,507 under `gzip -9`). Strings used more
  than once are stored once in a table, strings used once stay inline, and
  each distinct property, quantity and set record is stored once across
  editions; each edition keeps its manifest, source digest and
  per-template provenance. Lossless: every edition decodes, in the official
  and the corrected profile, to exactly the catalogs format 2 did, which a
  test asserted against the old files before they were removed; content
  fingerprints taken from them stay pinned in `tests/snapshot.rs`.
- The first lookup of an edition decodes that edition only.
- The generator (`ifc-template-catalog-generate`) writes one edition into
  the container and keeps the others; the hidden `generation` module and
  the format-2 codec are gone.

### Added (#317, #318)

- Module `snapshot`: `encode` (a container or a per-edition file,
  deterministic), `decode_edition`, `decode_all`, `editions`, `file_name`,
  the pins `CONTAINER_SHA256` and `pinned_sha256`, `EDITIONS`,
  `FORMAT_VERSION` and `EncodeError`. `ArchiveError` is public there and
  gains `MissingEdition`.
- Feature `runtime`, module `runtime`: `install` an edition from its
  per-edition file or the container, checked against the pinned SHA-256
  (`RuntimeCatalogError::DigestMismatch` otherwise), then `load_catalog`
  in the official or corrected profile, `is_installed` and
  `decode_verified`; an edition not installed is
  `RuntimeCatalogError::NotInstalled`. Builds for wasm32; `embedded` stays
  the default.
- Example `export_snapshots` writes the per-edition files and checks each
  pin; the npm package ships them.

### Semver

- A new public module, feature and error variant, and a changed data
  layout under `data/`: a minor release (0.4.0). The API callers used
  (`embedded::*`, `Catalog`, the definitions) is unchanged.

## [0.3.1] - 2026-10-02

### Security

- With the `xml` feature, require `quick-xml` 0.42 (was 0.37), which fixes
  RUSTSEC-2026-0194 (quadratic duplicate-attribute check on one start tag)
  and RUSTSEC-2026-0195 (unbounded namespace-declaration allocation in
  `NsReader`); both are denial of service on untrusted input (#267). PSD and
  QTO import reads the same values as before: references are resolved, and
  literal tabs and line breaks in attributes and text are kept.

## [0.3.0] - 2026-09-29

### Added

- `corrected_catalog(CatalogEdition::Ifc4x3Add2)`: an IFC4X3 ADD2 corrected
  profile whose one patch, `NEH-IFC4X3-PSD-0001`, adds
  `Pset_Stationing.HasIncreasingStation` (`IfcBoolean`). The published ADD2
  documentation (6.6.4.10) lists it; the PSD XML the official snapshot is
  generated from omits it, and the official snapshot is unchanged (#216).
- `PatchOperation::AddProperty` and `PatchError::NotAPropertySet`.

### Changed (breaking)

- `ValidationIssue`, `ValidationReport`, `CatalogDiagnostic`,
  `ExportSummary`, `Advisory`, `AppliedPatch` and `UnresolvedApplicability`
  are `#[non_exhaustive]`; they can no longer be built with a struct literal
  outside the crate.

## [0.2.1] - 2026-09-27

### Fixed

- The built-in environmental advisories cite their decision record at its
  restored path, `docs/adr/0017-versioned-psd-qto-catalog.md`; the old
  `0010` path had been reassigned to an unrelated ADR.

## [0.2.0] - 2026-09-22

First release under per-crate versioning. See the
[repository changelog](../../CHANGELOG.md) for the family-wide history
that produced this version.

[Unreleased]: https://github.com/openbimrs/ifc/compare/ifc-template-catalog-v0.4.6...HEAD
[0.4.6]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.6
[0.4.5]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.5
[0.4.4]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.4
[0.4.3]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.3
[0.4.2]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.2
[0.4.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.1
[0.4.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.4.0
[0.3.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.3.1
[0.3.0]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.3.0
[0.2.1]: https://github.com/openbimrs/ifc/releases/tag/ifc-template-catalog-v0.2.1
[0.2.0]: https://github.com/openbimrs/ifc/releases/tag/v0.2.0
