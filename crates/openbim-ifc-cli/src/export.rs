//! `export`: each product's mesh, as glTF, GLB or OBJ.
//!
//! The triangles, placements and colours are the facade's
//! (`ifc::product_meshes_with`), compiled within a millimetre by the
//! reference backend (ADR 0004, ADR 0021); this command chooses the products
//! and writes the file.
//!
//! # What is written
//!
//! Without `--include`, every product with a shape except the volumes that
//! stand for something absent or empty: openings and other subtractions
//! (`IfcFeatureElementSubtraction`) and spatial elements such as `IfcSpace`.
//! With it, exactly what it selects; `--exclude` takes from either. Openings are subtracted from their hosts
//! unless `--gross` is given.
//!
//! A product that is refused is reported on standard error and left out; the
//! file holds the others and the run exits 1, so an incomplete export never
//! looks complete.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ifc::geometry::{geometric_products, ContextSelector, Transform};
use ifc::{EntityId, LayerBody, Model, ProductMeshOptions, Schema};

use crate::cli::{ExportArgs, MeshFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::filter::Filter;
use crate::log::{self, Level};
use crate::{gltf, input, obj};

/// How far from the origin, in metres, a viewer's 32-bit coordinates still
/// resolve a millimetre.
const FAR: f64 = 10_000.0;

/// One product to write.
pub(crate) struct Item {
    pub(crate) id: EntityId,
    /// `IfcWall`, as the schema spells it.
    pub(crate) class: String,
    pub(crate) global_id: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) mesh: ifc::ProductMesh,
}

/// Run `export`.
pub(crate) fn run(args: &ExportArgs, out: &mut impl Write) -> CliResult<Outcome> {
    let to_stdout = args.output.as_os_str() == "-";
    let format = match args.to {
        Some(format) => format,
        None if to_stdout => {
            return Err(CliError::Usage(
                "writing to standard output needs --to gltf or glb".to_owned(),
            ))
        }
        None => format_of(&args.output)?,
    };
    if to_stdout && format == MeshFormat::Obj {
        return Err(CliError::Usage(
            "an OBJ export is two files, the .obj and its .mtl; name the .obj to write".to_owned(),
        ));
    }
    let materials = (format == MeshFormat::Obj).then(|| args.output.with_extension("mtl"));
    if !to_stdout && !args.force {
        for path in std::iter::once(&args.output).chain(&materials) {
            if path.exists() {
                return Err(CliError::Usage(format!(
                    "{} exists; pass --force to replace it",
                    path.display()
                )));
            }
        }
    }
    let say = |level, entity: Option<(EntityId, &str)>, message: &str| {
        log::write(args.log_format, level, entity, message);
    };
    let offset = match args.offset.as_slice() {
        [] => None,
        [x, y, z] => Some([*x, *y, *z]),
        _ => {
            return Err(CliError::Usage(
                "--offset takes three numbers in metres, such as 100,-20.5,0".to_owned(),
            ))
        }
    };
    if !args.rotate.is_finite() || offset.is_some_and(|o| o.iter().any(|v| !v.is_finite())) {
        return Err(CliError::Usage(
            "--rotate and --offset take finite numbers".to_owned(),
        ));
    }
    let filter = Filter::new(&args.filter)?;
    let contexts = ContextSelector::parse(&args.contexts)
        .map_err(|error| CliError::Usage(format!("--context {error}")))?;

    let loaded = input::read(&args.input, args.input_options.input_layout)?;
    let model = &loaded.model;
    let schema = input::declared_schema(model)?;
    let shaped = geometric_products(model);
    let chosen = filter.apply(model, schema, || drawn(model, schema, &shaped))?;
    let products: Vec<EntityId> = shaped
        .iter()
        .copied()
        .filter(|id| chosen.contains(id))
        .collect();
    let body = if args.gross {
        LayerBody::Gross
    } else {
        LayerBody::Net(ifc::geometry::lower::NetOptions::default())
    };
    let options = ProductMeshOptions::default().body(body);
    let threads = args
        .threads
        .or_else(|| std::thread::available_parallelism().ok())
        .map_or(1, std::num::NonZeroUsize::get);
    let meshes = in_parallel(&products, threads, |products| match &contexts {
        Some(contexts) => ifc::product_meshes_in_contexts(model, Some(products), contexts, options),
        None => ifc::product_meshes_with(model, Some(products), options),
    });

    let (mut items, mut refused, mut empty) = (Vec::new(), 0usize, 0usize);
    for (id, mesh) in meshes {
        let class = class_of(model, schema, id);
        match mesh {
            Ok(mesh) if mesh.indices.is_empty() => empty += 1,
            Ok(mesh) => {
                if let Err(error) = &mesh.colour {
                    let message = format!("written without a colour: {error}");
                    say(Level::Warning, Some((id, class.as_str())), &message);
                }
                let text = |attribute| text(model, schema, id, attribute);
                items.push(Item {
                    id,
                    class,
                    global_id: text("GlobalId"),
                    name: text("Name"),
                    mesh,
                });
            }
            Err(error) => {
                refused += 1;
                let message = format!("not exported: {error}");
                say(Level::Error, Some((id, class.as_str())), &message);
            }
        }
    }
    place(&mut items, args.rotate, offset.unwrap_or([0.0; 3]));
    if args.center {
        let [x, y, z] = middle(&items).map(|value| -value);
        place(&mut items, 0.0, [x, y, z]);
        // `{:?}` reads back as the same number.
        say(Level::Info, None, &format!("moved by {x:?},{y:?},{z:?}"));
    }
    if format != MeshFormat::Obj && items.iter().any(is_far) {
        let message = format!(
            "some products lie more than {} km from the origin, where viewers that use 32-bit \
             coordinates lose millimetres; --center or --offset moves them",
            FAR / 1000.0
        );
        say(Level::Warning, None, &message);
    }

    let written = |path: &Path, bytes: &[u8]| {
        std::fs::write(path, bytes).map_err(|error| CliError::Io {
            path: path.display().to_string(),
            detail: error.to_string(),
        })
    };
    let bytes = match format {
        MeshFormat::Gltf => gltf::text(&items)?,
        MeshFormat::Glb => gltf::binary(&items)?,
        MeshFormat::Obj => {
            let library = materials.unwrap_or_else(|| PathBuf::from("model.mtl"));
            let (object, material) = obj::write(&items, &library);
            written(&library, material.as_bytes())?;
            object.into_bytes()
        }
    };
    let target = if to_stdout {
        out.write_all(&bytes)
            .map_err(|error| CliError::stdout(&error))?;
        "standard output".to_owned()
    } else {
        written(&args.output, &bytes)?;
        args.output.display().to_string()
    };
    let message = format!(
        "{} products, {} triangles -> {target}; {empty} without a mesh, {refused} refused",
        items.len(),
        items
            .iter()
            .map(|item| item.mesh.indices.len() / 3)
            .sum::<usize>(),
    );
    say(Level::Info, None, &message);
    Ok(if refused == 0 {
        Outcome::Clean
    } else {
        Outcome::Findings
    })
}

/// The format an extension implies.
fn format_of(path: &Path) -> CliResult<MeshFormat> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "gltf" => Ok(MeshFormat::Gltf),
        "glb" => Ok(MeshFormat::Glb),
        "obj" => Ok(MeshFormat::Obj),
        _ => Err(CliError::Usage(format!(
            "cannot tell the mesh format from {}; name it with --to gltf, glb or obj",
            path.display()
        ))),
    }
}

/// The products with a shape that are drawn unless asked otherwise.
fn drawn(model: &Model, schema: &Schema, shaped: &[EntityId]) -> BTreeSet<EntityId> {
    const LEFT_OUT: [&str; 3] = [
        "IfcFeatureElementSubtraction",
        "IfcSpatialElement",
        "IfcSpatialStructureElement",
    ];
    let is_drawn = |id: &EntityId| {
        model.get(*id).is_some_and(|entity| {
            !LEFT_OUT
                .iter()
                .any(|class| schema.is_a(&entity.type_name, class))
        })
    };
    shaped.iter().copied().filter(is_drawn).collect()
}

/// `mesh` over `products` on `threads` threads, in the order of `products`.
/// Each takes the next chunk when it is done, so one heavy product holds up
/// only its own thread.
fn in_parallel<T: Send>(
    products: &[EntityId],
    threads: usize,
    mesh: impl Fn(&[EntityId]) -> Vec<T> + Sync,
) -> Vec<T> {
    const CHUNK: usize = 16;
    let chunks: Vec<&[EntityId]> = products.chunks(CHUNK).collect();
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(chunk) = chunks.get(index) else {
                return done;
            };
            done.push((index, mesh(chunk)));
        }
    };
    let mut done = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(chunks.len()))
            .map(|_| scope.spawn(work))
            .collect();
        let mut done = Vec::with_capacity(chunks.len());
        for worker in workers {
            match worker.join() {
                Ok(part) => done.extend(part),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        done
    });
    done.sort_unstable_by_key(|(index, _)| *index);
    done.into_iter().flat_map(|(_, part)| part).collect()
}

/// Turn every product by `degrees` about the vertical axis, then move it by
/// `offset`.
fn place(items: &mut [Item], degrees: f64, offset: [f64; 3]) {
    let (sin, cos) = quarter_exact(degrees);
    let moved = Transform {
        basis: [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]],
        origin: offset,
    };
    for item in items {
        item.mesh.world = moved.compose(&item.mesh.world);
    }
}

/// Sine and cosine, exact for quarter turns.
fn quarter_exact(degrees: f64) -> (f64, f64) {
    match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        other => other.to_radians().sin_cos(),
    }
}

/// The middle of the bounds of all vertices in world coordinates.
fn middle(items: &[Item]) -> [f64; 3] {
    let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for item in items {
        for point in item.mesh.positions.as_chunks::<3>().0 {
            let world = item.mesh.world.apply(point.map(f64::from));
            for axis in 0..3 {
                min[axis] = min[axis].min(world[axis]);
                max[axis] = max[axis].max(world[axis]);
            }
        }
    }
    if min[0] > max[0] {
        return [0.0; 3];
    }
    [0, 1, 2].map(|axis| f64::midpoint(min[axis], max[axis]))
}

/// The entity's class as the schema spells it.
fn class_of(model: &Model, schema: &Schema, id: EntityId) -> String {
    let Some(entity) = model.get(id) else {
        return String::new();
    };
    schema.entity(&entity.type_name).map_or_else(
        || entity.type_name.to_string(),
        |declared| declared.name.to_string(),
    )
}

/// The text of `attribute`, when it states one.
fn text(model: &Model, schema: &Schema, id: EntityId, attribute: &str) -> Option<String> {
    let entity = model.get(id)?;
    let slot = schema
        .attribute_names(&entity.type_name)
        .iter()
        .position(|name| name.eq_ignore_ascii_case(attribute))?;
    entity.text(slot).map(str::to_owned)
}

fn is_far(item: &Item) -> bool {
    ifc::column_major(&item.mesh.world)[12..15]
        .iter()
        .any(|value| value.abs() > FAR)
}
