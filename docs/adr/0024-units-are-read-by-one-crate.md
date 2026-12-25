# 0024 — Units are read by one crate

- **Status:** Accepted
- **Date:** 2026-12-25
- **Deciders:** openbimrs contributors
- **Supersedes:** —

## Context

`ifc-geometry` and `ifc-properties` each had a reader for the project's units,
because sibling crates may not depend on each other. They were not equally
strict ([#590](https://github.com/openbimrs/ifc/issues/590)): a file could have
a length scale in one and be refused by the other, and the facade had to ask
both. `ifc-model` may not read schema tables, so it could not hold a shared
reader.

## Decision

A crate `ifc-units`, on `ifc-model` and `ifc-schema` only, holds the one reader.
Domain crates and bridges may depend on it; codecs may not.

It answers two questions with the same conversion code:

- `UnitReader`, for property values, checks every record against the release the
  file declares, all units of the assignment included.
- `length_and_angle`, for geometry, refuses only what makes the length or the
  plane angle factor doubtful: a wrong number of attributes, `Dimensions` that
  contradict the unit type, a record the reader reported. It needs no declared
  release, since the records it reads are the same in every bundled one.

## Consequences

- One file has one length scale, whichever crate is asked.
- Geometry follows conversion units defined through others, and refuses
  contradictory length and angle units it used to read.
- A broken pressure unit does not keep a file from being drawn, but it still
  refuses property values, which may depend on it.
- One more published crate.

## Alternatives considered

| Option | Why not |
| --- | --- |
| The strict reader for everything | Files that are drawn today would be refused for units geometry never uses. |
| The reader in `ifc-model` | It would have to read schema tables. |
| Keep two readers and test that they agree | They differed on purpose in too many places; #684 already had to align the damage handling by hand. |
