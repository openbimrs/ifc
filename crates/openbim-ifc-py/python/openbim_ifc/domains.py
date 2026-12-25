"""Domain records (#123): property sets, the spatial tree, classification,
materials, systems, cost, schedules and georeferencing. All frozen dataclasses.

Each mirrors one record of the shared binding core, field for field, so
the JavaScript and C bindings carry the same data under their own names.
Ids are ``int``; an absent field is ``None``; an IFC value is one of the
:mod:`openbim_ifc.values` classes, in the lossless tagged encoding; a list
is a tuple.

The records are snapshots: a domain view borrows the model and cannot
leave the native layer, so each call reads the model as it is then.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Dict, Mapping, Optional, Sequence, Tuple

from .values import Value, from_wire as _value_from_wire, to_wire as _value_to_wire


@dataclass(frozen=True)
class Property:
    """One property, quantity or predefined-set attribute.

    ``kind`` is ``value``, ``enumerated``, ``list``, ``bounded``, ``table``,
    ``reference`` or ``complex``. ``value`` keeps the declared type:
    ``Typed("IFCLENGTHMEASURE", Real(0.2))``. ``unit`` is the unit the
    property states; :meth:`IfcModel.resolve_unit` resolves it, or the
    project default when it is ``None``.
    """

    id: int
    name: str
    type_name: str
    kind: str
    value_type: Optional[str]
    unit: Optional[int]
    value: Value
    enumeration: Optional["PropertyEnumeration"]
    bounds: Optional["PropertyBounds"]
    table: Optional["PropertyTable"]
    usage: Optional[str]
    discrimination: Optional[str]
    quality: Optional[str]
    members: Tuple["Property", ...]


@dataclass(frozen=True)
class PropertySet:
    """A property set, quantity set or predefined property set.

    ``source`` is ``occurrence`` (stated on the object) or ``type`` (held by
    the type object ``source_id``). An inherited property the occurrence
    overrides is left out.
    """

    id: int
    global_id: Optional[str]
    name: str
    type_name: str
    source: str
    source_id: Optional[int]
    properties: Tuple[Property, ...]


@dataclass(frozen=True)
class PropertyRefusal:
    """Why one object's property sets were refused in
    :meth:`IfcModel.property_sets_many`: the :class:`openbim_ifc.IfcError`
    ``code`` and message :meth:`IfcModel.property_sets` raises for it."""

    code: str
    message: str


@dataclass(frozen=True)
class ObjectPropertySets:
    """One object's answer in :meth:`IfcModel.property_sets_many`: its
    sets, exactly as :meth:`IfcModel.property_sets` returns them, or the
    ``refusal`` that call raises (``sets`` then empty)."""

    object: int
    sets: Tuple[PropertySet, ...]
    refusal: Optional[PropertyRefusal]


@dataclass(frozen=True)
class PropertyEnumeration:
    """An ``IfcPropertyEnumeration``: the values an enumerated property permits."""

    id: int
    name: str
    values: Tuple[Value, ...]


@dataclass(frozen=True)
class PropertyBounds:
    """An ``IfcPropertyBoundedValue``'s values; ``Null()`` when unstated."""

    lower: Value
    upper: Value
    set_point: Value


@dataclass(frozen=True)
class PropertyTableRow:
    """One row of a :class:`PropertyTable`."""

    defining: Value
    defined: Value


@dataclass(frozen=True)
class PropertyTable:
    """An ``IfcPropertyTableValue``."""

    rows: Tuple[PropertyTableRow, ...]
    expression: Optional[str]
    defining_unit: Optional[int]
    defined_unit: Optional[int]
    interpolation: Optional[str]


@dataclass(frozen=True)
class ResolvedUnit:
    """A measure's effective unit: ``si = value * scale + offset``.

    ``dimensions`` are the SI exponents ``(L, M, T, I, Θ, N, J)``.
    """

    unit: Optional[int]
    from_project: bool
    dimensions: Tuple[int, ...]
    scale: float
    offset: float


@dataclass(frozen=True)
class SpatialNode:
    """A spatial container. ``kind`` is ``project``, ``site``, ``building``,
    ``storey``, ``space`` or ``other``; ``elements`` are contained,
    ``referenced`` only referenced."""

    id: int
    global_id: Optional[str]
    name: Optional[str]
    type_name: str
    kind: str
    parent: Optional[int]
    children: Tuple[int, ...]
    elements: Tuple[int, ...]
    referenced: Tuple[int, ...]


@dataclass(frozen=True)
class SpatialDanglingReference:
    """A relationship naming an entity the file lacks."""

    relation: int
    target: int


@dataclass(frozen=True)
class SpatialAnomaly:
    """A second parent or a non-container structure the tree rejected."""

    kind: str
    relation: int
    subject: int
    kept: Optional[int]


@dataclass(frozen=True)
class SpatialTree:
    """The containment tree. ``release`` is the release containers were
    classified against (``IFC4_ADD2_TC1``), or ``None`` for one the tree is
    not verified for."""

    release: Optional[str]
    roots: Tuple[int, ...]
    nodes: Tuple[SpatialNode, ...]
    orphans: Tuple[int, ...]
    dangling: Tuple[SpatialDanglingReference, ...]
    anomalies: Tuple[SpatialAnomaly, ...]


@dataclass(frozen=True)
class ClassificationSystem:
    """An ``IfcClassification``."""

    id: int
    name: str
    source: Optional[str]
    edition: Optional[str]


@dataclass(frozen=True)
class Classification:
    """A classification that applies to an object.

    ``kind`` is ``reference``, ``system`` or ``notation`` (IFC2X3);
    ``source`` is ``occurrence`` or ``type`` (via ``type_object``).
    ``parents`` are the references above a reference, nearest first.
    """

    relationship: int
    global_id: Optional[str]
    source: str
    type_object: Optional[int]
    target: int
    kind: str
    identification: Optional[str]
    name: Optional[str]
    location: Optional[str]
    notation: Tuple[str, ...]
    parents: Tuple[int, ...]
    system: Optional[ClassificationSystem]


@dataclass(frozen=True)
class MaterialRef:
    """An ``IfcMaterial``."""

    id: int
    name: str
    category: Optional[str]


@dataclass(frozen=True)
class MaterialLayer:
    """An ``IfcMaterialLayer``; ``thickness`` in the file's length unit,
    ``is_ventilated`` a ``Bool``, ``Unknown`` or ``Null`` value."""

    id: int
    material: Optional[MaterialRef]
    thickness: float
    is_ventilated: Value
    name: Optional[str]
    category: Optional[str]
    priority: Optional[int]


@dataclass(frozen=True)
class MaterialProfile:
    """An ``IfcMaterialProfile``; ``profile`` is its ``IfcProfileDef``."""

    id: int
    material: Optional[MaterialRef]
    profile: int
    name: Optional[str]
    category: Optional[str]
    priority: Optional[int]


@dataclass(frozen=True)
class MaterialConstituent:
    """An ``IfcMaterialConstituent``."""

    id: int
    material: MaterialRef
    name: Optional[str]
    category: Optional[str]
    fraction: Optional[float]


@dataclass(frozen=True)
class MaterialUsage:
    """How a layer or profile set is placed."""

    layer_set_direction: Optional[str]
    direction_sense: Optional[str]
    offset_from_reference_line: Optional[float]
    reference_extent: Optional[float]
    cardinal_point: Optional[int]
    end_set: Optional[int]
    cardinal_end_point: Optional[int]


@dataclass(frozen=True)
class MaterialAssignment:
    """The material association of an object, its own or its type's.

    ``kind`` is ``material``, ``list``, ``layer``, ``layer-set``,
    ``layer-set-usage``, ``profile``, ``profile-set``,
    ``profile-set-usage``, ``constituent`` or ``constituent-set``.
    """

    relationship: int
    global_id: Optional[str]
    source: str
    type_object: Optional[int]
    target: int
    type_name: str
    kind: str
    set: Optional[int]
    name: Optional[str]
    materials: Tuple[MaterialRef, ...]
    layers: Tuple[MaterialLayer, ...]
    profiles: Tuple[MaterialProfile, ...]
    constituents: Tuple[MaterialConstituent, ...]
    usage: Optional[MaterialUsage]


@dataclass(frozen=True)
class System:
    """An ``IfcSystem`` with its members and the structures it serves."""

    id: int
    global_id: Optional[str]
    type_name: str
    name: Optional[str]
    long_name: Optional[str]
    predefined_type: Optional[str]
    members: Tuple[int, ...]
    serviced_buildings: Tuple[int, ...]
    serviced_facilities: Tuple[int, ...]


@dataclass(frozen=True)
class SystemAnomaly:
    """A membership the systems reader could not honour."""

    kind: str
    subject: int
    other: Optional[int]
    message: str


@dataclass(frozen=True)
class Systems:
    """Every system, and what the reader could not place."""

    systems: Tuple[System, ...]
    anomalies: Tuple[SystemAnomaly, ...]


@dataclass(frozen=True)
class UnitBasis:
    """The ``IfcMeasureWithUnit`` a rate is stated per."""

    id: int
    value: Value
    unit: Optional[int]


@dataclass(frozen=True)
class CostValue:
    """An ``IfcCostValue``; ``applied_value`` as authored, typed."""

    id: int
    name: Optional[str]
    description: Optional[str]
    category: Optional[str]
    condition: Optional[str]
    applied_value: Value
    operator: Optional[str]
    unit_basis: Optional[UnitBasis]
    components: Tuple["CostValue", ...]


@dataclass(frozen=True)
class CostItem:
    """An ``IfcCostItem``; ``objects`` are the objects it prices."""

    id: int
    global_id: Optional[str]
    name: Optional[str]
    identification: Optional[str]
    description: Optional[str]
    predefined_type: Optional[str]
    parent: Optional[int]
    children: Tuple[int, ...]
    values: Tuple[CostValue, ...]
    quantities: Tuple[int, ...]
    objects: Tuple[int, ...]


@dataclass(frozen=True)
class CostSchedule:
    """An ``IfcCostSchedule``; ``items`` are the objects assigned to it."""

    id: int
    global_id: Optional[str]
    name: Optional[str]
    identification: Optional[str]
    status: Optional[str]
    predefined_type: Optional[str]
    items: Tuple[int, ...]


@dataclass(frozen=True)
class CostAnomaly:
    """A cost item nested under two parents."""

    item: int
    kept: int
    rejected: int
    relation: int


@dataclass(frozen=True)
class Cost:
    """Every cost schedule and cost item."""

    schedules: Tuple[CostSchedule, ...]
    items: Tuple[CostItem, ...]
    anomalies: Tuple[CostAnomaly, ...]


@dataclass(frozen=True)
class WorkControl:
    """An ``IfcWorkPlan`` or ``IfcWorkSchedule``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: ``Description``.
    description: Optional[str]
    #: ``Identification`` (IFC2X3 ``Identifier``).
    identification: Optional[str]
    #: ``Purpose``.
    purpose: Optional[str]
    #: ``PredefinedType``, or IFC2X3's ``WorkControlType``.
    predefined_type: Optional[str]
    #: ``CreationDate``.
    creation_date: Optional["Value"]
    #: ``StartTime``.
    start_time: Optional["Value"]
    #: ``FinishTime``.
    finish_time: Optional["Value"]
    #: ``Duration``.
    duration: Optional["Value"]
    #: ``TotalFloat``.
    total_float: Optional["Value"]
    #: Tasks assigned to it (``IfcRelAssignsToControl``), in file order; those
    #: nested in them are not repeated here.
    tasks: Tuple[int, ...]


@dataclass(frozen=True)
class TaskTime:
    """An ``IfcTaskTime``, or IFC2X3's ``IfcScheduleTimeControl``."""

    #: Its entity id.
    id: int
    #: The schedule it belongs to; IFC2X3 only.
    control: Optional[int]
    #: ``DurationType``: ``WORKTIME`` or ``ELAPSEDTIME``.
    duration_type: Optional[str]
    #: ``ScheduleDuration``.
    schedule_duration: Optional["Value"]
    #: ``ScheduleStart``.
    schedule_start: Optional["Value"]
    #: ``ScheduleFinish``.
    schedule_finish: Optional["Value"]
    #: ``EarlyStart``.
    early_start: Optional["Value"]
    #: ``LateFinish``.
    late_finish: Optional["Value"]
    #: ``FreeFloat``.
    free_float: Optional["Value"]
    #: ``TotalFloat``.
    total_float: Optional["Value"]
    #: ``IsCritical``.
    is_critical: Optional[bool]
    #: ``ActualDuration``.
    actual_duration: Optional["Value"]
    #: ``ActualStart``.
    actual_start: Optional["Value"]
    #: ``ActualFinish``.
    actual_finish: Optional["Value"]
    #: ``Completion``.
    completion: Optional[float]


@dataclass(frozen=True)
class ScheduledTask:
    """An ``IfcTask``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``Description``.
    description: Optional[str]
    #: ``Identification`` (IFC2X3 ``TaskId``).
    identification: Optional[str]
    #: ``LongDescription``.
    long_description: Optional[str]
    #: ``Status``.
    status: Optional[str]
    #: ``WorkMethod``.
    work_method: Optional[str]
    #: ``IsMilestone``.
    is_milestone: Optional[bool]
    #: ``Priority``.
    priority: Optional[int]
    #: ``PredefinedType``.
    predefined_type: Optional[str]
    #: The task it is nested in (``IfcRelNests``).
    parent: Optional[int]
    #: Tasks nested in it, in authored order.
    children: Tuple[int, ...]
    #: Its times: at most one in IFC4 and IFC4X3; in IFC2X3 one per schedule that
    #: times it.
    times: Tuple[TaskTime, ...]


@dataclass(frozen=True)
class TaskSequence:
    """An ``IfcRelSequence``."""

    #: Its entity id.
    id: int
    #: ``RelatingProcess``.
    predecessor: int
    #: ``RelatedProcess``.
    successor: int
    #: ``SequenceType``, such as ``FINISH_START``.
    sequence_type: Optional[str]
    #: The lag as authored and typed: an ``IFCDURATION``, an ``IFCRATIOMEASURE`` of
    #: the predecessor's duration, or IFC2X3's ``IFCTIMEMEASURE`` in the project's
    #: time unit.
    lag: Optional["Value"]
    #: The lag's ``DurationType``.
    lag_type: Optional[str]


@dataclass(frozen=True)
class TimePeriod:
    """An ``IfcTimePeriod``."""

    #: ``StartTime``.
    start: Optional[str]
    #: ``EndTime``.
    end: Optional[str]


@dataclass(frozen=True)
class RecurrencePattern:
    """An ``IfcRecurrencePattern``."""

    #: Its entity id.
    id: int
    #: ``RecurrenceType``, such as ``WEEKLY``.
    recurrence_type: Optional[str]
    #: ``DayComponent``: days of the month.
    days: Tuple[int, ...]
    #: ``WeekdayComponent``: 1 Monday to 7 Sunday.
    weekdays: Tuple[int, ...]
    #: ``MonthComponent``: 1 to 12.
    months: Tuple[int, ...]
    #: ``Position``.
    position: Optional[int]
    #: ``Interval``.
    interval: Optional[int]
    #: ``Occurrences``.
    occurrences: Optional[int]
    #: ``TimePeriods``, each its start and end as authored.
    time_periods: Tuple[TimePeriod, ...]


@dataclass(frozen=True)
class WorkTime:
    """An ``IfcWorkTime``."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: Optional[str]
    #: ``Start`` (IFC4X3 ``StartDate``).
    start: Optional[str]
    #: ``Finish`` (IFC4X3 ``FinishDate``).
    finish: Optional[str]
    #: ``RecurrencePattern``.
    recurrence: Optional[RecurrencePattern]


@dataclass(frozen=True)
class WorkCalendar:
    """An ``IfcWorkCalendar``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``Identification``.
    identification: Optional[str]
    #: ``PredefinedType``.
    predefined_type: Optional[str]
    #: ``WorkingTimes``.
    working_times: Tuple[WorkTime, ...]
    #: ``ExceptionTimes``.
    exception_times: Tuple[WorkTime, ...]


@dataclass(frozen=True)
class ScheduledEvent:
    """An ``IfcEvent``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``Identification``.
    identification: Optional[str]
    #: ``PredefinedType``.
    predefined_type: Optional[str]
    #: ``EventTriggerType``, or the user's own when it is ``USERDEFINED``.
    trigger: Optional[str]
    #: ``EventOccurenceTime.ActualDate``.
    actual: Optional[str]
    #: ``EarlyDate``.
    early: Optional[str]
    #: ``LateDate``.
    late: Optional[str]
    #: ``ScheduleDate``.
    scheduled: Optional[str]


@dataclass(frozen=True)
class Schedule:
    """What the file states about its schedules."""

    #: ``IfcWorkPlan``s and ``IfcWorkSchedule``s, in id order.
    controls: Tuple[WorkControl, ...]
    #: ``IfcTask``s, in file order.
    tasks: Tuple[ScheduledTask, ...]
    #: ``IfcRelSequence``s, in file order.
    sequences: Tuple[TaskSequence, ...]
    #: ``IfcWorkCalendar``s, in file order; none in IFC2X3.
    calendars: Tuple[WorkCalendar, ...]
    #: ``IfcEvent``s, in file order; none in IFC2X3.
    events: Tuple[ScheduledEvent, ...]


@dataclass(frozen=True)
class WorkingDay:
    """A day something is worked on, by a calendar."""

    #: ``YYYY-MM-DD``.
    date: str
    #: The seconds worked.
    seconds: float
    #: The stretches worked, ascending: start and end in seconds since midnight,
    #: one after the other.
    periods: Tuple[float, ...]


@dataclass(frozen=True)
class PlannedTask:
    """When one task can and must be done; the dates are days worked."""

    #: The ``IfcTask``.
    task: int
    #: The calendar it was planned on.
    calendar: Optional[int]
    #: The days it takes.
    duration: int
    #: The first day it can start.
    early_start: str
    #: Its last day when it does.
    early_finish: str
    #: The last day it can start without moving the finish.
    late_start: str
    #: Its last day when it does.
    late_finish: str
    #: The days it can slip without moving the finish.
    total_float: int
    #: The same without moving a successor.
    free_float: int
    #: Whether it has no total float.
    is_critical: bool


@dataclass(frozen=True)
class CriticalPath:
    """The plan of a schedule, in whole days."""

    #: The last day worked.
    finish: str
    #: The tasks without subtasks, a predecessor before its successors.
    tasks: Tuple[PlannedTask, ...]


@dataclass(frozen=True)
class ProjectedCrs:
    """An ``IfcProjectedCRS``."""

    id: int
    name: Optional[str]
    description: Optional[str]
    geodetic_datum: Optional[str]
    vertical_datum: Optional[str]
    map_projection: Optional[str]
    map_zone: Optional[str]
    well_known_text: Optional[str]


@dataclass(frozen=True)
class LengthUnit:
    """A length unit reduced to metres."""

    name: str
    metres_per_unit: float


@dataclass(frozen=True)
class MapConversion:
    """A coordinate operation resolved with the project length unit.

    ``linear`` maps project metres to map metres as three columns;
    ``translation`` is where the project origin lands, in map metres.
    """

    operation: int
    kind: str
    source: int
    source_kind: str
    target_crs: ProjectedCrs
    eastings: float
    northings: float
    orthogonal_height: float
    x_axis: Tuple[float, ...]
    scale: float
    factors: Optional[Tuple[float, ...]]
    project_unit: LengthUnit
    map_unit: LengthUnit
    map_unit_declared: bool
    linear: Tuple[Tuple[float, ...], ...]
    translation: Tuple[float, ...]



@dataclass(frozen=True)
class PropertyEdit:
    """One edit for :meth:`IfcModel.set_properties`.

    Writes ``value`` to property ``name`` of set ``set`` on ``object``, or,
    built with :meth:`removal`, removes it. ``value`` is the read side's
    :attr:`Property.value`: a ``Typed`` ``IfcValue`` (or ``Null()``), a
    ``List`` of them for an enumerated or list value, a typed measure for a
    quantity. ``set_type`` (``"IfcPropertySet"`` or ``"IfcElementQuantity"``)
    names the entity of a set the edit creates that neither the type object
    nor the catalog describes.
    """

    object: int
    set: str
    name: str
    value: Optional[Value] = None
    set_type: Optional[str] = None
    remove: bool = False

    @classmethod
    def removal(cls, object: int, set: str, name: str) -> "PropertyEdit":
        """An edit removing property ``name`` from ``object``'s own set."""
        return cls(object, set, name, remove=True)

    def _to_wire(self) -> Dict[str, Any]:
        return {
            "object": self.object,
            "set": self.set,
            "name": self.name,
            "value": None if self.value is None else _value_to_wire(self.value),
            "set_type": self.set_type,
            "remove": self.remove,
        }


@dataclass(frozen=True)
class PropertyEditResult:
    """What a committed :meth:`IfcModel.set_properties` batch did.

    ``properties`` holds, per edit, the entity holding the property
    afterwards, or ``None`` when the batch leaves none.
    """

    properties: Tuple[Optional[int], ...]
    created: Tuple[int, ...]
    removed: Tuple[int, ...]

@dataclass(frozen=True)
class AttributeInfo:
    """One explicit attribute of an entity, from
    :meth:`IfcModel.attribute_names`, as the release the header declares
    defines it.

    ``name`` is the schema's spelling (``GlobalId``); ``index`` its slot,
    the ``index`` of :meth:`IfcModel.attribute`. ``type_name`` is the
    declared type, or an aggregate's element type. A ``derived`` attribute
    is written ``*`` and :meth:`IfcModel.set_attribute_by_name` refuses it.
    ``declared_by`` names the entity that introduces it (``IfcRoot``).
    """

    name: str
    index: int
    type_name: str
    optional: bool
    aggregate: bool
    derived: bool
    declared_by: str


@dataclass(frozen=True)
class InverseAttributeInfo:
    """One ``INVERSE`` attribute of an entity, from
    :meth:`IfcModel.inverse_attribute_names` (#462), as the release the
    header declares defines it: ``name : SET [lower:upper] OF entity FOR
    for_attribute``.

    ``entity`` is the referencing type (its subtypes count too) and
    ``for_attribute`` its attribute that references this entity, directly
    or as an aggregate member. An ``aggregate`` inverse (a ``SET`` or
    ``BAG``, ``SET [0:1]`` included) reads as a ``List``; a single-valued
    one as a ``Ref`` or ``Null``. ``upper`` is ``None`` for ``?``;
    ``declared_by`` names the entity that introduces it (``IfcObject``).
    """

    name: str
    entity: str
    for_attribute: str
    aggregate: bool
    lower: int
    upper: Optional[int]
    declared_by: str


@dataclass(frozen=True)
class InverseReference:
    """One reference to an entity, from :meth:`IfcModel.inverse_references`
    (#462): entity ``id`` holds it in attribute ``index``, directly or
    inside an aggregate."""

    id: int
    index: int


#: The first id of the handle range (2**62): ``HANDLE_BASE + i`` names the
#: entity operation ``i`` of an :meth:`IfcModel.author` batch produced.
HANDLE_BASE = 1 << 62


def handle(index: int) -> int:
    """The handle of the entity operation ``index`` of an
    :meth:`IfcModel.author` batch produces, usable wherever a later
    operation of the batch takes an id, attribute values included."""
    if not isinstance(index, int) or isinstance(index, bool) or not 0 <= index < HANDLE_BASE:
        raise ValueError(f"a handle index is a non-negative int, not {index!r}")
    return HANDLE_BASE + index


@dataclass(frozen=True)
class AuthorOp:
    """One operation of :meth:`IfcModel.author`, built with the class
    methods below.

    Ids are entity ids or :func:`handle` values. ``attributes`` map
    attribute names (any case) to :mod:`openbim_ifc.values` values. A
    builder writes the ``owner_history`` it is given on every record it
    creates; none is invented, and IFC2X3, which requires one, refuses a
    record without.
    """

    op: str
    fields: Tuple[Tuple[str, Any], ...] = ()

    @classmethod
    def _of(cls, op: str, **fields: Any) -> "AuthorOp":
        return cls(op, tuple((key, value) for key, value in fields.items() if value is not None))

    @classmethod
    def create(cls, type_name: str, attributes: Optional[Mapping[str, Value]] = None) -> "AuthorOp":
        """One entity of ``type_name`` from named attributes; an ``IfcRoot``
        without a ``GlobalId`` gets one."""
        return cls._of("create", type=type_name, attributes=attributes)

    @classmethod
    def edit(cls, entity: int, attributes: Mapping[str, Value]) -> "AuthorOp":
        """Replace named attributes; the whole entity is checked again."""
        return cls._of("edit", entity=entity, attributes=attributes)

    @classmethod
    def remove(cls, entity: int) -> "AuthorOp":
        """Remove an entity with the relationships that reference it."""
        return cls._of("remove", entity=entity)

    @classmethod
    def remove_products(
        cls,
        products: Sequence[int],
        *,
        rebase_placements: bool = False,
        untype_occurrences: bool = False,
        material_definitions: bool = False,
    ) -> "AuthorOp":
        """Remove products and type objects with what only they use, as
        :meth:`IfcModel.remove_product` does each, in one step. Refused where a
        placement that stays is relative to one (unless ``rebase_placements``)
        or a type still types an object (unless ``untype_occurrences``);
        ``material_definitions`` takes materials only they use too."""
        return cls._of(
            "remove_products",
            products=list(products),
            rebase_placements=rebase_placements,
            untype_occurrences=untype_occurrences,
            material_definitions=material_definitions,
        )

    @classmethod
    def remove_relationship(cls, relationship: int) -> "AuthorOp":
        """Remove one ``IfcRelationship`` and leave what it relates; another
        relationship's optional reference to it is unset."""
        return cls._of("remove_relationship", relationship=relationship)

    @classmethod
    def reassign_class(
        cls,
        entity: int,
        type_name: str,
        *,
        attributes: Optional[Mapping[str, Value]] = None,
        drop_unmapped: bool = False,
        remove_relationships: bool = False,
        move_pairs: bool = False,
    ) -> "AuthorOp":
        """Turn an ``IfcObject`` or a type object into class ``type_name``,
        keeping its id, its ``GlobalId``, its relationships and the
        attributes both classes declare; ``attributes`` are set over those.
        Refused when an attribute (unless ``drop_unmapped``) or a
        relationship (unless ``remove_relationships``) would be lost, or its
        type object no longer fits (unless ``move_pairs``, which reassigns
        that too)."""
        return cls._of(
            "reassign_class",
            type=type_name,
            entity=entity,
            attributes=attributes,
            drop_unmapped=True if drop_unmapped else None,
            remove_relationships=True if remove_relationships else None,
            move_pairs=True if move_pairs else None,
        )

    @classmethod
    def project(
        cls,
        attributes: Optional[Mapping[str, Value]] = None,
        *,
        owner_history: Optional[int] = None,
    ) -> "AuthorOp":
        """The model's one ``IfcProject``."""
        return cls._of("project", attributes=attributes, owner_history=owner_history)

    @classmethod
    def spatial(
        cls,
        type_name: str,
        parent: int,
        attributes: Optional[Mapping[str, Value]] = None,
        *,
        placement: Optional[int] = None,
        owner_history: Optional[int] = None,
    ) -> "AuthorOp":
        """A spatial element aggregated under ``parent``
        (``IfcRelAggregates``)."""
        return cls._of(
            "spatial",
            type=type_name,
            parent=parent,
            attributes=attributes,
            placement=placement,
            owner_history=owner_history,
        )

    @classmethod
    def product(
        cls,
        type_name: str,
        attributes: Optional[Mapping[str, Value]] = None,
        *,
        container: Optional[int] = None,
        placement: Optional[int] = None,
        type_object: Optional[int] = None,
        owner_history: Optional[int] = None,
    ) -> "AuthorOp":
        """A product, contained in ``container``
        (``IfcRelContainedInSpatialStructure``) and typed by
        ``type_object`` (``IfcRelDefinesByType``)."""
        return cls._of(
            "product",
            type=type_name,
            attributes=attributes,
            container=container,
            placement=placement,
            type_object=type_object,
            owner_history=owner_history,
        )

    @classmethod
    def type_object(
        cls,
        type_name: str,
        attributes: Optional[Mapping[str, Value]] = None,
        *,
        owner_history: Optional[int] = None,
    ) -> "AuthorOp":
        """A type object (``IfcWallType``, ...)."""
        return cls._of("type_object", type=type_name, attributes=attributes, owner_history=owner_history)

    @classmethod
    def assign_type(
        cls,
        type_object: int,
        objects: Sequence[int],
        *,
        owner_history: Optional[int] = None,
        map_representations: bool = False,
        mapping_target: Optional[int] = None,
        material_usage: bool = False,
        layer_set_direction: Optional[str] = None,
        predefined_type: Optional[str] = None,
        replace: bool = False,
    ) -> "AuthorOp":
        """``IfcRelDefinesByType``; an object already typed is refused
        unless ``replace``.

        When the type already has an ``IfcRelDefinesByType`` the objects
        join its ``RelatedObjects`` and the produced id is that
        relationship's; ``owner_history`` applies only to a relationship
        that is created (#534).

        With ``map_representations`` the type's ``RepresentationMaps`` are
        mapped onto each object (``IfcMappedItem`` through
        ``mapping_target`` or an identity operator); with
        ``material_usage`` a layer or profile set usage is derived from the
        type's set (``layer_set_direction`` ``"AXIS1"``..``"AXIS3"``
        overrides the class default); ``predefined_type`` is ``"ignore"``
        (default), ``"validate"`` or ``"sync"``. ``replace`` unassigns the
        previous type and removes what it propagated (#480)."""
        return cls._of(
            "assign_type",
            type_object=type_object,
            objects=list(objects),
            owner_history=owner_history,
            map_representations=map_representations,
            mapping_target=mapping_target,
            material_usage=material_usage,
            layer_set_direction=layer_set_direction,
            predefined_type=predefined_type,
            replace=replace,
        )

    @classmethod
    def contain(
        cls,
        structure: int,
        elements: Sequence[int],
        *,
        owner_history: Optional[int] = None,
        replace: bool = False,
    ) -> "AuthorOp":
        """``IfcRelContainedInSpatialStructure``; an element already
        contained is refused unless ``replace``, which moves it out of
        its previous container."""
        return cls._of(
            "contain",
            structure=structure,
            elements=list(elements),
            owner_history=owner_history,
            replace=replace,
        )

    @classmethod
    def aggregate(
        cls,
        parent: int,
        parts: Sequence[int],
        *,
        owner_history: Optional[int] = None,
        replace: bool = False,
    ) -> "AuthorOp":
        """``IfcRelAggregates``; a part already aggregated is refused
        unless ``replace``, which moves it out of its previous whole."""
        return cls._of(
            "aggregate",
            parent=parent,
            parts=list(parts),
            owner_history=owner_history,
            replace=replace,
        )

    @classmethod
    def nest(
        cls,
        parent: int,
        parts: Sequence[int],
        *,
        into: Optional[int] = None,
        owner_history: Optional[int] = None,
        replace: bool = False,
    ) -> "AuthorOp":
        """``IfcRelNests``, its parts in this order; appended to the
        relationship ``into`` when given. A part nested elsewhere is refused
        unless ``replace``, which moves it."""
        return cls._of(
            "nest",
            parent=parent,
            parts=list(parts),
            into=into,
            owner_history=owner_history,
            replace=replace,
        )

    @classmethod
    def reorder_nesting(cls, relationship: int, parts: Sequence[int]) -> "AuthorOp":
        """Give an ``IfcRelNests`` exactly the parts it has in another order."""
        return cls._of("reorder_nesting", relationship=relationship, parts=list(parts))

    @classmethod
    def add_members(cls, to: int, members: Sequence[int]) -> "AuthorOp":
        """Add units, layered items or objects to an existing
        ``IfcUnitAssignment``, ``IfcPresentationLayerAssignment`` or
        ``IfcRelAssigns``; one it holds already is skipped."""
        return cls._of("add_members", to=to, members=list(members))

    @classmethod
    def survey_point(
        cls,
        context: int,
        location: Sequence[float],
        *,
        relative_to: Optional[int] = None,
        attributes: Optional[Mapping[str, Value]] = None,
        owner_history: Optional[int] = None,
    ) -> "AuthorOp":
        """A survey point: an ``IfcAnnotation`` at ``location``, in the model's
        length unit, shown as one point; ``SURVEY`` in IFC4X3."""
        return cls._of(
            "survey_point",
            context=context,
            location=list(location),
            relative_to=relative_to,
            attributes=attributes,
            owner_history=owner_history,
        )

    @classmethod
    def place_product(
        cls,
        product: int,
        matrix: Sequence[float],
        *,
        frame: str = "world",
        children: str = "follow",
    ) -> "AuthorOp":
        """Put a product where a rigid, column-major 4x4 ``matrix`` says. It is
        laid out as :attr:`ProductPlacement.transform`, but its origin is in the
        model's length unit, not in metres. ``frame`` is ``"world"`` or
        ``"parent"``, the placement it is relative to; the placements relative
        to it ``"follow"`` or ``"stay"`` (``children``)."""
        return cls._of(
            "place_product",
            product=product,
            matrix=list(matrix),
            frame=frame,
            children=children,
        )

    @classmethod
    def placement(
        cls,
        *,
        relative_to: Optional[int] = None,
        location: Optional[Sequence[float]] = None,
        axis: Optional[Sequence[float]] = None,
        ref_direction: Optional[Sequence[float]] = None,
    ) -> "AuthorOp":
        """An ``IfcLocalPlacement``; ``axis`` and ``ref_direction`` both or
        neither."""
        return cls._of(
            "placement",
            relative_to=relative_to,
            location=None if location is None else list(location),
            axis=None if axis is None else list(axis),
            ref_direction=None if ref_direction is None else list(ref_direction),
        )

    @classmethod
    def owner_history(
        cls,
        *,
        organization: str,
        application_name: str,
        application_version: str,
        application_identifier: str,
        creation_date: int,
        person_identification: Optional[str] = None,
        family_name: Optional[str] = None,
        given_name: Optional[str] = None,
        change_action: Optional[str] = None,
        last_modified_date: Optional[int] = None,
    ) -> "AuthorOp":
        """An ``IfcOwnerHistory`` with its person, organization and
        application, through ``ifc-author``."""
        return cls._of(
            "owner_history",
            organization=organization,
            application_name=application_name,
            application_version=application_version,
            application_identifier=application_identifier,
            creation_date=creation_date,
            person_identification=person_identification,
            family_name=family_name,
            given_name=given_name,
            change_action=change_action,
            last_modified_date=last_modified_date,
        )

    @classmethod
    def shape_representation(
        cls,
        context: int,
        items: Sequence[int],
        *,
        identifier: Optional[str] = None,
        representation_type: Optional[str] = None,
    ) -> "AuthorOp":
        """An ``IfcShapeRepresentation`` of ``items`` in ``context``,
        unassigned. ``representation_type`` is checked against the items by
        the release's ``CorrectItemsForType`` rule, or inferred (the most
        specific type admitting them all); ``identifier`` defaults to the
        context's ``ContextIdentifier``."""
        return cls._of(
            "shape_representation",
            context=context,
            items=list(items),
            identifier=identifier,
            representation_type=representation_type,
        )

    @classmethod
    def assign_representation(cls, representation: int, to: int) -> "AuthorOp":
        """Assign a shape representation to a product (its
        ``IfcProductDefinitionShape``, created when missing) or to a type
        (as a new ``IfcRepresentationMap``). A representation already used
        is refused."""
        return cls._of("assign_representation", representation=representation, to=to)

    @classmethod
    def unassign_representation(cls, representation: int, from_: int) -> "AuthorOp":
        """Take a shape representation off a product or type; it stays,
        unassigned, for the batch to assign elsewhere or remove."""
        return cls._of("unassign_representation", representation=representation, **{"from": from_})

    @classmethod
    def copy_representation(cls, representation: int) -> "AuthorOp":
        """A copy of a shape representation with copies of its items,
        sharing its context, styles and mapped type geometry."""
        return cls._of("copy_representation", representation=representation)

    @classmethod
    def remove_representation(cls, representation: int) -> "AuthorOp":
        """Remove a shape representation with what only it uses."""
        return cls._of("remove_representation", representation=representation)

    @classmethod
    def copy_product(
        cls,
        product: int,
        *,
        offset: Optional[Tuple[float, float, float]] = None,
        placement: Optional[int] = None,
        openings: bool = True,
        fillings: bool = True,
        container: bool = True,
        aggregate: bool = True,
    ) -> "AuthorOp":
        """Copy a product or type with what it solely owns (see
        :meth:`IfcModel.copy_product`); produces the copy."""
        return cls._of(
            "copy_product",
            product=product,
            offset=list(offset) if offset is not None else None,
            placement=placement,
            openings=None if openings else False,
            fillings=None if fillings else False,
            container=None if container else False,
            aggregate=None if aggregate else False,
        )

    @classmethod
    def copy_entity(
        cls,
        entity: int,
        *,
        copy: Sequence[str] = (),
        share: Sequence[str] = (),
        copy_roots: bool = False,
        copy_definitions: bool = False,
    ) -> "AuthorOp":
        """Deep-copy an entity and what it references: classes in
        ``copy`` are copied, classes in ``share`` (and entities a ``UNIQUE``
        clause binds) shared; other ``IfcRoot`` entities are shared unless
        ``copy_roots``, definitions (materials, units, contexts, the owner
        history) unless ``copy_definitions``; any other resource is
        copied. Produces the copy."""
        return cls._of(
            "copy_entity",
            entity=entity,
            copy=list(copy) or None,
            share=list(share) or None,
            copy_roots=copy_roots or None,
            copy_definitions=copy_definitions or None,
        )

    def _to_wire(self) -> Dict[str, Any]:
        wire: Dict[str, Any] = {"op": self.op}
        for key, value in self.fields:
            if key == "attributes":
                value = {name: _value_to_wire(item) for name, item in value.items()}
            wire[key] = value
        return wire


@dataclass(frozen=True)
class AuthoringResult:
    """What a committed :meth:`IfcModel.author` batch did.

    ``ids`` holds, per operation, the id of the entity it produced, or
    ``None`` for a removal.
    """

    ids: Tuple[Optional[int], ...]
    created: Tuple[int, ...]
    removed: Tuple[int, ...]


@dataclass(frozen=True)
class RemovedEntity:
    """An entity :meth:`IfcModel.remove_product` or :meth:`IfcModel.purge`
    removed: its id and upper-case type."""

    id: int
    type_name: str


@dataclass(frozen=True)
class KeptEntity:
    """An entity a removal reached and kept.

    ``reason`` is ``shared`` (``users`` still need it), ``related-object``
    (a type, container or filling: an object of its own), ``definition`` (a
    material, classification reference, unit, context or owner history,
    which only a purge removes) or ``protected`` (a purge skipped it: an
    ``IfcRoot`` or the owner history, unless asked). ``users`` lists the
    first 32 by id; ``user_count`` counts them all.
    """

    id: int
    type_name: str
    reason: str
    users: Tuple[int, ...]
    user_count: int


@dataclass(frozen=True)
class RemovalReport:
    """What :meth:`IfcModel.remove_product` or :meth:`IfcModel.purge` did,
    or, for a dry run (``applied`` false), would do. Every list is in id
    order."""

    removed: Tuple[RemovedEntity, ...]
    kept: Tuple[KeptEntity, ...]
    detached: Tuple[int, ...]
    rebased: Tuple[int, ...]
    applied: bool


@dataclass(frozen=True)
class HistoryState:
    """How much history :meth:`IfcModel.history` reports: the bound on undo
    entries (``limit``, 0 while history is off) and the entries
    :meth:`IfcModel.undo` (``undo``) and :meth:`IfcModel.redo` (``redo``)
    can step through."""

    limit: int
    undo: int
    redo: int


@dataclass(frozen=True)
class HistoryChange:
    """What :meth:`IfcModel.undo` or :meth:`IfcModel.redo` restored:
    entities ``created`` (absent before, present after), ``removed`` and
    ``modified``, and whether the file ``header`` changed."""

    created: Tuple[int, ...]
    removed: Tuple[int, ...]
    modified: Tuple[int, ...]
    header: bool


@dataclass(frozen=True)
class CopiedEntity:
    """An original and its copy (or, in :attr:`CopyReport.reused`, the
    target entity used for it)."""

    original: int
    copy: int
    type_name: str


@dataclass(frozen=True)
class CopyReport:
    """What :meth:`IfcModel.copy_product` or :meth:`IfcModel.append` did,
    or, for a dry run (``applied`` false), would do.

    ``copy`` is the product's copy (``None`` for an append); ``copied``
    every original with its copy, in creation order; ``reused`` (append)
    the source entities the target already holds; ``joined`` the existing
    relationships and layers the copies joined; ``skipped`` the
    relationships of an original the copies do not get; ``regenerated``
    (append) the copies given a new ``GlobalId``.
    """

    copy: Optional[int]
    copied: Tuple[CopiedEntity, ...]
    reused: Tuple[CopiedEntity, ...]
    joined: Tuple[int, ...]
    skipped: Tuple[int, ...]
    regenerated: Tuple[int, ...]
    applied: bool


@dataclass(frozen=True)
class ConvertedValues:
    """Values of one attribute of one entity type that
    :meth:`IfcModel.convert_length_unit` rescaled.

    ``kind`` is ``length``, ``area``, ``volume``, ``inverse-length``,
    ``inverse-area`` or ``map-scale``; ``values`` counts numbers (a point
    has three), ``entities`` the entities holding them."""

    entity_type: str
    attribute: str
    kind: str
    entities: int
    values: int


@dataclass(frozen=True)
class KeptValues:
    """Length-like values of one attribute left as they are, with the
    reason: ``explicit-unit`` (the value states its own unit),
    ``map-unit`` (a map coordinate in the CRS's ``MapUnit``),
    ``unitless-parameter`` (a curve or surface parameter that is an angle,
    a knot or a multiple) or ``unit-not-followed`` (an area or volume while
    the project has no such unit or ``area_and_volume`` is off)."""

    entity_type: str
    attribute: str
    reason: str
    values: int


@dataclass(frozen=True)
class LengthUnitReport:
    """What :meth:`IfcModel.convert_length_unit` did, or, for a dry run
    (``applied`` false), would do. ``from_unit`` and ``to`` name the
    project length unit before and after (``MILLI METRE``, ``foot``); the
    factors multiply lengths, areas and volumes (an area or volume factor
    is ``None`` when that unit did not follow)."""

    from_unit: str
    to: str
    length_factor: float
    area_factor: Optional[float]
    volume_factor: Optional[float]
    length_unit: Optional[int]
    area_unit: Optional[int]
    volume_unit: Optional[int]
    converted: Tuple[ConvertedValues, ...]
    kept: Tuple[KeptValues, ...]
    entities_changed: int
    values_converted: int
    created: Tuple[int, ...]
    removed: Tuple[int, ...]
    applied: bool


@dataclass(frozen=True)
class TableChange:
    """One value :meth:`IfcModel.import_table` changes (#474).

    ``row`` and ``column`` are one-based, the header being row 1; ``key``
    is the row's key and ``path`` the column's value path. ``entity`` is
    the row's entity and ``target_entity`` the one written, which a path
    such as ``type.Name`` finds elsewhere; ``target`` is the attribute
    name or ``Set.Property`` written. ``before`` and ``after`` are cell
    text.
    """

    row: int
    column: int
    key: str
    path: str
    entity: int
    target_entity: int
    target: str
    before: str
    after: str


@dataclass(frozen=True)
class TableRefusal:
    """One refused table, row or cell of :meth:`IfcModel.import_table`.

    ``row`` and ``column`` are one-based and ``None`` for the whole table
    or row. ``code`` is ``malformed-table``, ``invalid-header``,
    ``duplicate-column``, ``no-key-column``, ``ragged-row``,
    ``empty-key``, ``unknown-key``, ``duplicate-key``, ``ambiguous-key``,
    or the error code of a refused write (``type-mismatch``,
    ``invalid-value``, ...). ``span`` is the byte range of a header that
    does not parse.
    """

    row: Optional[int]
    column: Optional[int]
    code: str
    message: str
    span: Optional[Tuple[int, int]]


@dataclass(frozen=True)
class TableImport:
    """What :meth:`IfcModel.import_table` planned, and whether it wrote it.

    Any refusal means nothing was written; ``applied`` is false then, for a
    dry run, and for a table that changes nothing.
    """

    applied: bool
    changes: Tuple[TableChange, ...]
    refusals: Tuple[TableRefusal, ...]


@dataclass(frozen=True)
class ToolChange:
    """Entities :meth:`IfcModel.run_tool` changed in one way (#801);
    ``what`` is that way in words that stay the same."""

    what: str
    entities: Tuple[int, ...]


@dataclass(frozen=True)
class ToolNote:
    """Something :meth:`IfcModel.run_tool` found or could not carry over.

    ``code`` is a short name for its kind that stays the same. ``fixes``
    names how ``doctor`` can fix it, each to pass as ``fix``.
    """

    code: str
    entities: Tuple[int, ...]
    message: str
    fixes: Tuple[str, ...]


@dataclass(frozen=True)
class ToolValue:
    """A number ``cost`` or ``work`` of :meth:`IfcModel.run_tool` worked out;
    ``None`` when the model does not say."""

    name: str
    entity: Optional[int]
    amount: Optional[float]


@dataclass(frozen=True)
class ToolReport:
    """What :meth:`IfcModel.run_tool` did.

    ``applied`` says whether the model was changed, ``entity`` is the schedule
    an import made, and ``files`` names the files written.
    """

    tool: str
    applied: bool
    entity: Optional[int]
    changes: Tuple[ToolChange, ...]
    notes: Tuple[ToolNote, ...]
    values: Tuple[ToolValue, ...]
    files: Tuple[str, ...]


@dataclass(frozen=True)
class Approval:
    """An ``IfcApproval``."""

    #: Its entity id.
    id: int
    #: ``Identifier``.
    identifier: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``Description``.
    description: Optional[str]
    #: ``TimeOfApproval``: ISO 8601 text, or in IFC2X3 a reference to a date
    #: record.
    time_of_approval: Optional["Value"]
    #: ``Status``.
    status: Optional[str]
    #: ``Level``.
    level: Optional[str]
    #: ``Qualifier``.
    qualifier: Optional[str]
    #: ``RequestingApproval``: the actor who asked.
    requesting_approval: Optional[int]
    #: ``GivingApproval``: the actor who agrees.
    giving_approval: Optional[int]
    #: Objects it applies to (``IfcRelAssociatesApproval``), in file order.
    objects: Tuple[int, ...]
    #: Resources it applies to (``IfcResourceApprovalRelationship``), in file
    #: order.
    resources: Tuple[int, ...]
    #: Approvals related to it (``IfcApprovalRelationship``), in file order.
    related_approvals: Tuple[int, ...]


@dataclass(frozen=True)
class Constraint:
    """An ``IfcMetric`` or ``IfcObjective``."""

    #: Its entity id.
    id: int
    #: Its entity type, upper-case: ``IFCMETRIC`` or ``IFCOBJECTIVE``.
    type_name: str
    #: ``Name``.
    name: str
    #: ``Description``.
    description: Optional[str]
    #: ``ConstraintGrade``, such as ``HARD``.
    grade: str
    #: ``UserDefinedGrade``.
    user_defined_grade: Optional[str]
    #: ``ConstraintSource``.
    source: Optional[str]
    #: ``CreatingActor``.
    creating_actor: Optional[int]
    #: ``CreationTime``: ISO 8601 text, or in IFC2X3 a reference to a date record.
    creation_time: Optional["Value"]
    #: A metric's ``Benchmark``, such as ``LESSTHANOREQUALTO``.
    benchmark: Optional[str]
    #: A metric's ``ValueSource``.
    value_source: Optional[str]
    #: A metric's ``DataValue``, typed, or a reference to a table or value.
    data_value: Optional["Value"]
    #: A metric's ``ReferencePath``: the ``IfcReference`` to what it measures.
    reference_path: Optional[int]
    #: An objective's ``ObjectiveQualifier``, such as ``CODECOMPLIANCE``.
    qualifier: Optional[str]
    #: An objective's ``UserDefinedQualifier``.
    user_defined_qualifier: Optional[str]
    #: An objective's ``LogicalAggregator``: how its benchmarks combine.
    logical_aggregator: Optional[str]
    #: An objective's ``BenchmarkValues``, in authored order.
    benchmark_values: Tuple[int, ...]
    #: Objects it applies to (``IfcRelAssociatesConstraint``), in file order.
    objects: Tuple[int, ...]
    #: Resources it applies to (``IfcResourceConstraintRelationship``), in file
    #: order.
    resources: Tuple[int, ...]


@dataclass(frozen=True)
class Control:
    """An ``IfcPermit``, ``IfcProjectOrder``, ``IfcActionRequest`` or
    ``IfcPerformanceHistory``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: ``Description``.
    description: Optional[str]
    #: ``ObjectType``.
    object_type: Optional[str]
    #: ``Identification``, or the IFC2X3 ``PermitID``, ``RequestID`` or ``ID``.
    identification: Optional[str]
    #: ``PredefinedType``.
    predefined_type: Optional[str]
    #: ``Status``.
    status: Optional[str]
    #: ``LongDescription``.
    long_description: Optional[str]
    #: A performance history's ``LifeCyclePhase``.
    life_cycle_phase: Optional[str]
    #: Objects it governs (``IfcRelAssignsToControl``), in file order.
    objects: Tuple[int, ...]


@dataclass(frozen=True)
class ResourceTime:
    """An ``IfcResourceTime``. Dates and durations are ISO 8601 text, usages a
    ratio: 2 is two of it at once."""

    #: Its entity id.
    id: int
    #: ``ScheduleWork``.
    schedule_work: Optional[str]
    #: ``ScheduleUsage``.
    schedule_usage: Optional[float]
    #: ``ScheduleStart``.
    schedule_start: Optional[str]
    #: ``ScheduleFinish``.
    schedule_finish: Optional[str]
    #: ``LevelingDelay``.
    leveling_delay: Optional[str]
    #: ``IsOverAllocated``.
    is_over_allocated: Optional[bool]
    #: ``ActualWork``.
    actual_work: Optional[str]
    #: ``ActualUsage``.
    actual_usage: Optional[float]
    #: ``RemainingWork``.
    remaining_work: Optional[str]
    #: ``RemainingUsage``.
    remaining_usage: Optional[float]
    #: ``Completion``.
    completion: Optional[float]


@dataclass(frozen=True)
class ConstructionResource:
    """An ``IfcConstructionResource``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case, such as ``IFCLABORRESOURCE``.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: ``Identification`` (IFC2X3 ``ResourceIdentifier``).
    identification: Optional[str]
    #: ``LongDescription``.
    long_description: Optional[str]
    #: ``PredefinedType``.
    predefined_type: Optional[str]
    #: The resource it is nested in (``IfcRelNests``), such as its crew.
    parent: Optional[int]
    #: Resources nested in it, in authored order.
    children: Tuple[int, ...]
    #: ``Usage``.
    usage: Optional[ResourceTime]
    #: ``BaseCosts``: ``IfcAppliedValue``s.
    base_costs: Tuple[int, ...]
    #: ``BaseQuantity``: an ``IfcPhysicalQuantity``, in IFC2X3 an
    #: ``IfcMeasureWithUnit``.
    base_quantity: Optional[int]
    #: What it is assigned to (``IfcRelAssignsToResource``), such as the tasks it
    #: works on, in file order.
    objects: Tuple[int, ...]
    #: IFC2X3 ``ResourceGroup``.
    resource_group: Optional[str]
    #: IFC2X3 ``ResourceConsumption``.
    resource_consumption: Optional[str]
    #: IFC2X3 ``SkillSet`` of labour.
    skill_set: Optional[str]
    #: IFC2X3 ``Suppliers`` of a material.
    suppliers: Tuple[int, ...]
    #: IFC2X3 ``UsageRatio`` of a material.
    usage_ratio: Optional[float]
    #: IFC2X3 ``SubContractor`` of a subcontract.
    sub_contractor: Optional[int]
    #: IFC2X3 ``JobDescription`` of a subcontract.
    job_description: Optional[str]


@dataclass(frozen=True)
class Inventory:
    """An ``IfcInventory``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``Description``.
    description: Optional[str]
    #: ``PredefinedType`` (IFC2X3 ``InventoryType``).
    predefined_type: Optional[str]
    #: ``Jurisdiction``: the actor who owns it.
    jurisdiction: Optional[int]
    #: ``ResponsiblePersons``.
    responsible_persons: Tuple[int, ...]
    #: ``LastUpdateDate``: text, or in IFC2X3 a reference to an
    #: ``IfcCalendarDate``.
    last_update_date: Optional["Value"]
    #: ``CurrentValue``: an ``IfcCostValue``.
    current_value: Optional[int]
    #: ``OriginalValue``: an ``IfcCostValue``.
    original_value: Optional[int]
    #: What it lists (``IfcRelAssignsToGroup``), in file order.
    items: Tuple[int, ...]


@dataclass(frozen=True)
class AnalysisModel:
    """An ``IfcStructuralAnalysisModel``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``ObjectType``.
    object_type: Optional[str]
    #: ``PredefinedType``, such as ``LOADING_3D``.
    predefined_type: str
    #: ``OrientationOf2DPlane``.
    orientation_of_2d_plane: Optional[int]
    #: ``LoadedBy``: its load groups.
    loaded_by: Tuple[int, ...]
    #: ``HasResults``: its result groups.
    result_groups: Tuple[int, ...]
    #: ``SharedPlacement``; not in IFC2X3.
    shared_placement: Optional[int]
    #: The members and connections grouped in it (``IfcRelAssignsToGroup``).
    items: Tuple[int, ...]


@dataclass(frozen=True)
class LoadGroup:
    """An ``IfcStructuralLoadGroup`` or ``IfcStructuralLoadCase``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: ``PredefinedType``, such as ``LOAD_CASE``.
    predefined_type: str
    #: ``ActionType``, such as ``PERMANENT_G``.
    action_type: str
    #: ``ActionSource``, such as ``SNOW_S``.
    action_source: str
    #: ``Coefficient``.
    coefficient: Optional[float]
    #: ``Purpose``.
    purpose: Optional[str]
    #: The actions or load groups grouped in it (``IfcRelAssignsToGroup``).
    items: Tuple[int, ...]


@dataclass(frozen=True)
class ResultGroup:
    """An ``IfcStructuralResultGroup``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: ``TheoryType``, such as ``FIRST_ORDER_THEORY``.
    theory_type: str
    #: ``ResultForLoadGroup``.
    result_for_load_group: Optional[int]
    #: ``IsLinear``.
    is_linear: bool
    #: The reactions grouped in it (``IfcRelAssignsToGroup``).
    items: Tuple[int, ...]


@dataclass(frozen=True)
class StructuralMember:
    """An ``IfcStructuralCurveMember`` or ``IfcStructuralSurfaceMember``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: ``PredefinedType``, such as ``RIGID_JOINED_MEMBER`` or ``SHELL``.
    predefined_type: str
    #: A curve member's ``Axis``, the direction of its local z; not in IFC2X3.
    axis: Optional[int]
    #: A surface member's ``Thickness``.
    thickness: Optional[float]


@dataclass(frozen=True)
class BoundaryCondition:
    """An ``IfcBoundaryCondition``. A stiffness is a real, or from IFC4 on a
    boolean: true is rigid, false is free."""

    #: Its entity id.
    id: int
    #: Its entity type, upper-case: at a node, along an edge or on a face.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: Stiffness against moving along X.
    translational_x: Optional["Value"]
    #: Along Y.
    translational_y: Optional["Value"]
    #: Along Z.
    translational_z: Optional["Value"]
    #: Stiffness against turning about X; none on a face.
    rotational_x: Optional["Value"]
    #: About Y.
    rotational_y: Optional["Value"]
    #: About Z.
    rotational_z: Optional["Value"]
    #: ``WarpingStiffness`` of an ``IfcBoundaryNodeConditionWarping``.
    warping: Optional["Value"]


@dataclass(frozen=True)
class StructuralConnection:
    """An ``IfcStructuralPointConnection``, ``IfcStructuralCurveConnection`` or
    ``IfcStructuralSurfaceConnection``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: ``AppliedCondition``: how it is supported.
    applied_condition: Optional[BoundaryCondition]


@dataclass(frozen=True)
class MemberConnection:
    """An ``IfcRelConnectsStructuralMember``."""

    #: Its entity id.
    id: int
    #: ``RelatingStructuralMember``.
    member: int
    #: ``RelatedStructuralConnection``.
    connection: int
    #: ``AppliedCondition``: how the member is held at the connection, such as a
    #: hinge.
    applied_condition: Optional[BoundaryCondition]
    #: ``AdditionalConditions``: an ``IfcStructuralConnectionCondition``.
    additional_conditions: Optional[int]
    #: ``SupportedLength``.
    supported_length: Optional[float]
    #: ``ConditionCoordinateSystem``.
    coordinate_system: Optional[int]


@dataclass(frozen=True)
class StructuralActivity:
    """An ``IfcStructuralAction`` or ``IfcStructuralReaction``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: Its entity type, upper-case, such as ``IFCSTRUCTURALPOINTACTION``.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: Whether it is a reaction, not an action.
    is_reaction: bool
    #: The member, connection or element it acts on
    #: (``IfcRelConnectsStructuralActivity``).
    target: Optional[int]
    #: ``AppliedLoad``: one of the loads.
    load: int
    #: ``GlobalOrLocal``: ``GLOBAL_COORDS`` or ``LOCAL_COORDS``.
    coordinate_system: str
    #: ``PredefinedType``, such as ``CONST``; not of a point activity.
    predefined_type: Optional[str]
    #: An action's ``DestabilizingLoad``.
    destabilizing_load: Optional[bool]
    #: ``ProjectedOrTrue``, such as ``TRUE_LENGTH``.
    projected_or_true: Optional[str]
    #: IFC2X3 ``CausedBy``: the reaction that causes the action.
    caused_by: Optional[int]


@dataclass(frozen=True)
class LoadComponent:
    """One number of a load."""

    #: The attribute, such as ``ForceZ``.
    name: str
    #: Its value.
    value: float


@dataclass(frozen=True)
class LoadLocation:
    """Where one load of a configuration acts."""

    #: One length along a curve, or two on a surface.
    coordinates: Tuple[float, ...]


@dataclass(frozen=True)
class StructuralLoad:
    """An ``IfcStructuralLoad``."""

    #: Its entity id.
    id: int
    #: Its entity type, upper-case, such as ``IFCSTRUCTURALLOADSINGLEFORCE``.
    type_name: str
    #: ``Name``.
    name: Optional[str]
    #: Its stated numbers, in the order of its attributes; an unset one is not
    #: listed.
    components: Tuple[LoadComponent, ...]
    #: The loads of an ``IfcStructuralLoadConfiguration``, in order.
    values: Tuple[int, ...]
    #: Where each of ``values`` acts, when stated.
    locations: Tuple[LoadLocation, ...]


@dataclass(frozen=True)
class StructuralAnalysis:
    """Everything the file states for structural analysis, each list in file
    order."""

    #: ``IfcStructuralAnalysisModel``s.
    models: Tuple[AnalysisModel, ...]
    #: ``IfcStructuralLoadGroup``s, load cases included.
    load_groups: Tuple[LoadGroup, ...]
    #: ``IfcStructuralResultGroup``s.
    result_groups: Tuple[ResultGroup, ...]
    #: ``IfcStructuralMember``s.
    members: Tuple[StructuralMember, ...]
    #: ``IfcStructuralConnection``s: supports and joints.
    connections: Tuple[StructuralConnection, ...]
    #: ``IfcRelConnectsStructuralMember``s: which connection holds which member.
    member_connections: Tuple[MemberConnection, ...]
    #: ``IfcStructuralActivity``s: actions and reactions.
    activities: Tuple[StructuralActivity, ...]
    #: ``IfcStructuralLoad``s, which the activities name.
    loads: Tuple[StructuralLoad, ...]


@dataclass(frozen=True)
class PresentationLayer:
    """An ``IfcPresentationLayerAssignment``, with or without a style."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: str
    #: ``Description``.
    description: Optional[str]
    #: ``Identifier``.
    identifier: Optional[str]
    #: ``AssignedItems``: representations and representation items.
    items: Tuple[int, ...]
    #: ``LayerOn``; only of an ``IfcPresentationLayerWithStyle``, as the next
    #: three.
    is_on: Optional[bool]
    #: ``LayerFrozen``.
    is_frozen: Optional[bool]
    #: ``LayerBlocked``.
    is_blocked: Optional[bool]
    #: ``LayerStyles``.
    styles: Tuple[int, ...]


@dataclass(frozen=True)
class StyledItem:
    """An ``IfcStyledItem``."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: Optional[str]
    #: The ``IfcRepresentationItem`` it styles; none when it styles a material.
    item: Optional[int]
    #: Its styles, those of an ``IfcPresentationStyleAssignment`` in its place.
    styles: Tuple[int, ...]


@dataclass(frozen=True)
class StyleColour:
    """An ``IfcColour``."""

    #: Its entity id.
    id: int
    #: ``Name``: of a predefined colour, such as ``red``, what it is.
    name: Optional[str]
    #: Red, green and blue, 0 to 1; empty for a colour the file only names, such as
    #: ``by layer``.
    rgb: Tuple[float, ...]


@dataclass(frozen=True)
class ColourOrFactor:
    """An ``IfcColourOrFactor``: one of the two."""

    #: A colour of its own.
    colour: Optional[StyleColour]
    #: A factor of the surface colour.
    factor: Optional[float]


@dataclass(frozen=True)
class SurfaceRendering:
    """The reflectance data of an ``IfcSurfaceStyleRendering``."""

    #: Its entity id.
    id: int
    #: ``ReflectanceMethod``, such as ``PHONG``.
    reflectance_method: str
    #: ``DiffuseColour``.
    diffuse: Optional[ColourOrFactor]
    #: ``TransmissionColour``.
    transmission: Optional[ColourOrFactor]
    #: ``DiffuseTransmissionColour``.
    diffuse_transmission: Optional[ColourOrFactor]
    #: ``ReflectionColour``.
    reflection: Optional[ColourOrFactor]
    #: ``SpecularColour``.
    specular: Optional[ColourOrFactor]
    #: ``SpecularHighlight``: an exponent or a roughness, typed.
    specular_highlight: Optional["Value"]


@dataclass(frozen=True)
class SurfaceStyle:
    """An ``IfcSurfaceStyle``."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: Optional[str]
    #: ``Side``: ``POSITIVE``, ``NEGATIVE`` or ``BOTH``.
    side: str
    #: ``SurfaceColour`` of its shading or rendering.
    colour: Optional[StyleColour]
    #: ``Transparency``: 0 opaque, 1 clear.
    transparency: Optional[float]
    #: Its ``IfcSurfaceStyleRendering``.
    rendering: Optional[SurfaceRendering]
    #: ``IfcSurfaceTexture``s of its ``IfcSurfaceStyleWithTextures``.
    textures: Tuple[int, ...]
    #: ``Styles``: every element, those above and lighting, refraction or an
    #: external style.
    elements: Tuple[int, ...]


@dataclass(frozen=True)
class CurveStyle:
    """An ``IfcCurveStyle``."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: Optional[str]
    #: ``CurveColour``.
    colour: Optional[StyleColour]
    #: ``CurveWidth``, typed, or a reference to a measure with a unit.
    width: Optional["Value"]
    #: ``CurveFont``: a reference to a font, its scaling or a predefined one.
    font: Optional["Value"]
    #: ``ModelOrDraughting``; not in IFC2X3.
    model_or_draughting: Optional[bool]


@dataclass(frozen=True)
class FillStyle:
    """An ``IfcFillAreaStyle``."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: Optional[str]
    #: The solid colour among its fills.
    colour: Optional[StyleColour]
    #: ``FillStyles``: every fill, the colour and hatchings, tiles or external
    #: ones.
    fills: Tuple[int, ...]
    #: ``ModelOrDraughting`` (IFC4X3 ``ModelorDraughting``); not in IFC2X3.
    model_or_draughting: Optional[bool]


@dataclass(frozen=True)
class TextStyle:
    """An ``IfcTextStyle`` with its ``IfcTextStyleFontModel``."""

    #: Its entity id.
    id: int
    #: ``Name``.
    name: Optional[str]
    #: ``TextFontStyle``: the font it names.
    font: int
    #: ``FontFamily``: the names to try, in order; empty for an external font.
    font_family: Tuple[str, ...]
    #: ``FontStyle``, such as ``italic``.
    font_style: Optional[str]
    #: ``FontVariant``, such as ``small-caps``.
    font_variant: Optional[str]
    #: ``FontWeight``, such as ``700``.
    font_weight: Optional[str]
    #: ``FontSize``, typed.
    font_size: Optional["Value"]


@dataclass(frozen=True)
class Styles:
    """Every style and layer the file states, each list in file order."""

    #: ``IfcPresentationLayerAssignment``s.
    layers: Tuple[PresentationLayer, ...]
    #: ``IfcStyledItem``s.
    styled_items: Tuple[StyledItem, ...]
    #: ``IfcSurfaceStyle``s.
    surface_styles: Tuple[SurfaceStyle, ...]
    #: ``IfcCurveStyle``s.
    curve_styles: Tuple[CurveStyle, ...]
    #: ``IfcFillAreaStyle``s.
    fill_styles: Tuple[FillStyle, ...]
    #: ``IfcTextStyle``s.
    text_styles: Tuple[TextStyle, ...]


@dataclass(frozen=True)
class HorizontalSegment:
    """An ``IfcAlignmentHorizontalSegment``."""

    #: Its entity id.
    id: int
    #: ``PredefinedType``, such as ``LINE``, ``CIRCULARARC`` or ``CLOTHOID``.
    predefined_type: str
    #: ``StartPoint``: x and y, metres.
    start_point: Tuple[float, ...]
    #: ``StartDirection``, radians from the x axis.
    start_direction: float
    #: ``StartRadiusOfCurvature``, metres; 0 is straight, positive turns left.
    start_radius: float
    #: ``EndRadiusOfCurvature``.
    end_radius: float
    #: ``SegmentLength``, metres.
    length: float
    #: ``GravityCenterLineHeight`` of a Viennese bend, metres.
    gravity_center_line_height: Optional[float]


@dataclass(frozen=True)
class VerticalSegment:
    """An ``IfcAlignmentVerticalSegment``."""

    #: Its entity id.
    id: int
    #: ``PredefinedType``, such as ``CONSTANTGRADIENT`` or ``PARABOLICARC``.
    predefined_type: str
    #: ``StartDistAlong``, metres along the horizontal layout.
    start_distance: float
    #: ``HorizontalLength``, metres.
    length: float
    #: ``StartHeight``, metres.
    start_height: float
    #: ``StartGradient``: 0.02 rises 2 %.
    start_gradient: float
    #: ``EndGradient``.
    end_gradient: float
    #: ``RadiusOfCurvature`` of an arc, metres.
    radius_of_curvature: Optional[float]


@dataclass(frozen=True)
class CantSegment:
    """An ``IfcAlignmentCantSegment``."""

    #: Its entity id.
    id: int
    #: ``PredefinedType``, such as ``CONSTANTCANT`` or ``LINEARTRANSITION``.
    predefined_type: str
    #: ``StartDistAlong``, metres along the horizontal layout.
    start_distance: float
    #: ``HorizontalLength``, metres.
    length: float
    #: ``StartCantLeft``, metres.
    start_cant_left: float
    #: ``EndCantLeft``; unset when the cant stays.
    end_cant_left: Optional[float]
    #: ``StartCantRight``, metres.
    start_cant_right: float
    #: ``EndCantRight``; unset when the cant stays.
    end_cant_right: Optional[float]


@dataclass(frozen=True)
class AlignmentStation:
    """An ``IfcReferent`` with a ``Pset_Stationing``."""

    #: The ``IfcReferent``.
    referent: int
    #: Where it is, metres along the alignment.
    distance: float
    #: ``Station``: what is counted from here on, metres.
    station: float
    #: ``IncomingStation``: what was counted up to here, at a station equation.
    incoming_station: Optional[float]
    #: ``HasIncreasingStation``; true when it is not stated.
    is_increasing: bool


@dataclass(frozen=True)
class Alignment:
    """An ``IfcAlignment``."""

    #: Its entity id.
    id: int
    #: ``GlobalId``.
    global_id: Optional[str]
    #: ``Name``.
    name: Optional[str]
    #: The alignment it is a part of (``IfcRelAggregates``).
    parent: Optional[int]
    #: Alignments that are part of it, such as one per track.
    children: Tuple[int, ...]
    #: The ``IfcAlignmentHorizontal`` that governs it: its own, or for a child
    #: without one its parent's.
    horizontal_layout: Optional[int]
    #: The segments of its own horizontal layout, in order; the last has no length.
    horizontal: Tuple[HorizontalSegment, ...]
    #: The segments of its vertical layout.
    vertical: Tuple[VerticalSegment, ...]
    #: The segments of its cant layout.
    cant: Tuple[CantSegment, ...]
    #: ``RailHeadDistance`` of the cant layout, metres.
    rail_head_distance: Optional[float]
    #: Its stationing: where which station applies, ascending.
    stations: Tuple[AlignmentStation, ...]
    #: Products it positions (``IfcRelPositions``), referents included.
    positioned: Tuple[int, ...]


@dataclass(frozen=True)
class EntityInfo:
    """An entity type, as the declared release defines it."""

    #: The declared name, in the schema's spelling.
    name: str
    #: Whether it is ``ABSTRACT``: no file has an instance of exactly this type.
    is_abstract: bool
    #: Its supertypes, nearest first.
    supertypes: Tuple[str, ...]
    #: Its direct subtypes.
    subtypes: Tuple[str, ...]
    #: Its explicit attributes in slot order, inherited first.
    attributes: Tuple[AttributeInfo, ...]
    #: Its ``INVERSE`` attributes, inherited first.
    inverse_attributes: Tuple[InverseAttributeInfo, ...]


@dataclass(frozen=True)
class TypeInfo:
    """A type that is not an entity, as the declared release defines it."""

    #: The declared name, in the schema's spelling.
    name: str
    #: ``ENUMERATION``, ``SELECT`` or ``DEFINED``.
    kind: str
    #: The values of an enumeration, or the types a select names.
    items: Tuple[str, ...]
    #: What a defined type is, such as ``REAL`` or ``IfcLengthMeasure``.
    definition: Optional[str]


_RECORDS = {
    cls.__name__: cls
    for cls in (
        Property,
        PropertySet,
        PropertyRefusal,
        ObjectPropertySets,
        PropertyEnumeration,
        PropertyBounds,
        PropertyTableRow,
        PropertyTable,
        ResolvedUnit,
        SpatialNode,
        SpatialDanglingReference,
        SpatialAnomaly,
        SpatialTree,
        ClassificationSystem,
        Classification,
        MaterialRef,
        MaterialLayer,
        MaterialProfile,
        MaterialConstituent,
        MaterialUsage,
        MaterialAssignment,
        System,
        SystemAnomaly,
        Systems,
        UnitBasis,
        CostValue,
        CostItem,
        CostSchedule,
        CostAnomaly,
        Cost,
        EntityInfo,
        TypeInfo,
        HorizontalSegment,
        VerticalSegment,
        CantSegment,
        AlignmentStation,
        Alignment,
        PresentationLayer,
        StyledItem,
        StyleColour,
        ColourOrFactor,
        SurfaceRendering,
        SurfaceStyle,
        CurveStyle,
        FillStyle,
        TextStyle,
        Styles,
        AnalysisModel,
        LoadGroup,
        ResultGroup,
        StructuralMember,
        BoundaryCondition,
        StructuralConnection,
        MemberConnection,
        StructuralActivity,
        LoadComponent,
        LoadLocation,
        StructuralLoad,
        StructuralAnalysis,
        ResourceTime,
        ConstructionResource,
        Inventory,
        Approval,
        Constraint,
        Control,
        WorkControl,
        TaskTime,
        ScheduledTask,
        TaskSequence,
        TimePeriod,
        RecurrencePattern,
        WorkTime,
        WorkCalendar,
        ScheduledEvent,
        Schedule,
        WorkingDay,
        PlannedTask,
        CriticalPath,
        ProjectedCrs,
        LengthUnit,
        MapConversion,
        PropertyEditResult,
        AttributeInfo,
        InverseAttributeInfo,
        InverseReference,
        AuthoringResult,
        RemovedEntity,
        KeptEntity,
        RemovalReport,
        HistoryState,
        HistoryChange,
        CopiedEntity,
        CopyReport,
        ConvertedValues,
        KeptValues,
        LengthUnitReport,
        TableChange,
        TableRefusal,
        ToolChange,
        ToolNote,
        ToolReport,
        ToolValue,
        TableImport,
    )
}


# Record fields whose wire name is a Python keyword.
_KEYWORD_FIELDS = {("LengthUnitReport", "from"): "from_unit"}


def _from_wire(data: Any) -> Any:
    """Build a record, a value or a tuple from the native layer's wire form."""
    if isinstance(data, dict):
        if "_record" in data:
            name = data["_record"]
            fields: Dict[str, Any] = {
                _KEYWORD_FIELDS.get((name, key), key): _from_wire(value)
                for key, value in data.items()
                if key != "_record"
            }
            return _RECORDS[name](**fields)
        return _value_from_wire(data)
    if isinstance(data, list):
        return tuple(_from_wire(item) for item in data)
    return data


__all__ = sorted([*_RECORDS, "PropertyEdit", "AuthorOp", "HANDLE_BASE", "handle"])
