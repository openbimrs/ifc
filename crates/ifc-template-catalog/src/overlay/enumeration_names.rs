//! The enumerations of the IFC4 ADD2 TC1 properties whose PSD XML leaves
//! `<EnumList />` unnamed (#628).
//!
//! The specification's own page of each property set names the enumeration.
//! The names were read from the 35 rows of those pages on 2026-12-24.

use crate::definition::CatalogEdition;

use super::{Patch, PatchOperation};

/// `(property set, property, schema folder of its page, enumeration)`.
const NAMES: [(&str, &str, &str, &str); 35] = [
    (
        "Pset_ActuatorTypeCommon",
        "Status",
        "ifcbuildingcontrolsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_AirToAirHeatRecoveryTypeCommon",
        "HeatTransferType",
        "ifchvacdomain",
        "PEnum_HeatTransferType",
    ),
    (
        "Pset_BeamCommon",
        "Status",
        "ifcsharedbldgelements",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_CivilElementCommon",
        "Status",
        "ifcproductextension",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_CoilTypeCommon",
        "Status",
        "ifchvacdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_CondenserTypeCommon",
        "Status",
        "ifchvacdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_CooledBeamTypeCommon",
        "Status",
        "ifchvacdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_CooledBeamTypeCommon",
        "PipeConnection",
        "ifchvacdomain",
        "PEnum_CooledBeamPipeConnection",
    ),
    (
        "Pset_CooledBeamTypeCommon",
        "WaterFlowControlSystemType",
        "ifchvacdomain",
        "PEnum_CooledBeamWaterFlowControlSystemType",
    ),
    (
        "Pset_CooledBeamTypeCommon",
        "IntegratedLightingType",
        "ifchvacdomain",
        "PEnum_CooledBeamIntegratedLightingType",
    ),
    (
        "Pset_DistributionPortTypeCable",
        "ConnectionGender",
        "ifcsharedbldgserviceelements",
        "PEnum_DistributionPortGender",
    ),
    (
        "Pset_DistributionPortTypeCable",
        "ConductorFunction",
        "ifcsharedbldgserviceelements",
        "PEnum_ConductorFunctionEnum",
    ),
    (
        "Pset_ElectricalDeviceCommon",
        "InsulationStandardClass",
        "ifcelectricaldomain",
        "PEnum_InsulationStandardClass",
    ),
    (
        "Pset_ElementAssemblyCommon",
        "Status",
        "ifcproductextension",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_ElementComponentCommon",
        "DeliveryType",
        "ifcsharedcomponentelements",
        "PEnum_ElementComponentDeliveryType",
    ),
    (
        "Pset_ElementComponentCommon",
        "CorrosionTreatment",
        "ifcsharedcomponentelements",
        "PEnum_ElementComponentCorrosionTreatment",
    ),
    (
        "Pset_FurnitureTypeCommon",
        "Status",
        "ifcsharedfacilitieselements",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_LampTypeCommon",
        "LampBallastType",
        "ifcelectricaldomain",
        "PEnum_LampBallastType",
    ),
    (
        "Pset_LampTypeCommon",
        "LampCompensationType",
        "ifcelectricaldomain",
        "PEnum_LampCompensationType",
    ),
    (
        "Pset_PileCommon",
        "Status",
        "ifcstructuralelementsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_ReinforcingBarCommon",
        "Status",
        "ifcstructuralelementsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_ReinforcingBarCommon",
        "BarSurface",
        "ifcstructuralelementsdomain",
        "PEnum_ReinforcementBarSurface",
    ),
    (
        "Pset_ReinforcingMeshCommon",
        "Status",
        "ifcstructuralelementsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_ReinforcingMeshCommon",
        "LongitudinalBarSurface",
        "ifcstructuralelementsdomain",
        "PEnum_ReinforcementBarSurface",
    ),
    (
        "Pset_ReinforcingMeshCommon",
        "TransverseBarSurface",
        "ifcstructuralelementsdomain",
        "PEnum_ReinforcementBarSurface",
    ),
    (
        "Pset_SanitaryTerminalTypeCommon",
        "Status",
        "ifcplumbingfireprotectiondomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_SensorTypeCommon",
        "Status",
        "ifcbuildingcontrolsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_SolarDeviceTypeCommon",
        "Status",
        "ifcelectricaldomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_TankOccurrence",
        "TankComposition",
        "ifchvacdomain",
        "PEnum_TankComposition",
    ),
    (
        "Pset_TendonAnchorCommon",
        "Status",
        "ifcstructuralelementsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_TendonCommon",
        "Status",
        "ifcstructuralelementsdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_ValveTypeCommon",
        "Status",
        "ifchvacdomain",
        "PEnum_ElementStatus",
    ),
    (
        "Pset_ValveTypeCommon",
        "ValveOperation",
        "ifchvacdomain",
        "PEnum_ValveOperation",
    ),
    (
        "Pset_ValveTypeCommon",
        "ValveMechanism",
        "ifchvacdomain",
        "PEnum_ValveMechanism",
    ),
    (
        "Pset_VibrationIsolatorTypeCommon",
        "Status",
        "ifchvacdomain",
        "PEnum_ElementStatus",
    ),
];

/// One patch for each unnamed enumeration, in the order of the sets.
pub(super) fn patches() -> impl Iterator<Item = Patch> {
    NAMES
        .iter()
        .zip(4..)
        .map(|(&(target, member, folder, name), number)| Patch {
            id: format!("NEH-IFC4-PSD-{number:04}"),
            edition: CatalogEdition::Ifc4Add2Tc1,
            target_template: target.into(),
            rationale: format!(
                "The PSD XML publishes {member} with an unnamed EnumList; the page of the set \
                 names the enumeration"
            ),
            evidence: format!(
                "IFC4 ADD2 TC1 HTML/schema/{folder}/pset/{}.htm: {member}, P_ENUMERATEDVALUE / \
                 IfcLabel / {name}; psd/{target}.xml: {member} has an empty EnumList name",
                target.to_ascii_lowercase()
            ),
            operation: PatchOperation::NameEnumeration {
                member: member.into(),
                name: name.into(),
            },
        })
}
