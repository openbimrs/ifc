//! CSG trees and primitives described in their own item frame (#641).
//!
//! Reads what `lower::boolean` and `lower::csg` lower: an `IfcCsgSolid`
//! contributes nothing but its root, a boolean its operator and two operands,
//! and a primitive its dimensions and `Position`. Nothing is evaluated: a
//! subtraction is reported, not carried out.
//!
//! An operand shared by several booleans is reported once in each, so a file
//! can state a tree far larger than itself; a tree over [`MAX_OPERANDS`] is
//! refused.

use ifc_model::{Entity, EntityId, Model};

use super::{disk, local, BodyKind, CsgOperand, CsgPrimitive};
use crate::error::{GeometryError, GeometryResult};
use crate::resource::placement::axis_placement_transform;
use crate::slots::Slots;
use crate::solid::boolean::BooleanResult;
use crate::solid::csg::{
    pyramid_base_centre, Block, CsgPrimitive3D, CsgSolid, RectangularPyramid, RightCircularCone,
    RightCircularCylinder, Sphere,
};
use crate::solid::halfspace::HalfSpaceSolid;
use crate::transform::Transform;
use crate::units::UnitScale;

/// Booleans nested deeper than this are refused, as lowering refuses them.
const MAX_DEPTH: usize = 64;

/// Operands one item may state, shared ones counted at every use.
const MAX_OPERANDS: usize = 65_536;

const KIND: &str = "boolean operand";

/// Describe one `IfcCsgSolid`, boolean result or CSG primitive.
pub(super) fn describe(
    model: &Model,
    units: &UnitScale,
    id: EntityId,
) -> GeometryResult<CsgOperand> {
    Tree {
        model,
        units,
        item: id,
        active: Vec::new(),
        operands: 0,
    }
    .operand(id, id)
}

struct Tree<'m> {
    model: &'m Model,
    units: &'m UnitScale,
    item: EntityId,
    active: Vec<EntityId>,
    operands: usize,
}

impl Tree<'_> {
    fn operand(&mut self, referrer: EntityId, id: EntityId) -> GeometryResult<CsgOperand> {
        if self.active.contains(&id) {
            return Err(GeometryError::CyclicChain {
                entity: id,
                kind: KIND,
            });
        }
        if self.active.len() >= MAX_DEPTH {
            return Err(GeometryError::ChainTooDeep {
                entity: id,
                kind: KIND,
                limit: MAX_DEPTH,
            });
        }
        let entity = self.model.get(id).ok_or(GeometryError::MissingEntity {
            referrer,
            missing: id,
        })?;
        self.operands += 1;
        if self.operands > MAX_OPERANDS {
            return Err(GeometryError::AggregateTooLarge {
                entity: self.item,
                type_name: "IFCBOOLEANRESULT".to_owned(),
                what: "boolean operands",
                requested: self.operands as u128,
                limit: MAX_OPERANDS,
            });
        }
        self.active.push(id);
        let result = self.describe(id, entity);
        self.active.pop();
        result
    }

    fn describe(&mut self, id: EntityId, entity: &Entity) -> GeometryResult<CsgOperand> {
        let (model, units) = (self.model, self.units);
        let type_name = entity.type_name.to_ascii_uppercase();
        let slots = Slots::new(id, entity);
        let kind = BodyKind::classify(&type_name)
            .ok_or_else(|| slots.unsupported("boolean operand family is not described"))?;
        Ok(match kind {
            BodyKind::Csg if type_name == "IFCCSGSOLID" => {
                let root = CsgSolid::new(id, entity).tree_root_expression()?;
                self.operand(id, root)?
            }
            BodyKind::Csg => {
                let view = BooleanResult::new(id, entity);
                let (first, second) = view.operands()?;
                CsgOperand::Boolean {
                    item: id,
                    operator: view.operator()?,
                    clipping: view.is_clipping(),
                    first: Box::new(self.operand(id, first)?),
                    second: Box::new(self.operand(id, second)?),
                }
            }
            BodyKind::CsgPrimitive => {
                let position = CsgPrimitive3D::new(id, entity).position()?;
                let placement = slots.resolve(model, position)?;
                let mut position =
                    axis_placement_transform(model, position, placement)?.to_metres(units);
                let primitive = primitive(units, id, entity, &type_name)?;
                if let CsgPrimitive::RectangularPyramid { x, y, .. } = primitive {
                    position =
                        position.compose(&Transform::translation(pyramid_base_centre(model, x, y)));
                }
                CsgOperand::Primitive {
                    item: id,
                    primitive,
                    position,
                }
            }
            BodyKind::HalfSpace => {
                let view = HalfSpaceSolid::new(id, entity);
                let base_surface = view.base_surface()?;
                slots.resolve(model, base_surface)?;
                CsgOperand::HalfSpace {
                    item: id,
                    type_name,
                    base_surface,
                    agreement: view.agreement_flag()?,
                }
            }
            BodyKind::SweptDisk => CsgOperand::SweptDisk {
                item: id,
                disk: disk::describe(model, units, id, entity, &type_name)?,
            },
            _ if kind.is_swept_area() => CsgOperand::Swept {
                item: id,
                sweep: Box::new(local::describe(model, units, id, entity)?),
            },
            _ => CsgOperand::Other {
                item: id,
                type_name,
                kind,
            },
        })
    }
}

fn primitive(
    units: &UnitScale,
    id: EntityId,
    entity: &Entity,
    type_name: &str,
) -> GeometryResult<CsgPrimitive> {
    let slots = Slots::new(id, entity);
    // `IfcPositiveLengthMeasure` in every slot.
    let length = |value: GeometryResult<f64>| {
        let value = value?;
        if value > 0.0 && value.is_finite() {
            Ok(units.length(value))
        } else {
            Err(slots.degenerate(format!(
                "a primitive's dimension must be positive and finite, found {value}"
            )))
        }
    };
    Ok(match type_name {
        "IFCBLOCK" => {
            let view = Block::new(id, entity);
            CsgPrimitive::Block {
                x: length(view.x_length())?,
                y: length(view.y_length())?,
                z: length(view.z_length())?,
            }
        }
        "IFCRECTANGULARPYRAMID" => {
            let view = RectangularPyramid::new(id, entity);
            CsgPrimitive::RectangularPyramid {
                x: length(view.x_length())?,
                y: length(view.y_length())?,
                height: length(view.height())?,
            }
        }
        "IFCRIGHTCIRCULARCONE" => {
            let view = RightCircularCone::new(id, entity);
            CsgPrimitive::RightCircularCone {
                height: length(view.height())?,
                bottom_radius: length(view.bottom_radius())?,
            }
        }
        "IFCRIGHTCIRCULARCYLINDER" => {
            let view = RightCircularCylinder::new(id, entity);
            CsgPrimitive::RightCircularCylinder {
                height: length(view.height())?,
                radius: length(view.radius())?,
            }
        }
        "IFCSPHERE" => CsgPrimitive::Sphere {
            radius: length(Sphere::new(id, entity).radius())?,
        },
        _ => return Err(slots.unsupported("CSG primitive family")),
    })
}
