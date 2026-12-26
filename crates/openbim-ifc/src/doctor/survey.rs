//! Measuring a model.

use ifc_geometry::transform::Transform;
use ifc_geometry::{products_world_transforms, units};
use ifc_georef::ProjectToMap;
use ifc_model::{EntityId, Model, Value};
use ifc_schema::Schema;

use super::problem::{Diagnosis, Problem};
use super::Fix;
use crate::georeferencing;
use crate::recipe::context_origin::root_contexts;
use crate::recipe::{all, declared, elements, links, RecipeError};

/// Beyond this, in metres, an `f32` has a step of about a millimetre.
const FAR: f64 = 10_000.0;
/// An object this far from the others, in metres, is not in their project.
const OUTLIER: f64 = 1_000.0;

/// Where the objects are, the outermost hundredth on each side left out.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Extent {
    /// The low corner, metres.
    pub min: [f64; 3],
    /// The high corner, metres.
    pub max: [f64; 3],
    /// How many objects were measured.
    pub objects: usize,
}

/// A building storey.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Storey {
    /// The `IfcBuildingStorey`.
    pub entity: EntityId,
    /// `Name`.
    pub name: Option<String>,
    /// The height of its placement, metres.
    pub height: f64,
}

/// What a model says about where it is, and where its objects are.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Survey {
    /// The project's length unit in metres.
    pub metres_per_unit: f64,
    /// Where the objects are, by their placements alone; `None` for a model
    /// in which no placement says so.
    pub extent: Option<Extent>,
    /// The first context, and the origin it states in metres.
    pub origin: Option<(EntityId, [f64; 3])>,
    /// `TrueNorth` in degrees clockwise from the y axis.
    pub true_north: f64,
    /// The first coordinate operation.
    pub map: Option<ProjectToMap>,
    /// The first site that states a place: latitude and longitude, degrees.
    pub place: Option<(EntityId, [f64; 2])>,
    /// The storeys, lowest first.
    pub storeys: Vec<Storey>,
    /// Objects far from all others, with their distance.
    pub outliers: Vec<(EntityId, f64)>,
    /// Objects whose placement cannot be read. They are not in `extent`.
    pub unresolved: Vec<EntityId>,
    /// Objects placed plumb on the origin of a storey, building or site.
    /// Exporters that write positions into the shapes place every object
    /// there, so this does not say where one is. They are not in `extent`.
    pub unplaced: Vec<EntityId>,
    /// What the model states and could not be read: its coordinate operation
    /// or its site's place. Nothing is compared for these.
    pub unread: Vec<RecipeError>,
    pub(super) frame: Transform,
}

impl Survey {
    /// Measure `model`.
    ///
    /// # Errors
    ///
    /// [`RecipeError::Schema`]; [`RecipeError::Geometry`] for a project without
    /// a usable length unit or a context that cannot be read.
    pub fn of(model: &Model) -> Result<Self, RecipeError> {
        let schema = declared(model)?;
        let scale = units::resolve(model)?;
        let contexts = root_contexts(model)?;
        let frame = contexts
            .first()
            .map_or_else(Transform::identity, |(_, frame)| frame.to_metres(&scale));
        let mut unread = Vec::new();
        let map = georeferencing(model).unwrap_or_else(|error| {
            unread.push(RecipeError::Georeferencing(error));
            Vec::new()
        });
        let place = place(model, scale.length_to_metres).unwrap_or_else(|error| {
            unread.push(error);
            None
        });

        let mut positions = Vec::new();
        let mut unresolved = Vec::new();
        // A product without a placement is at the origin only by default.
        let placed = elements(model, schema)
            .into_iter()
            .filter(|id| !links::ends(model, schema, *id, "ObjectPlacement").is_empty());
        let shared = structure_origins(model, schema, &scale);
        let mut unplaced = Vec::new();
        for (id, at) in products_world_transforms(model, &scale, placed) {
            match at {
                Ok(at) if shared.iter().any(|origin| plumb(origin, &at.origin)) => {
                    unplaced.push(id);
                }
                Ok(at) => positions.push((id, at.origin)),
                Err(_) => unresolved.push(id),
            }
        }
        let extent = extent(&positions);
        let storeys = all(model, schema, "IfcBuildingStorey");
        let mut storeys: Vec<Storey> = products_world_transforms(model, &scale, storeys)
            .into_iter()
            .filter_map(|(entity, at)| {
                let name = links::value(model, schema, entity, "Name");
                Some(Storey {
                    entity,
                    name: name.and_then(Value::as_text).map(str::to_owned),
                    height: at.ok()?.origin[2],
                })
            })
            .collect();
        storeys.sort_by(|a, b| a.height.total_cmp(&b.height));
        Ok(Self {
            metres_per_unit: scale.length_to_metres,
            origin: contexts.first().map(|(id, _)| (*id, frame.origin)),
            true_north: true_north(model),
            map: map.into_iter().next(),
            place,
            storeys,
            outliers: extent.map_or_else(Vec::new, |extent| outliers(&positions, &extent)),
            extent,
            unresolved,
            unplaced,
            unread,
            frame,
        })
    }

    /// Problems the model has on its own.
    #[must_use]
    pub fn examine(&self) -> Vec<Diagnosis> {
        let mut found = Vec::new();
        let Some(extent) = self.extent else {
            return found;
        };
        let centre = extent.centre();
        let distance = centre[0].hypot(centre[1]);
        if distance > FAR {
            // Whole hundreds, so that the new origin is easy to state.
            let at = [
                (centre[0] / 100.0).round() * 100.0,
                (centre[1] / 100.0).round() * 100.0,
                0.0,
            ];
            found.push(Diagnosis {
                problem: Problem::FarFromOrigin { centre, distance },
                entities: Vec::new(),
                fixes: vec![Fix::Origin { at }],
                // Without a map conversion the old position is lost.
                certain: self.map.is_some(),
            });
        }
        if let Some(farthest) = self.outliers.iter().map(|(_, d)| *d).max_by(f64::total_cmp) {
            found.push(Diagnosis {
                problem: Problem::Outliers { distance: farthest },
                entities: self.outliers.iter().map(|(id, _)| *id).collect(),
                fixes: Vec::new(),
                certain: false,
            });
        }
        found
    }
}

impl Extent {
    /// The middle.
    #[must_use]
    pub fn centre(&self) -> [f64; 3] {
        std::array::from_fn(|i| f64::midpoint(self.min[i], self.max[i]))
    }

    /// The longer side on the ground.
    pub(super) fn size(&self) -> f64 {
        (self.max[0] - self.min[0]).max(self.max[1] - self.min[1])
    }

    /// The box around this one after `by`.
    pub(super) fn moved(&self, by: &Transform) -> Self {
        let mut moved = Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            objects: self.objects,
        };
        for corner in 0..8 {
            let point = by.apply(std::array::from_fn(|i| {
                if corner >> i & 1 == 0 {
                    self.min[i]
                } else {
                    self.max[i]
                }
            }));
            for (i, value) in point.into_iter().enumerate() {
                moved.min[i] = moved.min[i].min(value);
                moved.max[i] = moved.max[i].max(value);
            }
        }
        moved
    }

    /// The share of the smaller of the two that lies within the other, seen
    /// from above.
    pub(super) fn overlap(&self, other: &Self) -> f64 {
        // A row of objects has no area; give every box a metre.
        let side = |e: &Self, i: usize| (e.max[i] - e.min[i]).max(1.0);
        let shared = |i: usize| {
            let (a, b) = (self.centre()[i], other.centre()[i]);
            let (ha, hb) = (side(self, i) / 2.0, side(other, i) / 2.0);
            ((a + ha).min(b + hb) - (a - ha).max(b - hb)).max(0.0)
        };
        let smaller = (side(self, 0) * side(self, 1)).min(side(other, 0) * side(other, 1));
        (shared(0) * shared(1) / smaller).min(1.0)
    }

    /// The clear distance on the ground, 0 when the boxes touch.
    pub(super) fn gap(&self, other: &Self) -> f64 {
        let apart = |i: usize| {
            (self.min[i] - other.max[i])
                .max(other.min[i] - self.max[i])
                .max(0.0)
        };
        apart(0).hypot(apart(1))
    }
}

/// Where the sites, buildings and storeys are placed, each place on the
/// ground once.
fn structure_origins(model: &Model, schema: &Schema, scale: &units::UnitScale) -> Vec<[f64; 3]> {
    let structure = ["IfcSite", "IfcBuilding", "IfcBuildingStorey"]
        .into_iter()
        .flat_map(|class| all(model, schema, class));
    let mut origins: Vec<[f64; 3]> = Vec::new();
    for (_, at) in products_world_transforms(model, scale, structure) {
        let Ok(at) = at else { continue };
        if !origins.iter().any(|origin| plumb(origin, &at.origin)) {
            origins.push(at.origin);
        }
    }
    origins
}

/// Whether two points are above one another, to a micrometre.
fn plumb(a: &[f64; 3], b: &[f64; 3]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

fn extent(positions: &[(EntityId, [f64; 3])]) -> Option<Extent> {
    let last = positions.len().checked_sub(1)?;
    let cut = positions.len() / 100;
    let (mut min, mut max) = ([0.0; 3], [0.0; 3]);
    for axis in 0..3 {
        let mut values: Vec<f64> = positions.iter().map(|(_, at)| at[axis]).collect();
        values.sort_by(f64::total_cmp);
        min[axis] = values[cut];
        max[axis] = values[last - cut];
    }
    Some(Extent {
        min,
        max,
        objects: positions.len(),
    })
}

fn outliers(positions: &[(EntityId, [f64; 3])], extent: &Extent) -> Vec<(EntityId, f64)> {
    let centre = extent.centre();
    let reach = extent.size() / 2.0 + OUTLIER;
    positions
        .iter()
        .map(|(id, at)| (*id, (at[0] - centre[0]).hypot(at[1] - centre[1])))
        .filter(|(_, distance)| *distance > reach * std::f64::consts::SQRT_2)
        .collect()
}

/// Degrees clockwise from y of the first root context's `TrueNorth`.
fn true_north(model: &Model) -> f64 {
    let north = ifc_geometry::all_contexts(model)
        .into_iter()
        .find(|context| !context.is_sub_context())
        .and_then(|context| model.get(context.true_north(model)?))
        .and_then(|direction| direction.attributes.first());
    match north {
        Some(Value::List(ratios)) => {
            let at = |i: usize| ratios.get(i).and_then(Value::as_f64).unwrap_or(0.0);
            at(0).atan2(at(1)).to_degrees()
        }
        _ => 0.0,
    }
}

fn place(model: &Model, metres: f64) -> Result<Option<(EntityId, [f64; 2])>, RecipeError> {
    for &site in model.ids_of_type("IFCSITE") {
        let reference = ifc_georef::site_reference(model, site, metres).map_err(|error| {
            RecipeError::Georeferencing(crate::GeoreferencingError::Georef(error))
        })?;
        if let (Some(latitude), Some(longitude)) =
            (reference.latitude_degrees(), reference.longitude_degrees())
        {
            return Ok(Some((site, [latitude, longitude])));
        }
    }
    Ok(None)
}
