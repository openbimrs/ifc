// Construction resources and inventories (#491), mirroring the shared binding core. An unset IFC value is Value.Null.

namespace OpenBim.Ifc;

/// <summary>An <c>IfcInventory</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c> (IFC2X3 <c>InventoryType</c>).</param>
/// <param name="Jurisdiction"><c>Jurisdiction</c>: the actor who owns it.</param>
/// <param name="ResponsiblePersons"><c>ResponsiblePersons</c>.</param>
/// <param name="LastUpdateDate"><c>LastUpdateDate</c>: text, or in IFC2X3 a reference to an <c>IfcCalendarDate</c>.</param>
/// <param name="CurrentValue"><c>CurrentValue</c>: an <c>IfcCostValue</c>.</param>
/// <param name="OriginalValue"><c>OriginalValue</c>: an <c>IfcCostValue</c>.</param>
/// <param name="Items">What it lists (<c>IfcRelAssignsToGroup</c>), in file order.</param>
public sealed record Inventory(
    ulong Id,
    string? GlobalId,
    string? Name,
    string? Description,
    string? PredefinedType,
    ulong? Jurisdiction,
    EquatableList<ulong> ResponsiblePersons,
    Value LastUpdateDate,
    ulong? CurrentValue,
    ulong? OriginalValue,
    EquatableList<ulong> Items);

/// <summary>An <c>IfcConstructionResource</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case, such as <c>IFCLABORRESOURCE</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Identification"><c>Identification</c> (IFC2X3 <c>ResourceIdentifier</c>).</param>
/// <param name="LongDescription"><c>LongDescription</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>.</param>
/// <param name="Parent">The resource it is nested in (<c>IfcRelNests</c>), such as its crew.</param>
/// <param name="Children">Resources nested in it, in authored order.</param>
/// <param name="Usage"><c>Usage</c>.</param>
/// <param name="BaseCosts"><c>BaseCosts</c>: <c>IfcAppliedValue</c>s.</param>
/// <param name="BaseQuantity"><c>BaseQuantity</c>: an <c>IfcPhysicalQuantity</c>, in IFC2X3 an <c>IfcMeasureWithUnit</c>.</param>
/// <param name="Objects">What it is assigned to (<c>IfcRelAssignsToResource</c>), such as the tasks it works on, in file order.</param>
/// <param name="ResourceGroup">IFC2X3 <c>ResourceGroup</c>.</param>
/// <param name="ResourceConsumption">IFC2X3 <c>ResourceConsumption</c>.</param>
/// <param name="SkillSet">IFC2X3 <c>SkillSet</c> of labour.</param>
/// <param name="Suppliers">IFC2X3 <c>Suppliers</c> of a material.</param>
/// <param name="UsageRatio">IFC2X3 <c>UsageRatio</c> of a material.</param>
/// <param name="SubContractor">IFC2X3 <c>SubContractor</c> of a subcontract.</param>
/// <param name="JobDescription">IFC2X3 <c>JobDescription</c> of a subcontract.</param>
public sealed record ConstructionResource(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    string? Identification,
    string? LongDescription,
    string? PredefinedType,
    ulong? Parent,
    EquatableList<ulong> Children,
    ResourceTime? Usage,
    EquatableList<ulong> BaseCosts,
    ulong? BaseQuantity,
    EquatableList<ulong> Objects,
    string? ResourceGroup,
    string? ResourceConsumption,
    string? SkillSet,
    EquatableList<ulong> Suppliers,
    double? UsageRatio,
    ulong? SubContractor,
    string? JobDescription);

/// <summary>An <c>IfcResourceTime</c>. Dates and durations are ISO 8601 text, usages a ratio: 2 is two of it at once.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="ScheduleWork"><c>ScheduleWork</c>.</param>
/// <param name="ScheduleUsage"><c>ScheduleUsage</c>.</param>
/// <param name="ScheduleStart"><c>ScheduleStart</c>.</param>
/// <param name="ScheduleFinish"><c>ScheduleFinish</c>.</param>
/// <param name="LevelingDelay"><c>LevelingDelay</c>.</param>
/// <param name="IsOverAllocated"><c>IsOverAllocated</c>.</param>
/// <param name="ActualWork"><c>ActualWork</c>.</param>
/// <param name="ActualUsage"><c>ActualUsage</c>.</param>
/// <param name="RemainingWork"><c>RemainingWork</c>.</param>
/// <param name="RemainingUsage"><c>RemainingUsage</c>.</param>
/// <param name="Completion"><c>Completion</c>.</param>
public sealed record ResourceTime(
    ulong Id,
    string? ScheduleWork,
    double? ScheduleUsage,
    string? ScheduleStart,
    string? ScheduleFinish,
    string? LevelingDelay,
    bool? IsOverAllocated,
    string? ActualWork,
    double? ActualUsage,
    string? RemainingWork,
    double? RemainingUsage,
    double? Completion);
