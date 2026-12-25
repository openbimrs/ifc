# ifc-units

What one unit of an IFC file means in SI. A coordinate or a property value is a
bare number; its unit is an `IfcSIUnit` with a prefix, an
`IfcConversionBasedUnit` such as the inch, or an `IfcDerivedUnit`. This crate
resolves each to an exact factor and dimensions, or refuses it.

Two readers share it. `UnitReader` checks every record against the release the
file declares, for property values. `length_and_angle` finds the project's
length and plane angle units, for geometry; it refuses only what makes those two
doubtful, so a file with a broken pressure unit is still drawn.

```bash
cargo add ifc-units
```

Most applications reach it through
[`openbim-ifc`](https://crates.io/crates/openbim-ifc), whose geometry and
properties use it.

- API documentation: [docs.rs/ifc-units](https://docs.rs/ifc-units)
- Reference page: [openbimrs.github.io/ifc](https://openbimrs.github.io/ifc/reference/crates/ifc-units)
- Source and issues: [github.com/openbimrs/ifc](https://github.com/openbimrs/ifc)
