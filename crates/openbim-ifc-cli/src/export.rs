//! `export`: each product's mesh, as glTF, GLB or OBJ.
//!
//! The triangles, placements and colours are the facade's
//! (`ifc::product_meshes_with`), compiled within a millimetre by the
//! reference backend (ADR 0004, ADR 0021); this command chooses the products
//! and writes the file.
//!
//! # What is written
//!
//! Without `--select`, every product with a shape except the volumes that
//! stand for something absent or empty: openings and other subtractions
//! (`IfcFeatureElementSubtraction`) and spatial elements such as `IfcSpace`.
//! With it, exactly what it selects. Openings are subtracted from their hosts
//! unless `--gross` is given.
//!
//! A product that is refused is reported on standard error and left out; the
//! file holds the others and the run exits 1, so an incomplete export never
//! looks complete.

use std::io::Write;
use std::path::{Path, PathBuf};

use ifc::geometry::{geometric_products, ContextSelector};
use ifc::selector::{Selector, SelectorIndex};
use ifc::{EntityId, LayerBody, Model, ProductMeshOptions, Schema};

use crate::cli::{ExportArgs, MeshFormat};
use crate::error::{CliError, CliResult, Outcome};
use crate::{gltf, input, obj, select};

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
    let contexts = ContextSelector::parse(&args.contexts)
        .map_err(|error| CliError::Usage(format!("--context {error}")))?;

    let loaded = input::read(&args.input, args.input_options.input_layout)?;
    let model = &loaded.model;
    let schema = input::declared_schema(model)?;
    let products = chosen(model, schema, args.select.as_deref())?;
    let body = if args.gross {
        LayerBody::Gross
    } else {
        LayerBody::Net(ifc::geometry::lower::NetOptions::default())
    };
    let options = ProductMeshOptions::default().body(body);
    let meshes = match &contexts {
        Some(contexts) => {
            ifc::product_meshes_in_contexts(model, Some(&products), contexts, options)
        }
        None => ifc::product_meshes_with(model, Some(&products), options),
    };

    let (mut items, mut refused, mut empty) = (Vec::new(), 0usize, 0usize);
    for (id, mesh) in meshes {
        let class = class_of(model, schema, id);
        match mesh {
            Ok(mesh) if mesh.indices.is_empty() => empty += 1,
            Ok(mesh) => {
                if let Err(error) = &mesh.colour {
                    eprintln!("openbim-ifc: {id} {class}: written without a colour: {error}");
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
                eprintln!("openbim-ifc: {id} {class}: not exported: {error}");
            }
        }
    }
    if format != MeshFormat::Obj && items.iter().any(is_far) {
        eprintln!(
            "openbim-ifc: some products lie more than {} km from the origin, where viewers that \
             use 32-bit coordinates lose millimetres",
            FAR / 1000.0
        );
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
    eprintln!(
        "openbim-ifc: {} products, {} triangles -> {target}; {empty} without a mesh, {refused} \
         refused",
        items.len(),
        items
            .iter()
            .map(|item| item.mesh.indices.len() / 3)
            .sum::<usize>(),
    );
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

/// The products to export: what `query` selects, or the default ones.
fn chosen(model: &Model, schema: &Schema, query: Option<&str>) -> CliResult<Vec<EntityId>> {
    let shaped = geometric_products(model);
    let Some(query) = query else {
        return Ok(shaped
            .into_iter()
            .filter(|&id| {
                model.get(id).is_some_and(|entity| {
                    ![
                        "IfcFeatureElementSubtraction",
                        "IfcSpatialElement",
                        "IfcSpatialStructureElement",
                    ]
                    .iter()
                    .any(|left_out| schema.is_a(&entity.type_name, left_out))
                })
            })
            .collect());
    };
    let selector = Selector::parse(query)
        .map_err(|error| CliError::InvalidSelector(format!("{query:?}: {error}")))?;
    let mut selected = SelectorIndex::new(model, schema)
        .select(&selector)
        .map_err(|error| select::selector_error(query, error))?;
    selected.retain(|id| shaped.binary_search(id).is_ok());
    Ok(selected)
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
