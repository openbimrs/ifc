//! Doors and windows from the lining and panel properties of their type.

use ifc_model::{EntityId, Model};

use super::shape::{rectangle, Frame, Shaper, Solid};
use super::{GenerateError, Generated};

/// A door or a window, or the type of one. Lengths in metres.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct OpeningFillDraft {
    /// The `IfcDoor` or `IfcWindow`, or a type of one; its shape then goes to a
    /// representation map.
    pub element: EntityId,
    /// Width and height; what `OverallWidth` and `OverallHeight` state when
    /// `None`. A type states neither.
    pub size: Option<[f64; 2]>,
    /// The thickness of the wall, for a lining or a threshold that states no
    /// depth and so is as deep.
    pub wall_thickness: Option<f64>,
    /// The thickness of a pane, which IFC has no place for.
    pub glass: f64,
    /// The contexts of `Body` and `Axis`;
    /// [`default_contexts`](super::default_contexts) when `None`.
    pub contexts: Option<(EntityId, EntityId)>,
}

impl OpeningFillDraft {
    /// The element in the size it states, with panes of 24 mm.
    #[must_use]
    pub const fn new(element: EntityId) -> Self {
        Self {
            element,
            size: None,
            wall_thickness: None,
            glass: 0.024,
            contexts: None,
        }
    }
}

/// Give a door, or a door type, its `Body`: lining, casing, threshold, transom
/// with the pane above it, and closed panels, from its
/// `IfcDoorLiningProperties` and `IfcDoorPanelProperties`.
///
/// A door without an operation, or one that is `NOTDEFINED`, has no panels, as
/// IFC defines it.
///
/// # Errors
///
/// [`GenerateError`]; the model is then unchanged. Among them
/// [`GenerateError::Unsupported`] for a revolving or user-defined door and for
/// panels above each other.
pub fn door(
    model: &mut Model,
    draft: &OpeningFillDraft,
    seed: u128,
) -> Result<Generated, GenerateError> {
    let classes = ["IfcDoor", "IfcDoorType", "IfcDoorStyle"];
    let mut shaper = Shaper::new(model, draft.element, &classes, draft.contexts)?;
    let solids = Fill::new(&shaper, draft)?.door()?;
    shaper.body(&solids);
    shaper.finish().apply(model, seed)
}

/// Give a window, or a window type, its `Body`: lining, mullions, transoms and
/// closed panels with their frames and panes, from its
/// `IfcWindowLiningProperties` and `IfcWindowPanelProperties`.
///
/// # Errors
///
/// [`GenerateError`]; the model is then unchanged. Among them
/// [`GenerateError::Unsupported`] for a window whose partitioning is
/// user-defined or not defined.
pub fn window(
    model: &mut Model,
    draft: &OpeningFillDraft,
    seed: u128,
) -> Result<Generated, GenerateError> {
    let classes = ["IfcWindow", "IfcWindowType", "IfcWindowStyle"];
    let mut shaper = Shaper::new(model, draft.element, &classes, draft.contexts)?;
    let solids = Fill::new(&shaper, draft)?.window()?;
    shaper.body(&solids);
    shaper.finish().apply(model, seed)
}

const DO_NOT_FIT: &str = "its parts do not fit into the opening";

/// A door or window being worked out, in the model's unit.
struct Fill<'s, 'm> {
    shaper: &'s Shaper<'m>,
    /// The element and then its type.
    owners: Vec<EntityId>,
    width: f64,
    height: f64,
    wall: Option<f64>,
    glass: f64,
}

/// The lining, all lengths 0 without one.
#[derive(Debug, Clone, Copy, Default)]
struct Lining {
    set: Option<EntityId>,
    thickness: f64,
    depth: f64,
    offset: f64,
    /// From the edge of the opening to the panel.
    to_panel: f64,
}

/// One light of a window: its place and, on each side, whether the lining is
/// there or a bar.
struct Light {
    position: &'static str,
    x: [f64; 2],
    z: [f64; 2],
    inner_x: [bool; 2],
    inner_z: [bool; 2],
}

impl<'s, 'm> Fill<'s, 'm> {
    fn new(shaper: &'s Shaper<'m>, draft: &OpeningFillDraft) -> Result<Self, GenerateError> {
        let entity = draft.element;
        let mut owners = vec![entity];
        for relation in shaper.relations("IfcRelDefinesByType", "RelatedObjects") {
            owners.extend(shaper.refs(relation, "RelatingType"));
        }
        let positive = "its width, height or a thickness is not positive";
        let [width, height] = match draft.size {
            Some([width, height]) => [
                shaper.length(width, positive)?,
                shaper.length(height, positive)?,
            ],
            None => {
                let stated = |what| {
                    let value = shaper.number(entity, what);
                    value.ok_or(GenerateError::Missing { entity, what })
                };
                [stated("OverallWidth")?, stated("OverallHeight")?]
            }
        };
        let wall = draft.wall_thickness.map(|t| shaper.length(t, positive));
        let glass = shaper.length(draft.glass, positive)?;
        if !(width > 0.0 && height > 0.0) {
            return shaper.invalid(positive);
        }
        Ok(Self {
            shaper,
            owners,
            width,
            height,
            wall: wall.transpose()?,
            glass,
        })
    }

    /// The sets of `class` on the element, else on its type.
    fn sets(&self, class: &str) -> Vec<EntityId> {
        let shaper = self.shaper;
        let relations = shaper.relations("IfcRelDefinesByProperties", "RelatedObjects");
        let own = relations
            .iter()
            .flat_map(|relation| shaper.refs(*relation, "RelatingPropertyDefinition"))
            .filter(|set| shaper.is_a(*set, class))
            .collect();
        let typed = self.owners.iter().map(|owner| {
            let sets = shaper.refs(*owner, "HasPropertySets").into_iter();
            sets.filter(|set| shaper.is_a(*set, class)).collect()
        });
        let all = std::iter::once(own).chain(typed);
        let mut stated = all.filter(|sets: &Vec<EntityId>| !sets.is_empty());
        stated.next().unwrap_or_default()
    }

    /// The first of `attributes` the element or its type states with a meaning.
    fn operation(&self, attributes: &[&str]) -> &'m str {
        let owners = self.owners.iter();
        let mut stated = owners.flat_map(|owner| {
            let tokens = attributes.iter();
            tokens.filter_map(|attribute| self.shaper.token(*owner, attribute))
        });
        stated
            .find(|token| *token != "NOTDEFINED")
            .unwrap_or("NOTDEFINED")
    }

    fn unsupported<T>(&self, reason: &'static str) -> Result<T, GenerateError> {
        Err(GenerateError::Unsupported {
            entity: self.shaper.entity,
            reason,
        })
    }

    fn required(&self, set: EntityId, what: &'static str) -> Result<f64, GenerateError> {
        let value = self.shaper.number(set, what);
        value.ok_or(GenerateError::Missing { entity: set, what })
    }

    /// A depth that is the wall's when the set does not state it.
    fn depth(&self, set: EntityId, what: &'static str) -> Result<f64, GenerateError> {
        let stated = self.shaper.number(set, what).or(self.wall);
        stated.ok_or(GenerateError::Missing { entity: set, what })
    }

    fn lining(&self, class: &str) -> Result<Lining, GenerateError> {
        let Some(&set) = self.sets(class).first() else {
            return Ok(Lining::default());
        };
        let number = |what| self.shaper.number(set, what);
        let thickness = number("LiningThickness").unwrap_or(0.0);
        let depth = if thickness > 0.0 {
            self.depth(set, "LiningDepth")?
        } else {
            0.0
        };
        Ok(Lining {
            set: Some(set),
            thickness,
            depth,
            offset: number("LiningOffset").unwrap_or(0.0),
            to_panel: number("LiningToPanelOffsetX").unwrap_or(thickness),
        })
    }

    fn slab(
        &self,
        x: [f64; 2],
        z: [f64; 2],
        from: f64,
        depth: f64,
    ) -> Result<Solid, GenerateError> {
        self.ring(x, z, None, from, depth)
    }

    /// An upright board, `border` wide around a hole when there is one.
    fn ring(
        &self,
        x: [f64; 2],
        z: [f64; 2],
        border: Option<f64>,
        from: f64,
        depth: f64,
    ) -> Result<Solid, GenerateError> {
        let within = |[low, high]: [f64; 2]| low < high;
        let mut holes = Vec::new();
        if let Some(border) = border {
            let hole = [x, z].map(|[low, high]| [low + border, high - border]);
            if !hole.into_iter().all(within) {
                return self.shaper.invalid(DO_NOT_FIT);
            }
            holes.push(rectangle(hole[0], hole[1]));
        }
        if !(within(x) && within(z) && depth > 0.0) {
            return self.shaper.invalid(DO_NOT_FIT);
        }
        Ok(Solid::Prism {
            outline: rectangle(x, z),
            holes,
            frame: Frame::Upright(from),
            depth,
        })
    }

    /// Two posts and a head, from `inner` to `outer` off the opening's edge.
    fn portal(
        &self,
        inner: f64,
        outer: f64,
        from: f64,
        depth: f64,
    ) -> Result<Solid, GenerateError> {
        let (width, height) = (self.width, self.height);
        let fits = inner > outer && 2.0 * inner < width && inner < height && depth > 0.0;
        if !fits {
            return self.shaper.invalid(DO_NOT_FIT);
        }
        Ok(Solid::Prism {
            outline: vec![
                [outer, 0.0],
                [inner, 0.0],
                [inner, height - inner],
                [width - inner, height - inner],
                [width - inner, 0.0],
                [width - outer, 0.0],
                [width - outer, height - outer],
                [outer, height - outer],
            ],
            holes: Vec::new(),
            frame: Frame::Upright(from),
            depth,
        })
    }

    fn door(&self) -> Result<Vec<Solid>, GenerateError> {
        let lining = self.lining("IfcDoorLiningProperties")?;
        let between = [lining.thickness, self.width - lining.thickness];
        let mut solids = Vec::new();
        let mut foot = 0.0;
        let mut head = self.height - lining.to_panel;
        if let Some(set) = lining.set {
            let number = |what| self.shaper.number(set, what);
            if lining.thickness > 0.0 {
                solids.push(self.portal(lining.thickness, 0.0, lining.offset, lining.depth)?);
                let casing = number("CasingThickness").zip(number("CasingDepth"));
                if let Some((thickness, depth)) = casing {
                    // From the inner edge of the lining over the wall, on
                    // either side of it.
                    let outer = lining.thickness - thickness;
                    for from in [lining.offset - depth, lining.offset + lining.depth] {
                        solids.push(self.portal(lining.thickness, outer, from, depth)?);
                    }
                }
            }
            if let Some(thickness) = number("ThresholdThickness").filter(|t| *t > 0.0) {
                let depth = self.depth(set, "ThresholdDepth")?;
                let from = number("ThresholdOffset").unwrap_or(0.0);
                solids.push(self.slab(between, [0.0, thickness], from, depth)?);
                foot = thickness;
            }
            if let Some(low) = number("TransomOffset") {
                let thickness = number("TransomThickness").unwrap_or(0.0);
                let high = low + thickness;
                if thickness > 0.0 {
                    if lining.depth <= 0.0 {
                        return self.shaper.invalid("it has a transom and no lining");
                    }
                    solids.push(self.slab(between, [low, high], lining.offset, lining.depth)?);
                }
                let middle = lining.offset + (lining.depth - self.glass) / 2.0;
                let above = [high, self.height - lining.thickness];
                solids.push(self.slab(between, above, middle, self.glass)?);
                head = low;
            }
        }
        for ([low, high], set) in self.door_panels(lining.to_panel)? {
            let depth = self.required(set, "PanelDepth")?;
            let stated = lining
                .set
                .and_then(|set| self.shaper.number(set, "LiningToPanelOffsetY"));
            // Flush with the inner side of the lining.
            let flush = lining.offset + (lining.depth - depth).max(0.0);
            let from = stated.unwrap_or(flush);
            solids.push(self.slab([low, high], [foot, head], from, depth)?);
        }
        if solids.is_empty() {
            return Err(GenerateError::Missing {
                entity: self.shaper.entity,
                what: "IfcDoorLiningProperties or IfcDoorPanelProperties",
            });
        }
        Ok(solids)
    }

    /// The panels from left to right, with their ends along x.
    fn door_panels(&self, edge: f64) -> Result<Vec<([f64; 2], EntityId)>, GenerateError> {
        let operation = self.operation(&["OperationType"]);
        let two = ["DOUBLE_DOOR_", "DOUBLE_PANEL_", "SWING_FIXED_"];
        let count = match operation {
            "NOTDEFINED" => return Ok(Vec::new()),
            "USERDEFINED" => return self.unsupported("its operation is user-defined"),
            "REVOLVING" | "REVOLVING_HORIZONTAL" => {
                return self.unsupported("a revolving door has no closed panel")
            }
            "DOUBLE_PANEL_LIFTING_VERTICAL" => {
                return self.unsupported("nothing states how its panels share the height")
            }
            operation if two.iter().any(|start| operation.starts_with(start)) => 2,
            _ => 1,
        };
        let mut panels = Vec::new();
        for set in self.sets("IfcDoorPanelProperties") {
            let place = ["LEFT", "MIDDLE", "RIGHT"];
            let position = self.shaper.token(set, "PanelPosition").unwrap_or_default();
            panels.push((place.iter().position(|name| *name == position), set));
        }
        if panels.is_empty() {
            return Err(GenerateError::Missing {
                entity: self.shaper.entity,
                what: "IfcDoorPanelProperties",
            });
        }
        panels.sort_unstable();
        let apart = panels.windows(2).all(|pair| pair[0].0 != pair[1].0);
        if panels.len() != count || !apart {
            return self.shaper.invalid("its panels contradict its operation");
        }
        let clear = self.width - 2.0 * edge;
        let mut found = Vec::new();
        let mut from = edge;
        for (_, set) in panels {
            // "A value has to be provided" for more than one panel.
            let ratio = if count == 1 {
                self.shaper.number(set, "PanelWidth").unwrap_or(1.0)
            } else {
                self.required(set, "PanelWidth")?
            };
            found.push(([from, from + ratio * clear], set));
            from += ratio * clear;
        }
        if from > self.width - edge + 1e-6 * self.width {
            return self.shaper.invalid("its panels are wider than the opening");
        }
        Ok(found)
    }

    fn window(&self) -> Result<Vec<Solid>, GenerateError> {
        let lining = self.lining("IfcWindowLiningProperties")?;
        let mut solids = Vec::new();
        if lining.thickness > 0.0 {
            let (x, z) = ([0.0, self.width], [0.0, self.height]);
            let border = Some(lining.thickness);
            solids.push(self.ring(x, z, border, lining.offset, lining.depth)?);
        }
        let bar = |axis: &str| {
            let thickness = lining.set.and_then(|set| match axis {
                "x" => self.shaper.number(set, "MullionThickness"),
                _ => self.shaper.number(set, "TransomThickness"),
            });
            thickness.unwrap_or(0.0) / 2.0
        };
        let (half_mullion, half_transom) = (bar("x"), bar("z"));
        let (lights, mullions, transoms) = self.lights(&lining)?;
        // Bars are as deep as the lining and end at it or at the other bar.
        let end = |[low, high]: [f64; 2], size: f64, half: f64| {
            let low = if low > 0.0 {
                low + half
            } else {
                lining.thickness
            };
            let high = if high < size {
                high - half
            } else {
                size - lining.thickness
            };
            [low, high]
        };
        let mut across = |x, z, half: f64| {
            if half > 0.0 {
                if lining.depth <= 0.0 {
                    return self
                        .shaper
                        .invalid("it has a mullion or transom and no lining");
                }
                solids.push(self.slab(x, z, lining.offset, lining.depth)?);
            }
            Ok(())
        };
        for (x, z) in mullions {
            let z = end(z, self.height, half_transom);
            across([x - half_mullion, x + half_mullion], z, half_mullion)?;
        }
        for (z, x) in transoms {
            let x = end(x, self.width, half_mullion);
            across(x, [z - half_transom, z + half_transom], half_transom)?;
        }

        let mut panels = self.sets("IfcWindowPanelProperties");
        if panels.len() > lights.len() {
            return self
                .shaper
                .invalid("it has more panels than its partitioning");
        }
        let single = lights.len() == 1;
        for light in lights {
            let own = panels.iter().position(|set| {
                single || self.shaper.token(*set, "PanelPosition") == Some(light.position)
            });
            let Some(own) = own else {
                return Err(GenerateError::Missing {
                    entity: self.shaper.entity,
                    what: "IfcWindowPanelProperties of a panel",
                });
            };
            let set = panels.swap_remove(own);
            let x = panel_ends(light.x, light.inner_x, half_mullion, &lining);
            let z = panel_ends(light.z, light.inner_z, half_transom, &lining);
            solids.extend(self.panel(set, x, z, &lining)?);
        }
        Ok(solids)
    }

    /// The frame of a window panel and its pane.
    fn panel(
        &self,
        set: EntityId,
        x: [f64; 2],
        z: [f64; 2],
        lining: &Lining,
    ) -> Result<[Solid; 2], GenerateError> {
        let depth = self.required(set, "FrameDepth")?;
        let border = self.required(set, "FrameThickness")?;
        let further = lining
            .set
            .and_then(|set| self.shaper.number(set, "LiningToPanelOffsetY"));
        let from = if lining.depth > 0.0 {
            lining.offset + lining.depth + further.unwrap_or(0.0) - depth
        } else {
            lining.offset
        };
        let frame = self.ring(x, z, Some(border), from, depth)?;
        let inside = [x, z].map(|[low, high]| [low + border, high - border]);
        let middle = from + (depth - self.glass) / 2.0;
        let pane = self.slab(inside[0], inside[1], middle, self.glass)?;
        Ok([frame, pane])
    }

    /// The lights of the partitioning, the mullions `(x, z range)` and the
    /// transoms `(z, x range)`, all measured to the middle of the bars.
    #[allow(clippy::type_complexity)]
    fn lights(
        &self,
        lining: &Lining,
    ) -> Result<(Vec<Light>, Vec<(f64, [f64; 2])>, Vec<(f64, [f64; 2])>), GenerateError> {
        // IFC2X3 calls the partitioning of a style its operation.
        let partitioning = self.operation(&["PartitioningType", "OperationType"]);
        let (width, height) = (self.width, self.height);
        let at = |what: &'static str| {
            let Some(set) = lining.set else {
                return Err(GenerateError::Missing {
                    entity: self.shaper.entity,
                    what,
                });
            };
            self.required(set, what)
        };
        let mullion = |what| Ok::<_, GenerateError>(at(what)? * width);
        let transom = |what| Ok::<_, GenerateError>(at(what)? * height);
        let (first_x, second_x) = ("FirstMullionOffset", "SecondMullionOffset");
        let (first_z, second_z) = ("FirstTransomOffset", "SecondTransomOffset");
        let (all_x, all_z) = ([0.0, width], [0.0, height]);
        let light = |position, x: [f64; 2], z: [f64; 2]| Light {
            position,
            x,
            z,
            inner_x: [x[0] > 0.0, x[1] < width],
            inner_z: [z[0] > 0.0, z[1] < height],
        };
        Ok(match partitioning {
            "SINGLE_PANEL" => (vec![light("MIDDLE", all_x, all_z)], vec![], vec![]),
            "DOUBLE_PANEL_VERTICAL" => {
                let m = mullion(first_x)?;
                let lights = vec![
                    light("LEFT", [0.0, m], all_z),
                    light("RIGHT", [m, width], all_z),
                ];
                (lights, vec![(m, all_z)], vec![])
            }
            "DOUBLE_PANEL_HORIZONTAL" => {
                let t = transom(first_z)?;
                let lights = vec![
                    light("TOP", all_x, [t, height]),
                    light("BOTTOM", all_x, [0.0, t]),
                ];
                (lights, vec![], vec![(t, all_x)])
            }
            "TRIPLE_PANEL_VERTICAL" => {
                let (m, n) = (mullion(first_x)?, mullion(second_x)?);
                let lights = vec![
                    light("LEFT", [0.0, m], all_z),
                    light("MIDDLE", [m, n], all_z),
                    light("RIGHT", [n, width], all_z),
                ];
                (lights, vec![(m, all_z), (n, all_z)], vec![])
            }
            "TRIPLE_PANEL_HORIZONTAL" => {
                let (t, u) = (transom(first_z)?, transom(second_z)?);
                let lights = vec![
                    light("TOP", all_x, [u, height]),
                    light("MIDDLE", all_x, [t, u]),
                    light("BOTTOM", all_x, [0.0, t]),
                ];
                (lights, vec![], vec![(t, all_x), (u, all_x)])
            }
            "TRIPLE_PANEL_BOTTOM" | "TRIPLE_PANEL_TOP" => {
                let (m, t) = (mullion(first_x)?, transom(first_z)?);
                let (whole, one, two) = if partitioning == "TRIPLE_PANEL_BOTTOM" {
                    ("BOTTOM", [0.0, t], [t, height])
                } else {
                    ("TOP", [t, height], [0.0, t])
                };
                let lights = vec![
                    light(whole, all_x, one),
                    light("LEFT", [0.0, m], two),
                    light("RIGHT", [m, width], two),
                ];
                (lights, vec![(m, two)], vec![(t, all_x)])
            }
            "TRIPLE_PANEL_LEFT" | "TRIPLE_PANEL_RIGHT" => {
                let (m, t) = (mullion(first_x)?, transom(first_z)?);
                let (whole, one, two) = if partitioning == "TRIPLE_PANEL_LEFT" {
                    ("LEFT", [0.0, m], [m, width])
                } else {
                    ("RIGHT", [m, width], [0.0, m])
                };
                let lights = vec![
                    light(whole, one, all_z),
                    light("TOP", two, [t, height]),
                    light("BOTTOM", two, [0.0, t]),
                ];
                (lights, vec![(m, all_z)], vec![(t, two)])
            }
            _ => return self.unsupported("its partitioning is not one IFC defines"),
        })
    }
}

/// Where a panel ends in its light: over the lining by as much as the offset
/// says, and as far over a bar, though not past its middle.
fn panel_ends(ends: [f64; 2], inner: [bool; 2], half_bar: f64, lining: &Lining) -> [f64; 2] {
    let over = (lining.thickness - lining.to_panel).min(half_bar);
    let gap = |inner: bool| {
        if inner {
            half_bar - over
        } else {
            lining.to_panel
        }
    };
    [ends[0] + gap(inner[0]), ends[1] - gap(inner[1])]
}
