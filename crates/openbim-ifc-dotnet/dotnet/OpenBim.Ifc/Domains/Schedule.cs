// Schedules, working days and the critical path (#491), mirroring the shared binding core. An unset date or duration is Value.Null.

namespace OpenBim.Ifc;

/// <summary>What the file states about its schedules.</summary>
/// <param name="Controls"><c>IfcWorkPlan</c>s and <c>IfcWorkSchedule</c>s, in id order.</param>
/// <param name="Tasks"><c>IfcTask</c>s, in file order.</param>
/// <param name="Sequences"><c>IfcRelSequence</c>s, in file order.</param>
/// <param name="Calendars"><c>IfcWorkCalendar</c>s, in file order; none in IFC2X3.</param>
/// <param name="Events"><c>IfcEvent</c>s, in file order; none in IFC2X3.</param>
public sealed record Schedule(
    EquatableList<WorkControl> Controls,
    EquatableList<ScheduledTask> Tasks,
    EquatableList<TaskSequence> Sequences,
    EquatableList<WorkCalendar> Calendars,
    EquatableList<ScheduledEvent> Events);

/// <summary>An <c>IfcWorkPlan</c> or <c>IfcWorkSchedule</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="Identification"><c>Identification</c> (IFC2X3 <c>Identifier</c>).</param>
/// <param name="Purpose"><c>Purpose</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>, or IFC2X3's <c>WorkControlType</c>.</param>
/// <param name="CreationDate"><c>CreationDate</c>.</param>
/// <param name="StartTime"><c>StartTime</c>.</param>
/// <param name="FinishTime"><c>FinishTime</c>.</param>
/// <param name="Duration"><c>Duration</c>.</param>
/// <param name="TotalFloat"><c>TotalFloat</c>.</param>
/// <param name="Tasks">Tasks assigned to it (<c>IfcRelAssignsToControl</c>), in file order; those nested in them are not repeated here.</param>
public sealed record WorkControl(
    ulong Id,
    string? GlobalId,
    string TypeName,
    string? Name,
    string? Description,
    string? Identification,
    string? Purpose,
    string? PredefinedType,
    Value CreationDate,
    Value StartTime,
    Value FinishTime,
    Value Duration,
    Value TotalFloat,
    EquatableList<ulong> Tasks);

/// <summary>An <c>IfcTask</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Description"><c>Description</c>.</param>
/// <param name="Identification"><c>Identification</c> (IFC2X3 <c>TaskId</c>).</param>
/// <param name="LongDescription"><c>LongDescription</c>.</param>
/// <param name="Status"><c>Status</c>.</param>
/// <param name="WorkMethod"><c>WorkMethod</c>.</param>
/// <param name="IsMilestone"><c>IsMilestone</c>.</param>
/// <param name="Priority"><c>Priority</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>.</param>
/// <param name="Parent">The task it is nested in (<c>IfcRelNests</c>).</param>
/// <param name="Children">Tasks nested in it, in authored order.</param>
/// <param name="Times">Its times: at most one in IFC4 and IFC4X3; in IFC2X3 one per schedule that times it.</param>
public sealed record ScheduledTask(
    ulong Id,
    string? GlobalId,
    string? Name,
    string? Description,
    string? Identification,
    string? LongDescription,
    string? Status,
    string? WorkMethod,
    bool? IsMilestone,
    long? Priority,
    string? PredefinedType,
    ulong? Parent,
    EquatableList<ulong> Children,
    EquatableList<TaskTime> Times);

/// <summary>An <c>IfcTaskTime</c>, or IFC2X3's <c>IfcScheduleTimeControl</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Control">The schedule it belongs to; IFC2X3 only.</param>
/// <param name="DurationType"><c>DurationType</c>: <c>WORKTIME</c> or <c>ELAPSEDTIME</c>.</param>
/// <param name="ScheduleDuration"><c>ScheduleDuration</c>.</param>
/// <param name="ScheduleStart"><c>ScheduleStart</c>.</param>
/// <param name="ScheduleFinish"><c>ScheduleFinish</c>.</param>
/// <param name="EarlyStart"><c>EarlyStart</c>.</param>
/// <param name="LateFinish"><c>LateFinish</c>.</param>
/// <param name="FreeFloat"><c>FreeFloat</c>.</param>
/// <param name="TotalFloat"><c>TotalFloat</c>.</param>
/// <param name="IsCritical"><c>IsCritical</c>.</param>
/// <param name="ActualDuration"><c>ActualDuration</c>.</param>
/// <param name="ActualStart"><c>ActualStart</c>.</param>
/// <param name="ActualFinish"><c>ActualFinish</c>.</param>
/// <param name="Completion"><c>Completion</c>.</param>
public sealed record TaskTime(
    ulong Id,
    ulong? Control,
    string? DurationType,
    Value ScheduleDuration,
    Value ScheduleStart,
    Value ScheduleFinish,
    Value EarlyStart,
    Value LateFinish,
    Value FreeFloat,
    Value TotalFloat,
    bool? IsCritical,
    Value ActualDuration,
    Value ActualStart,
    Value ActualFinish,
    double? Completion);

/// <summary>An <c>IfcRelSequence</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Predecessor"><c>RelatingProcess</c>.</param>
/// <param name="Successor"><c>RelatedProcess</c>.</param>
/// <param name="SequenceType"><c>SequenceType</c>, such as <c>FINISH_START</c>.</param>
/// <param name="Lag">The lag as authored and typed: an <c>IFCDURATION</c>, an <c>IFCRATIOMEASURE</c> of the predecessor's duration, or IFC2X3's <c>IFCTIMEMEASURE</c> in the project's time unit.</param>
/// <param name="LagType">The lag's <c>DurationType</c>.</param>
public sealed record TaskSequence(
    ulong Id,
    ulong Predecessor,
    ulong Successor,
    string? SequenceType,
    Value Lag,
    string? LagType);

/// <summary>An <c>IfcWorkCalendar</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Identification"><c>Identification</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>.</param>
/// <param name="WorkingTimes"><c>WorkingTimes</c>.</param>
/// <param name="ExceptionTimes"><c>ExceptionTimes</c>.</param>
public sealed record WorkCalendar(
    ulong Id,
    string? GlobalId,
    string? Name,
    string? Identification,
    string? PredefinedType,
    EquatableList<WorkTime> WorkingTimes,
    EquatableList<WorkTime> ExceptionTimes);

/// <summary>An <c>IfcWorkTime</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Start"><c>Start</c> (IFC4X3 <c>StartDate</c>).</param>
/// <param name="Finish"><c>Finish</c> (IFC4X3 <c>FinishDate</c>).</param>
/// <param name="Recurrence"><c>RecurrencePattern</c>.</param>
public sealed record WorkTime(
    ulong Id,
    string? Name,
    string? Start,
    string? Finish,
    RecurrencePattern? Recurrence);

/// <summary>An <c>IfcRecurrencePattern</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="RecurrenceType"><c>RecurrenceType</c>, such as <c>WEEKLY</c>.</param>
/// <param name="Days"><c>DayComponent</c>: days of the month.</param>
/// <param name="Weekdays"><c>WeekdayComponent</c>: 1 Monday to 7 Sunday.</param>
/// <param name="Months"><c>MonthComponent</c>: 1 to 12.</param>
/// <param name="Position"><c>Position</c>.</param>
/// <param name="Interval"><c>Interval</c>.</param>
/// <param name="Occurrences"><c>Occurrences</c>.</param>
/// <param name="TimePeriods"><c>TimePeriods</c>, each its start and end as authored.</param>
public sealed record RecurrencePattern(
    ulong Id,
    string? RecurrenceType,
    EquatableList<long> Days,
    EquatableList<long> Weekdays,
    EquatableList<long> Months,
    long? Position,
    long? Interval,
    long? Occurrences,
    EquatableList<TimePeriod> TimePeriods);

/// <summary>An <c>IfcTimePeriod</c>.</summary>
/// <param name="Start"><c>StartTime</c>.</param>
/// <param name="End"><c>EndTime</c>.</param>
public sealed record TimePeriod(
    string? Start,
    string? End);

/// <summary>An <c>IfcEvent</c>.</summary>
/// <param name="Id">Its entity id.</param>
/// <param name="GlobalId"><c>GlobalId</c>.</param>
/// <param name="Name"><c>Name</c>.</param>
/// <param name="Identification"><c>Identification</c>.</param>
/// <param name="PredefinedType"><c>PredefinedType</c>.</param>
/// <param name="Trigger"><c>EventTriggerType</c>, or the user's own when it is <c>USERDEFINED</c>.</param>
/// <param name="Actual"><c>EventOccurenceTime.ActualDate</c>.</param>
/// <param name="Early"><c>EarlyDate</c>.</param>
/// <param name="Late"><c>LateDate</c>.</param>
/// <param name="Scheduled"><c>ScheduleDate</c>.</param>
public sealed record ScheduledEvent(
    ulong Id,
    string? GlobalId,
    string? Name,
    string? Identification,
    string? PredefinedType,
    string? Trigger,
    string? Actual,
    string? Early,
    string? Late,
    string? Scheduled);

/// <summary>A day something is worked on, by a calendar.</summary>
/// <param name="Date"><c>YYYY-MM-DD</c>.</param>
/// <param name="Seconds">The seconds worked.</param>
/// <param name="Periods">The stretches worked, ascending: start and end in seconds since midnight, one after the other.</param>
public sealed record WorkingDay(
    string Date,
    double Seconds,
    EquatableList<double> Periods);

/// <summary>The plan of a schedule, in whole days.</summary>
/// <param name="Finish">The last day worked.</param>
/// <param name="Tasks">The tasks without subtasks, a predecessor before its successors.</param>
public sealed record CriticalPath(
    string Finish,
    EquatableList<PlannedTask> Tasks);

/// <summary>When one task can and must be done; the dates are days worked.</summary>
/// <param name="Task">The <c>IfcTask</c>.</param>
/// <param name="Calendar">The calendar it was planned on.</param>
/// <param name="Duration">The days it takes.</param>
/// <param name="EarlyStart">The first day it can start.</param>
/// <param name="EarlyFinish">Its last day when it does.</param>
/// <param name="LateStart">The last day it can start without moving the finish.</param>
/// <param name="LateFinish">Its last day when it does.</param>
/// <param name="TotalFloat">The days it can slip without moving the finish.</param>
/// <param name="FreeFloat">The same without moving a successor.</param>
/// <param name="IsCritical">Whether it has no total float.</param>
public sealed record PlannedTask(
    ulong Task,
    ulong? Calendar,
    long Duration,
    string EarlyStart,
    string EarlyFinish,
    string LateStart,
    string LateFinish,
    long TotalFloat,
    long FreeFloat,
    bool IsCritical);
