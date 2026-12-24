// Presentation styles and layers (#491), mirroring the shared binding core. An unset IFC value is Value.Null.

namespace OpenBim.Ifc;

/// <summary>Every style and layer the file states, each list in file order.</summary>
/// <param name="Layers"><c>IfcPresentationLayerAssignment</c>s.</param>
/// <param name="StyledItems"><c>IfcStyledItem</c>s.</param>
/// <param name="SurfaceStyles"><c>IfcSurfaceStyle</c>s.</param>
/// <param name="CurveStyles"><c>IfcCurveStyle</c>s.</param>
/// <param name="FillStyles"><c>IfcFillAreaStyle</c>s.</param>
/// <param name="TextStyles"><c>IfcTextStyle</c>s.</param>
public sealed record Styles(
    EquatableList<PresentationLayer> Layers,
    EquatableList<StyledItem> StyledItems,
    EquatableList<SurfaceStyle> SurfaceStyles,
    EquatableList<CurveStyle> CurveStyles,
    EquatableList<FillStyle> FillStyles,
    EquatableList<TextStyle> TextStyles);

/// <summary>An <c>IfcTextStyle</c> with its <c>IfcTextStyleFontModel</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Font"><c>TextFontStyle</c>: the font it names.</param>
/// <param name="FontFamily"><c>FontFamily</c>: the names to try, in order; empty for an external font.</param>
/// <param name="FontStyle"><c>FontStyle</c>, such as <c>italic</c>.</param>
/// <param name="FontVariant"><c>FontVariant</c>, such as <c>small-caps</c>.</param>
/// <param name="FontWeight"><c>FontWeight</c>, such as <c>700</c>.</param>
/// <param name="FontSize"><c>FontSize</c>, typed.</param>
public sealed record TextStyle(
    ulong Id,
    string? Name,
    ulong Font,
    EquatableList<string> FontFamily,
    string? FontStyle,
    string? FontVariant,
    string? FontWeight,
    Value FontSize);

/// <summary>An <c>IfcFillAreaStyle</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Colour">The solid colour among its fills.</param>
/// <param name="Fills"><c>FillStyles</c>: every fill, the colour and hatchings, tiles or external ones.</param>
/// <param name="ModelOrDraughting"><c>ModelOrDraughting</c> (IFC4X3 <c>ModelorDraughting</c>); not in IFC2X3.</param>
public sealed record FillStyle(
    ulong Id,
    string? Name,
    StyleColour? Colour,
    EquatableList<ulong> Fills,
    bool? ModelOrDraughting);

/// <summary>An <c>IfcCurveStyle</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Colour"><c>CurveColour</c>.</param>
/// <param name="Width"><c>CurveWidth</c>, typed, or a reference to a measure with a unit.</param>
/// <param name="Font"><c>CurveFont</c>: a reference to a font, its scaling or a predefined one.</param>
/// <param name="ModelOrDraughting"><c>ModelOrDraughting</c>; not in IFC2X3.</param>
public sealed record CurveStyle(
    ulong Id,
    string? Name,
    StyleColour? Colour,
    Value Width,
    Value Font,
    bool? ModelOrDraughting);

/// <summary>An <c>IfcSurfaceStyle</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Side"><c>Side</c>: <c>POSITIVE</c>, <c>NEGATIVE</c> or <c>BOTH</c>.</param>
/// <param name="Colour"><c>SurfaceColour</c> of its shading or rendering.</param>
/// <param name="Transparency"><c>Transparency</c>: 0 opaque, 1 clear.</param>
/// <param name="Rendering">Its <c>IfcSurfaceStyleRendering</c>.</param>
/// <param name="Textures"><c>IfcSurfaceTexture</c>s of its <c>IfcSurfaceStyleWithTextures</c>.</param>
/// <param name="Elements"><c>Styles</c>: every element, those above and lighting, refraction or an external style.</param>
public sealed record SurfaceStyle(
    ulong Id,
    string? Name,
    string Side,
    StyleColour? Colour,
    double? Transparency,
    SurfaceRendering? Rendering,
    EquatableList<ulong> Textures,
    EquatableList<ulong> Elements);

/// <summary>The reflectance data of an <c>IfcSurfaceStyleRendering</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="ReflectanceMethod"><c>ReflectanceMethod</c>, such as <c>PHONG</c>.</param>
/// <param name="Diffuse"><c>DiffuseColour</c>.</param>
/// <param name="Transmission"><c>TransmissionColour</c>.</param>
/// <param name="DiffuseTransmission"><c>DiffuseTransmissionColour</c>.</param>
/// <param name="Reflection"><c>ReflectionColour</c>.</param>
/// <param name="Specular"><c>SpecularColour</c>.</param>
/// <param name="SpecularHighlight"><c>SpecularHighlight</c>: an exponent or a roughness, typed.</param>
public sealed record SurfaceRendering(
    ulong Id,
    string ReflectanceMethod,
    ColourOrFactor? Diffuse,
    ColourOrFactor? Transmission,
    ColourOrFactor? DiffuseTransmission,
    ColourOrFactor? Reflection,
    ColourOrFactor? Specular,
    Value SpecularHighlight);

/// <summary>An <c>IfcColourOrFactor</c>: one of the two.</summary>
/// <param name="Colour">A colour of its own.</param>
/// <param name="Factor">A factor of the surface colour.</param>
public sealed record ColourOrFactor(
    StyleColour? Colour,
    double? Factor);

/// <summary>An <c>IfcColour</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>: of a predefined colour, such as <c>red</c>, what it is.</param>
/// <param name="Rgb">Red, green and blue, 0 to 1; empty for a colour the file only names, such as <c>by layer</c>.</param>
public sealed record StyleColour(
    ulong Id,
    string? Name,
    EquatableList<double> Rgb);

/// <summary>An <c>IfcStyledItem</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Item">The <c>IfcRepresentationItem</c> it styles; none when it styles a material.</param>
/// <param name="Styles">Its styles, those of an <c>IfcPresentationStyleAssignment</c> in its place.</param>
public sealed record StyledItem(
    ulong Id,
    string? Name,
    ulong? Item,
    EquatableList<ulong> Styles);

/// <summary>An <c>IfcPresentationLayerAssignment</c>, with or without a style.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="Identifier"><c>Identifier</c>.</param>
/// <param name="Items"><c>AssignedItems</c>: representations and representation items.</param>
/// <param name="IsOn"><c>LayerOn</c>; only of an <c>IfcPresentationLayerWithStyle</c>, as the next three.</param>
/// <param name="IsFrozen"><c>LayerFrozen</c>.</param>
/// <param name="IsBlocked"><c>LayerBlocked</c>.</param>
/// <param name="Styles"><c>LayerStyles</c>.</param>
public sealed record PresentationLayer(
    ulong Id,
    string Name,
    string? Description,
    string? Identifier,
    EquatableList<ulong> Items,
    bool? IsOn,
    bool? IsFrozen,
    bool? IsBlocked,
    EquatableList<ulong> Styles);
