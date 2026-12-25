namespace OpenBim.Ifc;

/// <summary>One product's Body as one mesh per material layer (#700), from <see cref="IfcModel.ProductLayerMeshes"/>.</summary>
/// <remarks>The arrays are copies the caller owns: every layer's vertices and triangles in turn, each <see cref="LayerMesh"/> naming its ranges, ready for one vertex and one index buffer with a draw range per material.</remarks>
public sealed class LayeredProduct
{
    internal LayeredProduct(ProductLayers product, float[] positions, uint[] indices)
    {
        Product = product;
        Positions = positions;
        Indices = indices;
    }

    /// <summary>The product, its layers and its refusal, if any.</summary>
    public ProductLayers Product { get; }

    /// <summary><c>x, y, z</c> per vertex, metres, relative to <see cref="ProductLayers.Transform"/>.</summary>
    public float[] Positions { get; }

    /// <summary>Three indices into the product's vertices per triangle.</summary>
    public uint[] Indices { get; }
}
