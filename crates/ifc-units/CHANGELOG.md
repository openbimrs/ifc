# Changelog -- ifc-units

All notable changes to the `ifc-units` crate are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this crate follows Semantic Versioning independently of its siblings:
a release here does not imply a release of any other crate in the family.

## [Unreleased]

## [0.1.0] - 2026-12-25

### Added (#590)

- `UnitReader`, `length_and_angle` and the SI tables, taken out of `ifc-properties` so that `ifc-geometry` and `ifc-properties` read units with one implementation.
