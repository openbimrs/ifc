# Changelog -- ifc-units

All notable changes to the `ifc-units` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

Changes up to and including 0.2.0 are recorded family-wide in the
[repository changelog](../../CHANGELOG.md); that file is the archive for
everything released before per-crate changelogs began.

## [Unreleased]

### Added (#590)

- `UnitReader`, `length_and_angle` and the SI tables, taken out of `ifc-properties` so that `ifc-geometry` and `ifc-properties` read units with one implementation.
