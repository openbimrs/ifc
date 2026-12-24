// Schema-checked entity creation (#330): one operation of an authoring
// batch, written to the C ABI's tape form (`openbim_ifc_v0_1_model_author`):
// a LIST of the operation's ENUM name, then field names and values.

using System;
using System.Collections.Generic;
using System.Linq;
using OpenBim.Ifc.Native;

namespace OpenBim.Ifc;

/// <summary>
/// One operation of <see cref="IfcModel.Author"/>, built with the factory
/// methods below.
/// </summary>
/// <remarks>
/// Ids are entity ids or <see cref="IfcModel.Handle"/> values: the entity an
/// earlier operation of the same batch produced. Attributes map attribute
/// names (any case) to <see cref="Value"/>s. A builder writes the
/// <c>ownerHistory</c> it is given on every record it creates; none is
/// invented, and IFC2X3, which requires one, refuses a record without.
/// </remarks>
public sealed class AuthorOp
{
    private readonly List<KeyValuePair<string, object>> fields = new();

    private AuthorOp(string op, params (string Key, object? Value)[] values)
    {
        Op = op;
        foreach (var (key, value) in values)
        {
            if (value is not null)
            {
                fields.Add(new KeyValuePair<string, object>(key, value));
            }
        }
    }

    /// <summary>The operation's name, e.g. <c>product</c>.</summary>
    public string Op { get; }

    /// <summary>One entity of <paramref name="type"/> from named attributes; an <c>IfcRoot</c> without a <c>GlobalId</c> gets one.</summary>
    public static AuthorOp Create(string type, IEnumerable<KeyValuePair<string, Value>>? attributes = null) =>
        new("create", ("type", type), ("attributes", Pairs(attributes)));

    /// <summary>Replace named attributes of <paramref name="entity"/>; the whole entity is checked again.</summary>
    public static AuthorOp Edit(ulong entity, IEnumerable<KeyValuePair<string, Value>> attributes) =>
        new("edit", ("entity", entity), ("attributes", Pairs(attributes ?? throw new ArgumentNullException(nameof(attributes)))));

    /// <summary>Remove <paramref name="entity"/> with the relationships that reference it.</summary>
    public static AuthorOp Remove(ulong entity) => new("remove", ("entity", entity));

    /// <summary>The model's one <c>IfcProject</c>.</summary>
    public static AuthorOp Project(IEnumerable<KeyValuePair<string, Value>>? attributes = null, ulong? ownerHistory = null) =>
        new("project", ("attributes", Pairs(attributes)), ("owner_history", ownerHistory));

    /// <summary>A spatial element aggregated under <paramref name="parent"/> (<c>IfcRelAggregates</c>).</summary>
    public static AuthorOp Spatial(
        string type,
        ulong parent,
        IEnumerable<KeyValuePair<string, Value>>? attributes = null,
        ulong? placement = null,
        ulong? ownerHistory = null) =>
        new("spatial", ("type", type), ("parent", parent), ("attributes", Pairs(attributes)), ("placement", placement), ("owner_history", ownerHistory));

    /// <summary>A product, contained in <paramref name="container"/> (<c>IfcRelContainedInSpatialStructure</c>) and typed by <paramref name="typeObject"/> (<c>IfcRelDefinesByType</c>).</summary>
    public static AuthorOp Product(
        string type,
        IEnumerable<KeyValuePair<string, Value>>? attributes = null,
        ulong? container = null,
        ulong? placement = null,
        ulong? typeObject = null,
        ulong? ownerHistory = null) =>
        new(
            "product",
            ("type", type),
            ("attributes", Pairs(attributes)),
            ("container", container),
            ("placement", placement),
            ("type_object", typeObject),
            ("owner_history", ownerHistory));

    /// <summary>A type object (<c>IfcWallType</c>, ...).</summary>
    public static AuthorOp TypeObject(string type, IEnumerable<KeyValuePair<string, Value>>? attributes = null, ulong? ownerHistory = null) =>
        new("type_object", ("type", type), ("attributes", Pairs(attributes)), ("owner_history", ownerHistory));

    /// <summary>
    /// <c>IfcRelDefinesByType</c>; an object already typed is refused unless
    /// <paramref name="replace"/>, which unassigns its previous type and removes
    /// what that type propagated (#480).
    /// </summary>
    /// <param name="typeObject">The <c>IfcTypeObject</c>.</param>
    /// <param name="objects">The objects it types.</param>
    /// <param name="ownerHistory">The owner history of every relationship written.</param>
    /// <param name="mapRepresentations">Map the type's <c>RepresentationMaps</c> onto each object as <c>IfcMappedItem</c> representations.</param>
    /// <param name="mappingTarget">The <c>IfcCartesianTransformationOperator</c> of every mapped item; an identity operator when null.</param>
    /// <param name="materialUsage">Derive an <c>IfcMaterialLayerSetUsage</c> or <c>IfcMaterialProfileSetUsage</c> from the type's set.</param>
    /// <param name="layerSetDirection">The layer direction of a derived usage; the class default (walls AXIS2, slabs and plates AXIS3) when null.</param>
    /// <param name="predefinedType">How the object's <c>PredefinedType</c> is reconciled with the type's.</param>
    /// <param name="replace">Unassign a previous type instead of refusing.</param>
    public static AuthorOp AssignType(
        ulong typeObject,
        IEnumerable<ulong> objects,
        ulong? ownerHistory = null,
        bool mapRepresentations = false,
        ulong? mappingTarget = null,
        bool materialUsage = false,
        LayerAxis? layerSetDirection = null,
        PredefinedTypeMode predefinedType = PredefinedTypeMode.Ignore,
        bool replace = false) =>
        new(
            "assign_type",
            ("type_object", typeObject),
            ("objects", Ids(objects)),
            ("owner_history", ownerHistory),
            ("map_representations", Flag(mapRepresentations)),
            ("mapping_target", mappingTarget),
            ("material_usage", Flag(materialUsage)),
            ("layer_set_direction", layerSetDirection is { } axis ? "AXIS" + ((int)axis + 1) : null),
            ("predefined_type", predefinedType == PredefinedTypeMode.Ignore ? null : predefinedType.ToString().ToLowerInvariant()),
            ("replace", Flag(replace)));

    /// <summary>Remove products and type objects with what only they use, as <see cref="IfcModel.RemoveProduct"/> does each, in one step.</summary>
    /// <param name="products">The products and type objects.</param>
    /// <param name="rebasePlacements">Re-base placements relative to a removed one instead of refusing.</param>
    /// <param name="untypeOccurrences">Leave a removed type's occurrences untyped instead of refusing.</param>
    /// <param name="materialDefinitions">Take materials only they use too.</param>
    public static AuthorOp RemoveProducts(IEnumerable<ulong> products, bool rebasePlacements = false, bool untypeOccurrences = false, bool materialDefinitions = false) =>
        new(
            "remove_products",
            ("products", Ids(products)),
            ("rebase_placements", Flag(rebasePlacements)),
            ("untype_occurrences", Flag(untypeOccurrences)),
            ("material_definitions", Flag(materialDefinitions)));

    /// <summary>Remove one <c>IfcRelationship</c> and leave what it relates; another relationship's optional reference to it is unset.</summary>
    public static AuthorOp RemoveRelationship(ulong relationship) =>
        new("remove_relationship", ("relationship", relationship));

    /// <summary>Turn an <c>IfcObject</c> or a type object into class <paramref name="type"/>, keeping its id, its <c>GlobalId</c>, its relationships and the attributes both classes declare; <paramref name="attributes"/> are set over those. Refused when something would be lost that the flags do not give up.</summary>
    /// <param name="entity">The entity to reassign.</param>
    /// <param name="type">The new class.</param>
    /// <param name="attributes">Attributes of the new class to set.</param>
    /// <param name="dropUnmapped">Drop set attributes the new class does not declare.</param>
    /// <param name="removeRelationships">Take it out of relationships the new class cannot hold.</param>
    /// <param name="movePairs">Reassign its type object or occurrences too where their type rule needs it.</param>
    public static AuthorOp ReassignClass(
        ulong entity,
        string type,
        IEnumerable<KeyValuePair<string, Value>>? attributes = null,
        bool dropUnmapped = false,
        bool removeRelationships = false,
        bool movePairs = false) =>
        new(
            "reassign_class",
            ("entity", entity),
            ("type", type),
            ("attributes", Pairs(attributes)),
            ("drop_unmapped", Flag(dropUnmapped)),
            ("remove_relationships", Flag(removeRelationships)),
            ("move_pairs", Flag(movePairs)));

    /// <summary><c>IfcRelContainedInSpatialStructure</c>; an element already contained is refused unless <paramref name="replace"/>, which moves it out of its previous container.</summary>
    public static AuthorOp Contain(ulong structure, IEnumerable<ulong> elements, ulong? ownerHistory = null, bool replace = false) =>
        new("contain", ("structure", structure), ("elements", Ids(elements)), ("owner_history", ownerHistory), ("replace", Flag(replace)));

    /// <summary><c>IfcRelAggregates</c>; a part already aggregated is refused unless <paramref name="replace"/>, which moves it out of its previous whole.</summary>
    public static AuthorOp Aggregate(ulong parent, IEnumerable<ulong> parts, ulong? ownerHistory = null, bool replace = false) =>
        new("aggregate", ("parent", parent), ("parts", Ids(parts)), ("owner_history", ownerHistory), ("replace", Flag(replace)));

    /// <summary><c>IfcRelNests</c>, its parts in this order; appended to the relationship <paramref name="into"/> when given. A part nested elsewhere is refused unless <paramref name="replace"/>, which moves it.</summary>
    public static AuthorOp Nest(ulong parent, IEnumerable<ulong> parts, ulong? into = null, ulong? ownerHistory = null, bool replace = false) =>
        new("nest", ("parent", parent), ("parts", Ids(parts)), ("into", into), ("owner_history", ownerHistory), ("replace", Flag(replace)));

    /// <summary>Give an <c>IfcRelNests</c> exactly the parts it has in another order.</summary>
    public static AuthorOp ReorderNesting(ulong relationship, IEnumerable<ulong> parts) =>
        new("reorder_nesting", ("relationship", relationship), ("parts", Ids(parts)));

    /// <summary>Add units, layered items or objects to an existing <c>IfcUnitAssignment</c>, <c>IfcPresentationLayerAssignment</c> or <c>IfcRelAssigns</c>; one it holds already is skipped.</summary>
    public static AuthorOp AddMembers(ulong to, IEnumerable<ulong> members) =>
        new("add_members", ("to", to), ("members", Ids(members)));

    /// <summary>A survey point: an <c>IfcAnnotation</c> at <paramref name="location"/>, in the model's length unit, shown as one point; <c>SURVEY</c> in IFC4X3.</summary>
    public static AuthorOp SurveyPoint(
        ulong context,
        (double X, double Y, double Z) location,
        ulong? relativeTo = null,
        IEnumerable<KeyValuePair<string, Value>>? attributes = null,
        ulong? ownerHistory = null) =>
        new(
            "survey_point",
            ("context", context),
            ("location", Triple(location)),
            ("relative_to", relativeTo),
            ("attributes", Pairs(attributes)),
            ("owner_history", ownerHistory));

    /// <summary>Put a product where a rigid, column-major 4x4 matrix says.</summary>
    /// <param name="product">The product to move.</param>
    /// <param name="matrix">Sixteen numbers laid out as <see cref="ProductPlacement.Transform"/>, but with the origin in the model's length unit, not in metres.</param>
    /// <param name="relativeToParent">The matrix is relative to the placement the product's own is relative to, not to the world.</param>
    /// <param name="childrenStay">The placements relative to the product's keep their place in the world instead of moving with it.</param>
    public static AuthorOp PlaceProduct(ulong product, IEnumerable<double> matrix, bool relativeToParent = false, bool childrenStay = false) =>
        new(
            "place_product",
            ("product", product),
            ("matrix", new Value.List((matrix ?? throw new ArgumentNullException(nameof(matrix))).Select(number => (Value)new Value.Real(number)))),
            ("frame", relativeToParent ? "parent" : null),
            ("children", childrenStay ? "stay" : null));

    /// <summary>An <c>IfcLocalPlacement</c>; <paramref name="axis"/> and <paramref name="refDirection"/> both or neither.</summary>
    public static AuthorOp Placement(
        ulong? relativeTo = null,
        (double X, double Y, double Z)? location = null,
        (double X, double Y, double Z)? axis = null,
        (double X, double Y, double Z)? refDirection = null) =>
        new(
            "placement",
            ("relative_to", relativeTo),
            ("location", Triple(location)),
            ("axis", Triple(axis)),
            ("ref_direction", Triple(refDirection)));

    /// <summary>An <c>IfcOwnerHistory</c> with its person, organization and application.</summary>
    public static AuthorOp OwnerHistory(
        string organization,
        string applicationName,
        string applicationVersion,
        string applicationIdentifier,
        long creationDate,
        string? personIdentification = null,
        string? familyName = null,
        string? givenName = null,
        string? changeAction = null,
        long? lastModifiedDate = null) =>
        new(
            "owner_history",
            ("organization", organization),
            ("application_name", applicationName),
            ("application_version", applicationVersion),
            ("application_identifier", applicationIdentifier),
            ("creation_date", creationDate),
            ("person_identification", personIdentification),
            ("family_name", familyName),
            ("given_name", givenName),
            ("change_action", changeAction),
            ("last_modified_date", lastModifiedDate));

    /// <summary>An <c>IfcShapeRepresentation</c> of <paramref name="items"/> in <paramref name="context"/>, unassigned. <paramref name="representationType"/> is checked against the items by the release's <c>CorrectItemsForType</c> rule, or inferred (the most specific type admitting them all); <paramref name="identifier"/> defaults to the context's <c>ContextIdentifier</c>.</summary>
    public static AuthorOp ShapeRepresentation(ulong context, IEnumerable<ulong> items, string? identifier = null, string? representationType = null) =>
        new("shape_representation", ("context", context), ("items", Ids(items)), ("identifier", identifier), ("representation_type", representationType));

    /// <summary>Assign a shape representation to a product (its <c>IfcProductDefinitionShape</c>, created when missing) or a type (a new <c>IfcRepresentationMap</c>); a representation already used is refused.</summary>
    public static AuthorOp AssignRepresentation(ulong representation, ulong to) =>
        new("assign_representation", ("representation", representation), ("to", to));

    /// <summary>Take a shape representation off a product or type; it stays, unassigned, for the batch to assign elsewhere or remove.</summary>
    public static AuthorOp UnassignRepresentation(ulong representation, ulong from) =>
        new("unassign_representation", ("representation", representation), ("from", from));

    /// <summary>A copy of a shape representation with copies of its items, sharing its context, styles and mapped type geometry; unassigned.</summary>
    public static AuthorOp CopyRepresentation(ulong representation) =>
        new("copy_representation", ("representation", representation));

    /// <summary>Remove a shape representation with what only it uses (see <see cref="IfcModel.RemoveRepresentation"/>).</summary>
    public static AuthorOp RemoveRepresentation(ulong representation) =>
        new("remove_representation", ("representation", representation));

    /// <summary>Copy a product or type with what it solely owns (see <see cref="IfcModel.CopyProduct"/>); produces the copy.</summary>
    public static AuthorOp CopyProduct(
        ulong product,
        (double X, double Y, double Z)? offset = null,
        ulong? placement = null,
        bool openings = true,
        bool fillings = true,
        bool container = true,
        bool aggregate = true) =>
        new(
            "copy_product",
            ("product", product),
            ("offset", Triple(offset)),
            ("placement", placement),
            ("openings", Off(openings)),
            ("fillings", Off(fillings)),
            ("container", Off(container)),
            ("aggregate", Off(aggregate)));

    /// <summary>Deep-copy an entity and what it references: classes in <paramref name="copy"/> copied, in <paramref name="share"/> (and entities a <c>UNIQUE</c> clause binds) shared; other <c>IfcRoot</c>s shared unless <paramref name="copyRoots"/>, definitions (materials, units, contexts, the owner history) unless <paramref name="copyDefinitions"/>; any other resource copied. Produces the copy.</summary>
    public static AuthorOp CopyEntity(
        ulong entity,
        IEnumerable<string>? copy = null,
        IEnumerable<string>? share = null,
        bool copyRoots = false,
        bool copyDefinitions = false) =>
        new(
            "copy_entity",
            ("entity", entity),
            ("copy", Texts(copy)),
            ("share", Texts(share)),
            ("copy_roots", Flag(copyRoots)),
            ("copy_definitions", Flag(copyDefinitions)));

    private static Value? Off(bool flag) => flag ? null : new Value.Bool(false);

    private static Value? Texts(IEnumerable<string>? texts) =>
        texts is null ? null : new Value.List(texts.Select(text => (Value)new Value.Text(text)));

    private static Value? Pairs(IEnumerable<KeyValuePair<string, Value>>? attributes) =>
        attributes is null
            ? null
            : new Value.List(attributes.Select(pair => (Value)new Value.List(new Value.Text(pair.Key), pair.Value)));

    private static Value? Flag(bool flag) => flag ? new Value.Bool(true) : null;

    private static Value Ids(IEnumerable<ulong> ids) =>
        new Value.List((ids ?? throw new ArgumentNullException(nameof(ids))).Select(id => (Value)new Value.Ref(id)));

    private static Value? Triple((double X, double Y, double Z)? point) =>
        point is { } p ? new Value.List(new Value.Real(p.X), new Value.Real(p.Y), new Value.Real(p.Z)) : null;

    /// <summary>Append the operation's tape form.</summary>
    internal void Write(TapeWriter tape)
    {
        tape.WriteListHead(1 + 2 * fields.Count);
        tape.WriteString(Kind.Enum, Op);
        foreach (var field in fields)
        {
            tape.WriteString(Kind.Text, field.Key);
            switch (field.Value)
            {
                case string text:
                    tape.WriteString(Kind.Text, text);
                    break;
                case ulong id:
                    tape.Write(new Value.Ref(id));
                    break;
                case long integer:
                    tape.Write(new Value.Integer(integer));
                    break;
                case Value value:
                    tape.Write(value);
                    break;
                default:
                    throw new InvalidOperationException("unexpected field " + field.Key);
            }
        }
    }
}

/// <summary>How <see cref="AuthorOp.AssignType"/> reconciles an object's <c>PredefinedType</c> with its type's (#480).</summary>
public enum PredefinedTypeMode
{
    /// <summary>Leave the object's <c>PredefinedType</c> as it is.</summary>
    Ignore,

    /// <summary>Refuse an object whose own <c>PredefinedType</c> contradicts the type's.</summary>
    Validate,

    /// <summary>Unset the object's <c>PredefinedType</c> where the type provides one.</summary>
    Sync,
}

/// <summary><c>IfcLayerSetDirectionEnum</c>: the axis the layers of a set usage stack along.</summary>
public enum LayerAxis
{
    /// <summary><c>AXIS1</c>.</summary>
    Axis1,

    /// <summary><c>AXIS2</c>: walls.</summary>
    Axis2,

    /// <summary><c>AXIS3</c>: slabs and plates.</summary>
    Axis3,
}
