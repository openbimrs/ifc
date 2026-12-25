//! Rules over profile dimensions and how members state their profile (#570).
//!
//! # `IfcIShapeProfileDef`, `IfcTShapeProfileDef`
//!
//! ```text
//! IFC2X3    I  WR1, WR2, WR3
//! IFC4, 4X3 I  ValidFlangeThickness : (2. * FlangeThickness) < OverallDepth
//!              ValidWebThickness    : WebThickness < OverallWidth
//!              ValidFilletRadius    : NOT(EXISTS(FilletRadius)) OR
//!                (FilletRadius <= (OverallWidth - WebThickness)/2.) AND
//!                (FilletRadius <= (OverallDepth - (2. * FlangeThickness))/2.)
//! IFC2X3    T  WR1, WR2
//! IFC4, 4X3 T  ValidFlangeThickness : FlangeThickness < Depth
//!              ValidWebThickness    : WebThickness < FlangeWidth
//! ```
//!
//! IFC2X3 writes the flange rule as `FlangeThickness < (OverallDepth / 2.)`,
//! which is the same number compared. There `IfcAsymmetricIShapeProfileDef` is
//! a subtype of the I-shape and inherits the rules; from IFC4 on it is not.
//!
//! # `HasMaterialProfileSetUsage`
//!
//! IFC4's `IfcBeamStandardCase`, `IfcColumnStandardCase` and
//! `IfcMemberStandardCase` each need exactly one `IfcRelAssociatesMaterial`
//! that relates the element itself to an `IfcMaterialProfileSetUsage`. One on
//! its type does not count, and no relation at all breaks the rule. IFC4X3 has
//! no standard cases.
//!
//! # `IfcCardinalPointReference.GreaterThanZero`
//!
//! A rule of a defined type binds every value declared to be of it. The
//! attributes are found in the release's own tables.

use std::collections::BTreeMap;

use ifc_model::{EntityId, Value};

use super::builtin::{instances, Rule};
use super::operand::Site;
use crate::report::{Finding, Report};

/// The number in `attribute`; `None` when it is unset, or unreadable, which is
/// then reported.
fn number(site: &Site<'_>, attribute: &str, report: &mut Report) -> Option<f64> {
    let index = site.slot(attribute, report)?;
    let value = site.value(index)?;
    let number = value.unwrap_typed().as_f64();
    if number.is_none() {
        site.unreadable(index, attribute, "a number", value, report);
    }
    number
}

/// `smaller`, `factor` times, is below `larger`.
pub(super) fn below(
    rule: &Rule<'_>,
    factor: f64,
    smaller: &str,
    larger: &str,
    report: &mut Report,
) {
    for (id, entity) in rule.instances() {
        let site = rule.site(id, entity);
        let values = (
            number(&site, smaller, report),
            number(&site, larger, report),
        );
        let (Some(small), Some(large)) = values else {
            continue;
        };
        if factor * small < large {
            continue;
        }
        let Some(index) = site.lookup(smaller) else {
            continue;
        };
        let times = if factor == 1.0 {
            String::new()
        } else {
            format!("{factor} times ")
        };
        report.push(Finding::error(
            site.rule,
            site.path(index, smaller),
            format!("{times}{smaller} {small} is not less than {larger} {large}"),
        ));
    }
}

/// `IfcIShapeProfileDef.ValidFilletRadius`: the fillets fit between web and
/// flange edge, and between the flanges.
pub(super) fn i_shape_fillet(rule: &Rule<'_>, report: &mut Report) {
    const RADIUS: &str = "FilletRadius";
    for (id, entity) in rule.instances() {
        let site = rule.site(id, entity);
        // `NOT(EXISTS(FilletRadius)) OR ...`: unset satisfies the rule.
        let Some(radius) = number(&site, RADIUS, report) else {
            continue;
        };
        let mut read = |attribute| number(&site, attribute, report);
        let dimensions = [
            read("OverallWidth"),
            read("WebThickness"),
            read("OverallDepth"),
            read("FlangeThickness"),
        ];
        let [Some(width), Some(web), Some(depth), Some(flange)] = dimensions else {
            continue;
        };
        let most = ((width - web) / 2.0).min((depth - 2.0 * flange) / 2.0);
        if radius > most {
            if let Some(index) = site.lookup(RADIUS) {
                report.push(Finding::error(
                    site.rule,
                    site.path(index, RADIUS),
                    format!("FilletRadius {radius} is more than the {most} beside the web"),
                ));
            }
        }
    }
}

/// `HasMaterialProfileSetUsage`: exactly one material association of the
/// element itself names an `IfcMaterialProfileSetUsage`.
pub(super) fn has_profile_set_usage(rule: &Rule<'_>, report: &mut Report) {
    const MATERIAL: &str = "RelatingMaterial";
    let members = rule.instances();
    if members.is_empty() {
        return;
    }
    let mut usages: BTreeMap<EntityId, usize> = BTreeMap::new();
    for (id, entity) in instances(rule.model, rule.schema, "IfcRelAssociatesMaterial") {
        let site = rule.site(id, entity);
        let (Some(material), Some(related)) = (
            site.slot(MATERIAL, report),
            site.slot("RelatedObjects", report),
        ) else {
            continue;
        };
        // Only relations to a member decide the rule; another's damage is not
        // this rule's finding.
        let mut objects = Vec::new();
        if let Some(value) = site.value(related) {
            value.for_each_ref(&mut |object| {
                if members.binary_search_by_key(&object, |(id, _)| *id).is_ok() {
                    objects.push(object);
                }
            });
        }
        if objects.is_empty() {
            continue;
        }
        let Some(target) = site
            .reference(material, MATERIAL, report)
            .and_then(|target| site.target(rule.model, target, material, MATERIAL, report))
        else {
            continue;
        };
        if rule
            .schema
            .is_a(&target.type_name, "IfcMaterialProfileSetUsage")
        {
            for object in objects {
                *usages.entry(object).or_default() += 1;
            }
        }
    }
    for (id, entity) in members {
        let found = usages.get(&id).copied().unwrap_or_default();
        if found != 1 {
            report.push(Finding::error(
                rule.entry.id,
                crate::report::Path::Entity(id),
                format!(
                    "{} has {found} IfcRelAssociatesMaterial naming an \
                     IfcMaterialProfileSetUsage; it needs exactly one",
                    entity.type_name
                ),
            ));
        }
    }
}

/// `SELF > 0` for every value declared as the defined type `type_name`.
pub(super) fn positive_integer(rule: &Rule<'_>, type_name: &str, report: &mut Report) {
    let mut found: Vec<(EntityId, usize)> = Vec::new();
    for (entity, _) in rule.model.type_histogram() {
        let declared = rule.schema.attributes(entity);
        for (index, attribute) in declared.iter().enumerate() {
            if attribute.type_name.eq_ignore_ascii_case(type_name) {
                found.extend(rule.model.of_type(entity).map(|(id, _)| (id, index)));
            }
        }
    }
    found.sort_unstable();
    for (id, index) in found {
        let Some(entity) = rule.model.get(id) else {
            continue;
        };
        let site = rule.site(id, entity);
        let Some(value) = site.value(index) else {
            continue;
        };
        let declared = rule.schema.attribute_names(&entity.type_name);
        let name = declared.get(index).copied().unwrap_or_default();
        match value.unwrap_typed() {
            Value::Integer(number) if *number > 0 => {}
            Value::Integer(number) => report.push(Finding::error(
                site.rule,
                site.path(index, name),
                format!("{name} is {number}; {type_name} is greater than zero"),
            )),
            _ => site.unreadable(index, name, "an integer", value, report),
        }
    }
}
