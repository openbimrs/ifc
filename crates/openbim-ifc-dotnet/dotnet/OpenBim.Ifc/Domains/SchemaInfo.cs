// What the declared release says about a type (#491), mirroring the shared binding core. An unset IFC value is Value.Null.

namespace OpenBim.Ifc;

/// <summary>A type that is not an entity, as the declared release defines it.</summary>
/// <param name="Name">The declared name, in the schema's spelling.</param>
/// <param name="Kind"><c>ENUMERATION</c>, <c>SELECT</c> or <c>DEFINED</c>.</param>
/// <param name="Items">The values of an enumeration, or the types a select names.</param>
/// <param name="Definition">What a defined type is, such as <c>REAL</c> or <c>IfcLengthMeasure</c>.</param>
public sealed record TypeInfo(
    string Name,
    string Kind,
    EquatableList<string> Items,
    string? Definition);

/// <summary>An entity type, as the declared release defines it.</summary>
/// <param name="Name">The declared name, in the schema's spelling.</param>
/// <param name="IsAbstract">Whether it is <c>ABSTRACT</c>: no file has an instance of exactly this type.</param>
/// <param name="Supertypes">Its supertypes, nearest first.</param>
/// <param name="Subtypes">Its direct subtypes.</param>
/// <param name="Attributes">Its explicit attributes in slot order, inherited first.</param>
/// <param name="InverseAttributes">Its <c>INVERSE</c> attributes, inherited first.</param>
public sealed record EntityInfo(
    string Name,
    bool IsAbstract,
    EquatableList<string> Supertypes,
    EquatableList<string> Subtypes,
    EquatableList<AttributeInfo> Attributes,
    EquatableList<InverseAttributeInfo> InverseAttributes);
