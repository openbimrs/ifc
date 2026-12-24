// The tools that take a whole model (#801), mirroring the shared binding core.

using System.Collections.Generic;

namespace OpenBim.Ifc;

/// <summary>What <see cref="IfcModel.RunTool"/> gives back.</summary>
public sealed class ToolOutcome
{
    internal ToolOutcome(ToolReport report, IReadOnlyDictionary<string, byte[]> files)
    {
        Report = report;
        Files = files;
    }

    /// <summary>What was done.</summary>
    public ToolReport Report { get; }

    /// <summary>The files written, by the names in <see cref="ToolReport.Files"/>.</summary>
    public IReadOnlyDictionary<string, byte[]> Files { get; }
}

/// <summary>What a tool did.</summary>
/// <param name="Tool">Its name.</param>
/// <param name="Applied">Whether the model was changed.</param>
/// <param name="Entity">The schedule an import made.</param>
/// <param name="Changes">What it changed, by kind.</param>
/// <param name="Notes">What it found or could not carry over.</param>
/// <param name="Values">What it worked out.</param>
/// <param name="Files">The names of the files it wrote.</param>
public sealed record ToolReport(
    string Tool,
    bool Applied,
    ulong? Entity,
    EquatableList<ToolChange> Changes,
    EquatableList<ToolNote> Notes,
    EquatableList<ToolValue> Values,
    EquatableList<string> Files);

/// <summary>Entities a tool changed in one way.</summary>
/// <param name="What">The way, in words that stay the same.</param>
/// <param name="Entities">The entities.</param>
public sealed record ToolChange(string What, EquatableList<ulong> Entities);

/// <summary>Something a tool found or could not carry over.</summary>
/// <param name="Code">A short name for its kind that stays the same.</param>
/// <param name="Entities">What it is about, if about entities.</param>
/// <param name="Message">In words.</param>
/// <param name="Fixes">How <c>doctor</c> can fix it, each to pass as <c>fix</c>.</param>
public sealed record ToolNote(string Code, EquatableList<ulong> Entities, string Message, EquatableList<string> Fixes);

/// <summary>A number a tool worked out.</summary>
/// <param name="Name"><c>total</c>, <c>quantity</c>, a cost category, ...</param>
/// <param name="Entity">The entity that states it, if one does.</param>
/// <param name="Amount">The number; null when the model does not say.</param>
public sealed record ToolValue(string Name, ulong? Entity, double? Amount);
