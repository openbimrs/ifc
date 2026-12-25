//! Executable dependency boundaries for the IFC package family.
//!
//! These rules are intentionally stricter than "Cargo happens to build". A
//! sibling domain dependency or concrete geometry algorithm may compile today
//! while permanently coupling unrelated capabilities.

use std::collections::{BTreeMap, BTreeSet};

use cargo_metadata::{DependencyKind, Metadata, MetadataCommand, Package};

const GENERIC: &[&str] = &["ifc-model", "ifc-schema"];
/// Reads the project's units for `ifc-geometry` and `ifc-properties` alike
/// (#590). Any domain crate or bridge may use it; a codec has no units.
const UNITS: &str = "ifc-units";
const CODECS: &[&str] = &["ifc-step", "ifc-xml"];
const BRIDGES: &[&str] = &["ifc-geometry", "ifc-georef", "ifc-alignment"];
/// The only bridge-to-bridge dependencies, as `(dependent, dependency)`
/// (ADR 0003 amendment; stated in `AGENTS.md`, #143).
///
/// `ifc-geometry` reaches `ifc-alignment`, optionally behind `lowering`, to
/// resolve linear placements. Nothing else: `ifc-alignment` never reaches
/// `ifc-geometry` (that would be a cycle), and `ifc-georef` neither reaches
/// nor is reached by either other bridge -- a placement carried into map
/// coordinates is composed in the facade (`georef_placement.rs`).
const BRIDGE_EDGES: &[(&str, &str)] = &[("ifc-geometry", "ifc-alignment")];
/// The one crate allowed to reach an execution provider (ADR 0004).
const COMPILE_HOST: &str = "ifc-geometry";

/// Execution providers: they compute, rather than represent.
///
/// Listed so the boundary check can tell "geometry vocabulary" from "geometry
/// engine". Adding a crate here widens what `ifc-geometry` may opt into; it
/// does not widen who may depend on it.
const EXECUTION_PROVIDER: &[&str] = &[
    "axiolid-construct",
    "axiolid-contracts",
    "axiolid-curve-evaluate-contract",
    "axiolid-evaluate",
    // Measurement (#470), behind `measure`.
    "axiolid-measure",
    "axiolid-mesh-boolean-boolmesh",
    "axiolid-mesh-compile",
    "axiolid-mesh-compile-contract",
    // A mesh cut by a plane (#513), behind `section`.
    "axiolid-mesh-section-contract",
    "axiolid-overlay",
    "axiolid-predicates",
    "axiolid-project",
    "axiolid-reference",
];

const NEUTRAL_GEOMETRY: &[&str] = &[
    "axiolid-core",
    "axiolid-curve",
    "axiolid-mesh",
    "axiolid-model",
    "axiolid-primitive",
    "axiolid-profile",
    "axiolid-surface",
    "axiolid-topology",
];

fn metadata() -> Metadata {
    MetadataCommand::new()
        .no_deps()
        .exec()
        .expect("cargo metadata must describe the runtime workspace")
}

/// The directory holding the IFC crates: this repository's `crates/`, or the
/// `crates/` of a `packages/ifc` checkout inside the openbim superproject.
fn ifc_root(metadata: &Metadata) -> std::path::PathBuf {
    let workspace_root = metadata.workspace_root.as_std_path();
    if workspace_root.join("crates/ifc-model/Cargo.toml").is_file() {
        workspace_root.join("crates")
    } else {
        workspace_root.join("packages/ifc/crates")
    }
}

/// Name of the IFC facade crate. Published as `openbim-ifc` because the short
/// `ifc` name belongs to an unrelated crate on crates.io; its lib target is
/// still `ifc`, so call sites read `use ifc::...`.
const FACADE: &str = "openbim-ifc";

/// The IFC-layer packages, keyed by crate name.
///
/// `crates/` is flat, so membership is selected by NAME, not by parent
/// directory: a directory filter would sweep in the openBIM standard crates,
/// which answer to different rules. The `found 0` assertion at the call site
/// guards against a filter that silently matches nothing.
fn ifc_packages() -> BTreeMap<String, Package> {
    let metadata = metadata();
    let ifc_root = ifc_root(&metadata);
    metadata
        .packages
        .into_iter()
        .filter_map(|package| {
            let crate_dir = package.manifest_path.as_std_path().parent()?;
            let under_ifc_group = crate_dir.parent() == Some(ifc_root.as_path());
            let is_ifc_layer = package.name.starts_with("ifc-") || package.name == FACADE;
            (under_ifc_group && is_ifc_layer).then(|| (package.name.to_string(), package))
        })
        .collect()
}

fn production_dependencies(package: &Package) -> BTreeSet<String> {
    package
        .dependencies
        .iter()
        .filter(|dependency| dependency.kind != DependencyKind::Development)
        .map(|dependency| dependency.name.to_string())
        .collect()
}

/// Is `dependency` optional AND reachable only through a non-default feature?
///
/// Walks the feature graph from `default` rather than trusting the name: a
/// feature called `compile` that some default feature happens to enable would
/// still ship the provider to every consumer, which is the thing ADR 0004
/// forbids.
fn optional_behind_compile(package: &Package, dependency: &str) -> bool {
    let is_optional = package
        .dependencies
        .iter()
        .any(|d| d.name == dependency && d.optional);
    if !is_optional {
        return false;
    }

    let mut reachable = BTreeSet::new();
    let mut stack = vec!["default".to_string()];
    while let Some(feature) = stack.pop() {
        if !reachable.insert(feature.clone()) {
            continue;
        }
        for entry in package.features.get(&feature).into_iter().flatten() {
            if !entry.starts_with("dep:") {
                stack.push(entry.clone());
            }
        }
    }

    let enabled_by_default = reachable.iter().any(|feature| {
        package
            .features
            .get(feature)
            .into_iter()
            .flatten()
            .any(|entry| entry == &format!("dep:{dependency}"))
    });

    !enabled_by_default
}

fn is_ifc_crate(name: &str, known: &BTreeMap<String, Package>) -> bool {
    known.contains_key(name)
}

#[test]
fn dependencies_follow_the_ifc_layers() {
    let packages = ifc_packages();
    assert!(
        packages.len() >= 18,
        "expected the complete IFC package family, found {} crates",
        packages.len()
    );

    let mut violations = Vec::new();
    for (krate, package) in &packages {
        let dependencies = production_dependencies(package);
        for dependency in dependencies {
            if dependency.starts_with("axiolid-") || dependency == "axiolid" {
                if EXECUTION_PROVIDER.contains(&dependency.as_str()) {
                    // ADR 0004 admits execution behind one opt-in feature in
                    // one crate. Optional alone is not enough: an optional dep
                    // enabled by a DEFAULT feature still ships to everyone, so
                    // the feature table is what gets checked.
                    if krate != COMPILE_HOST {
                        violations.push(format!(
                            "{krate} depends on execution provider {dependency}; only {COMPILE_HOST} may, behind its opt-in `compile` feature"
                        ));
                    } else if !optional_behind_compile(package, &dependency) {
                        violations.push(format!(
                            "{COMPILE_HOST} must reach {dependency} only as an optional dependency enabled by the non-default `compile` feature"
                        ));
                    }
                    continue;
                }
                if !BRIDGES.contains(&krate.as_str()) {
                    violations.push(format!(
                        "{krate} is semantic/infrastructure code but depends on {dependency}"
                    ));
                } else if !NEUTRAL_GEOMETRY.contains(&dependency.as_str()) {
                    violations.push(format!(
                        "{krate} depends on geometry algorithm/kernel/backend {dependency}; IFC bridges may depend only on neutral representations"
                    ));
                }
                continue;
            }

            if !is_ifc_crate(&dependency, &packages) || krate == FACADE {
                continue;
            }

            let allowed = layer_allows(krate, &dependency);
            if !allowed {
                violations.push(format!(
                    "{krate} -> {dependency} crosses an IFC layer; compose sibling capabilities in the facade/application instead"
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "IFC dependency boundary violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn facade_is_the_only_production_aggregator() {
    let packages = ifc_packages();
    let facade = production_dependencies(packages.get(FACADE).expect("ifc facade"));
    for required in ["ifc-model", "ifc-step", "ifc-properties", "ifc-geometry"] {
        assert!(facade.contains(required), "{FACADE} lost {required}");
    }

    for codec in CODECS {
        let dependencies = production_dependencies(packages.get(*codec).unwrap());
        assert!(
            dependencies
                .iter()
                .all(|name| !name.starts_with("ifc-") || GENERIC.contains(&name.as_str())),
            "codec {codec} acquired domain knowledge: {dependencies:?}"
        );
    }
}

#[test]
fn step_and_express_syntax_live_below_ifc() {
    let metadata = metadata();
    let root = ifc_root(&metadata);
    let packages = ifc_packages();

    for consumer in ["ifc-step", "ifc-schema"] {
        let dependencies = production_dependencies(packages.get(consumer).unwrap());
        assert!(
            dependencies.contains("openbim-step"),
            "{consumer} must consume the generic openbim-step substrate"
        );
    }
    // ifc-schema owns its declaration types and decodes its bundled tables
    // without a parser; only the opt-in `express`/`generation` features link
    // the EXPRESS extractor, so an openbim-step release cannot reach its
    // default build or its API.
    assert!(
        optional_behind_compile(packages.get("ifc-schema").unwrap(), "openbim-step"),
        "ifc-schema must link openbim-step only behind a non-default feature"
    );

    for extracted in ["lexer.rs", "escape.rs", "header.rs", "partition.rs"] {
        assert!(
            !root.join("ifc-step/src").join(extracted).exists(),
            "generic STEP source remains inside IFC: ifc-step/src/{extracted}"
        );
    }

    let express_adapter = std::fs::read_to_string(root.join("ifc-schema/src/express.rs"))
        .expect("ifc-schema EXPRESS adapter");
    assert!(
        express_adapter.contains("openbim_step::express"),
        "ifc-schema must delegate generic EXPRESS parsing to openbim-step"
    );
    assert!(
        !express_adapter.contains("struct Parser"),
        "generic EXPRESS parser implementation remains inside IFC"
    );
}

/// May `krate` depend on `dependency`, both being IFC-layer crates?
///
/// Extracted from the manifest walk so the rule can be exercised against
/// synthetic pairs. The walk alone only sees dependencies that actually
/// exist, so widening this rule would go unnoticed there until someone
/// wrote the offending dependency -- which is exactly the wrong time to
/// find out.
fn layer_allows(krate: &str, dependency: &str) -> bool {
    match krate {
        "ifc-model" | "ifc-schema" => false,
        UNITS => GENERIC.contains(&dependency),
        "ifc-step" => dependency == "ifc-model",
        // A metadata-tier catalog (ADR 0017): it owns no model records, so it
        // may read the schema tables for applicability but never the model.
        "ifc-template-catalog" => dependency == "ifc-schema",
        "ifc-xml" | "ifc-validate" => GENERIC.contains(&dependency),
        // ADR 0003, amended 2026-09-15: a bridge may depend on a bridge,
        // but only along an edge `BRIDGE_EDGES` names (#143). Justified by
        // measurement, not convenience -- every crate a thin `ifc-geometry`
        // pulls in is already in `ifc-alignment`, so the dependency adds
        // nothing a consumer has not already paid for. A semantic crate
        // still may not reach a sibling, and a non-bridge still may not
        // reach a bridge.
        _ if BRIDGES.contains(&krate) => {
            GENERIC.contains(&dependency)
                || dependency == UNITS
                || BRIDGE_EDGES.contains(&(krate, dependency))
        }
        _ => GENERIC.contains(&dependency) || dependency == UNITS,
    }
}

/// The layering rule, stated against synthetic pairs.
///
/// Pins both halves of the amended rule: what the exception permits, and
/// what it must keep refusing. Without this, widening the allowance to every
/// crate would pass the manifest walk unnoticed, because no semantic crate
/// depends on a bridge today.
#[test]
fn the_layer_rule_permits_only_bridge_to_bridge() {
    // The exception, and the one dependency it exists to allow.
    assert!(layer_allows("ifc-geometry", "ifc-alignment"));
    // Every other bridge pair stays refused (#143): no cycle back from
    // alignment, and georef composes with the others only in the facade.
    for (krate, dependency) in [
        ("ifc-alignment", "ifc-geometry"),
        ("ifc-geometry", "ifc-georef"),
        ("ifc-georef", "ifc-geometry"),
        ("ifc-alignment", "ifc-georef"),
        ("ifc-georef", "ifc-alignment"),
    ] {
        assert!(
            !layer_allows(krate, dependency),
            "{krate} -> {dependency} is not a stated bridge edge"
        );
    }

    // Generic stays available to everyone below the facade.
    assert!(layer_allows("ifc-cost", "ifc-model"));
    assert!(layer_allows("ifc-geometry", "ifc-schema"));

    // A semantic crate may not reach a bridge, however convenient.
    assert!(!layer_allows("ifc-cost", "ifc-geometry"));
    assert!(!layer_allows("ifc-schedule", "ifc-alignment"));
    assert!(!layer_allows("ifc-structural", "ifc-geometry"));

    // Semantic siblings remain independent of each other.
    assert!(!layer_allows("ifc-cost", "ifc-schedule"));

    // The units need the records and the tables, and no domain.
    assert!(layer_allows("ifc-units", "ifc-schema"));
    assert!(!layer_allows("ifc-units", "ifc-properties"));
    assert!(layer_allows("ifc-geometry", "ifc-units"));
    assert!(layer_allows("ifc-properties", "ifc-units"));
    assert!(!layer_allows("ifc-step", "ifc-units"));
    assert!(!layer_allows("ifc-model", "ifc-units"));

    // The foundations depend on nothing in the IFC layer.
    assert!(!layer_allows("ifc-model", "ifc-schema"));
    assert!(!layer_allows("ifc-schema", "ifc-model"));

    // The template catalog is metadata: schema tables yes, model records no.
    assert!(layer_allows("ifc-template-catalog", "ifc-schema"));
    assert!(!layer_allows("ifc-template-catalog", "ifc-model"));
    assert!(!layer_allows("ifc-template-catalog", "ifc-properties"));
}

/// The bridge edges in the manifests are exactly `BRIDGE_EDGES` (#143).
///
/// `dependencies_follow_the_ifc_layers` refuses an edge the table does not
/// name; this also refuses a table entry no manifest uses, so an allowance
/// cannot outlive the dependency it was granted for. Optional dependencies
/// count: `ifc-geometry` reaches `ifc-alignment` only behind `lowering`.
#[test]
fn bridge_edges_are_exactly_the_stated_ones() {
    let packages = ifc_packages();
    let bridges: Vec<(&str, &Package)> = BRIDGES
        .iter()
        .filter_map(|name| packages.get(*name).map(|package| (*name, package)))
        .collect();
    assert_eq!(
        bridges.len(),
        BRIDGES.len(),
        "expected every bridge crate by name, found {:?}",
        bridges.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    let mut actual = BTreeSet::new();
    for (krate, package) in &bridges {
        for dependency in production_dependencies(package) {
            if BRIDGES.contains(&dependency.as_str()) {
                actual.insert((krate.to_string(), dependency));
            }
        }
    }
    let stated: BTreeSet<(String, String)> = BRIDGE_EDGES
        .iter()
        .map(|(krate, dependency)| (krate.to_string(), dependency.to_string()))
        .collect();
    assert_eq!(
        actual, stated,
        "bridge-to-bridge dependencies differ from BRIDGE_EDGES and AGENTS.md"
    );
}

/// May the facade depend on `dependency`?
///
/// The other OpenBIM.rs standard families (IDS, BCF, ...) build on IFC, so a
/// facade dependency on one would be a cycle across repositories. The one
/// `openbim-*` crate below IFC is the generic STEP/EXPRESS substrate.
fn facade_allows(dependency: &str) -> bool {
    !dependency.starts_with("openbim-") || dependency == "openbim-step"
}

#[test]
fn the_facade_depends_on_no_openbim_standard_crate() {
    assert!(facade_allows("ifc-model"));
    assert!(facade_allows("openbim-step"));
    assert!(!facade_allows("openbim-ids"));
    assert!(!facade_allows("openbim-bcf"));

    let packages = ifc_packages();
    let facade = packages.get(FACADE).expect("ifc facade");
    // Every kind: a dev-dependency on a standard family is the same cycle.
    let dependencies: Vec<String> = facade
        .dependencies
        .iter()
        .map(|dependency| dependency.name.to_string())
        .collect();
    assert!(
        dependencies.len() >= 10,
        "expected the facade's dependency list, found {dependencies:?}"
    );
    let forbidden: Vec<_> = dependencies
        .iter()
        .filter(|name| !facade_allows(name))
        .collect();
    assert!(
        forbidden.is_empty(),
        "{FACADE} depends on OpenBIM.rs standard crates {forbidden:?}; those build on IFC, not the reverse"
    );
}

/// The bridge-to-bridge exception rests on a premise that can expire.
///
/// ADR 0003 (amended 2026-09-15) allows `ifc-alignment` to be reached by
/// another bridge because its dependency set is a strict superset of a thin
/// `ifc-geometry`: the allowance costs a consumer nothing it has not already
/// paid for. That argument holds only while alignment links the kernel
/// unconditionally.
///
/// If someone later makes those dependencies optional -- the same move
/// `ifc-geometry` made, and a reasonable one to want -- there would then be a
/// thin alignment that does NOT already carry the geometry cost, and the
/// justification silently evaporates while the allowance stays in the table.
///
/// This test fails at that moment and names the decision to revisit, so the
/// exception cannot outlive its evidence.
#[test]
fn the_bridge_exception_still_rests_on_unconditional_kernel_deps() {
    let packages = ifc_packages();
    let alignment = packages
        .get("ifc-alignment")
        .expect("ifc-alignment is a workspace member");

    let optional_kernel_deps: Vec<&str> = alignment
        .dependencies
        .iter()
        .filter(|dependency| dependency.optional && dependency.name.starts_with("axiolid-"))
        .map(|dependency| dependency.name.as_str())
        .collect();

    assert!(
        optional_kernel_deps.is_empty(),
        "ifc-alignment now has optional kernel dependencies ({}), so a thin \
         alignment build is possible and its dependency set is no longer a \
         superset of a thin ifc-geometry. The bridge-to-bridge allowance in \
         `dependencies_follow_the_ifc_layers` was justified by that superset \
         relationship (ADR 0003, amended 2026-09-15) and must be re-argued or \
         withdrawn -- along with whatever now depends on it, starting with \
         linear placement resolution.",
        optional_kernel_deps.join(", ")
    );
}

/// The kernel must be consumed as an immutable published release.
///
/// ADR 0004 requires a pinned, immutable kernel revision. A path dependency
/// points at a working tree that can change under the build, and a git
/// dependency resolves outside the registry; both were legitimate before the
/// kernel was published, and neither is now. A local path in particular
/// builds only on the machine that has it, so it breaks CI and every other
/// clone. Asserted rather than left to review.
#[test]
fn the_kernel_is_consumed_as_a_published_release() {
    let mut offenders = Vec::new();
    for (name, package) in ifc_packages() {
        for dependency in &package.dependencies {
            if !dependency.name.starts_with("axiolid") {
                continue;
            }
            if dependency.path.is_some() {
                offenders.push(format!(
                    "{name} -> {} by local path; commit a published version instead",
                    dependency.name
                ));
            } else if dependency
                .source
                .as_deref()
                .is_some_and(|source| source.starts_with("git+"))
            {
                offenders.push(format!(
                    "{name} -> {} by git; the kernel is on crates.io since 0.2.0",
                    dependency.name
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "kernel dependencies must be published releases (ADR 0004):\n{}",
        offenders.join("\n")
    );
}

/// Language bindings reach IFC through one path (ADR 0013): each host
/// binding depends on the shared binding core, and the core on the facade.
///
/// A binding reaching an `ifc-*` crate -- or even the facade -- directly
/// would duplicate logic the core shares between hosts and bypass the
/// layering the facade enforces.
const BINDING_CORE: &str = "openbim-ifc-binding-core";
const BINDINGS: &[&str] = &["openbim-ifc-wasm", "openbim-ifc-capi", "openbim-ifc-py"];

/// Host toolkits: allowed in a host binding, never in the shared core,
/// where one would make every binding pay for every host.
const HOST_CRATES: &[&str] = &["wasm-bindgen", "js-sys", "pyo3", "cbindgen", "libc"];

fn is_ifc_layer(dependency: &str) -> bool {
    dependency.starts_with("ifc-") || dependency.starts_with("axiolid") || dependency == FACADE
}

/// May a host binding depend on `dependency`?
fn binding_allows(dependency: &str) -> bool {
    dependency == BINDING_CORE || !is_ifc_layer(dependency)
}

/// May the binding core depend on `dependency`?
fn core_allows(dependency: &str) -> bool {
    dependency == FACADE || !(is_ifc_layer(dependency) || HOST_CRATES.contains(&dependency))
}

fn package_dependencies(name: &str) -> Option<BTreeSet<String>> {
    metadata()
        .packages
        .iter()
        .find(|package| package.name.as_str() == name)
        .map(production_dependencies)
}

#[test]
fn bindings_reach_ifc_only_through_the_binding_core() {
    for binding in BINDINGS {
        let dependencies =
            package_dependencies(binding).unwrap_or_else(|| panic!("{binding} is missing"));
        assert!(
            dependencies.contains(BINDING_CORE),
            "{binding} must depend on {BINDING_CORE}"
        );
        let bypass: Vec<_> = dependencies.iter().filter(|d| !binding_allows(d)).collect();
        assert!(
            bypass.is_empty(),
            "{binding} bypasses the binding core through {bypass:?}; ADR 0013"
        );
    }
}

/// The .NET package (#327) is C# over the C ABI's shared library: it reaches
/// IFC at run time through `openbim-ifc-capi`, never through a Rust
/// dependency. Its crate carries the package's version and tests only.
const DOTNET: &str = "openbim-ifc-dotnet";

#[test]
fn the_dotnet_package_reaches_ifc_only_through_the_c_abi() {
    let package = metadata()
        .packages
        .into_iter()
        .find(|package| package.name.as_str() == DOTNET)
        .unwrap_or_else(|| panic!("{DOTNET} is missing"));
    let dependencies: Vec<_> = package
        .dependencies
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert!(
        dependencies.is_empty(),
        "{DOTNET} depends on {dependencies:?}; it binds the C ABI from C# (ADR 0013)"
    );
}

#[test]
fn the_binding_core_depends_on_the_facade_and_no_host() {
    let dependencies = package_dependencies(BINDING_CORE).expect("binding core is a member");
    assert!(
        dependencies.contains(FACADE),
        "{BINDING_CORE} must depend on {FACADE}"
    );
    let wrong: Vec<_> = dependencies.iter().filter(|d| !core_allows(d)).collect();
    assert!(
        wrong.is_empty(),
        "{BINDING_CORE} depends on {wrong:?}; ADR 0013"
    );
}

#[test]
fn the_binding_rules_refuse_what_they_must() {
    assert!(binding_allows(BINDING_CORE));
    assert!(binding_allows("wasm-bindgen"));
    assert!(binding_allows("pyo3"));
    assert!(!binding_allows(FACADE), "hosts go through the core");
    assert!(!binding_allows("ifc-model"));
    assert!(!binding_allows("axiolid-core"));

    assert!(core_allows(FACADE));
    assert!(core_allows("thiserror"));
    assert!(!core_allows("ifc-model"));
    assert!(!core_allows("pyo3"));
    assert!(!core_allows("wasm-bindgen"));
}

/// Native hosts that may opt into the `rusty_alloc` allocator (#49).
const ALLOCATOR_HOSTS: &[&str] = &["openbim-ifc-capi", "openbim-ifc-py"];

/// The crates of the opt-in allocator. Both are pinned: `rusty_alloc-api`
/// only asks for `^2.2.1` of its core, so the core is a direct dependency
/// too, or a `cargo update` could swap the code under every allocation.
const ALLOCATOR_CRATES: &[&str] = &["rusty_alloc-api", "rusty_alloc"];

/// A global allocator is the final program's decision, so only the two
/// native bindings -- which ARE final artifacts -- may offer one, and only
/// as an opt-in feature: optional, never reachable from `default`, pinned
/// to an exact version, and absent from every library and from the WASM
/// binding. The C `mimalloc` it replaced is gone from the whole workspace.
/// Anything else is a regression of the policy recorded in #49.
#[test]
fn the_allocator_is_opt_in_pinned_and_only_in_native_bindings() {
    let metadata = metadata();
    let mut checked = 0;
    for package in &metadata.packages {
        assert!(
            !package.dependencies.iter().any(|d| d.name == "mimalloc"),
            "{} depends on the C mimalloc, replaced by rusty_alloc (#49)",
            package.name
        );
        let allocator_deps: Vec<_> = package
            .dependencies
            .iter()
            .filter(|d| ALLOCATOR_CRATES.contains(&d.name.as_str()))
            .collect();
        if !ALLOCATOR_HOSTS.contains(&package.name.as_str()) {
            assert!(
                allocator_deps.is_empty(),
                "{} depends on {:?}; only {ALLOCATOR_HOSTS:?} may, opt-in (#49)",
                package.name,
                allocator_deps.iter().map(|d| &d.name).collect::<Vec<_>>()
            );
            continue;
        }
        checked += 1;
        for krate in ALLOCATOR_CRATES {
            let dependency = allocator_deps
                .iter()
                .find(|d| d.name == *krate)
                .unwrap_or_else(|| panic!("{} lost its opt-in {krate}", package.name));
            assert!(
                optional_behind_compile(package, krate),
                "{} must keep {krate} optional and off by default (#49)",
                package.name
            );
            let requirement = dependency.req.to_string();
            assert!(
                requirement.starts_with('=') && !requirement.contains(','),
                "{} must pin {krate} exactly, found `{requirement}` (#49)",
                package.name
            );
        }
    }
    assert_eq!(
        checked,
        ALLOCATOR_HOSTS.len(),
        "a native binding is missing"
    );
}

/// The command-line tool (#329) is an application over the facade, like a
/// binding is over the binding core: it reaches IFC only through
/// `openbim-ifc`, never through an `ifc-*` crate, the binding core or an
/// execution provider. Its facade features stay kernel-free: `geometry` (the
/// lowering) and `mesh` (an execution provider, ADR 0004) are left out, and no
/// default feature turns them on; `export` opts into `mesh` (#460).
const CLI: &str = "openbim-ifc-cli";

/// May the command-line tool depend on `dependency`?
fn cli_allows(dependency: &str) -> bool {
    dependency == FACADE || !(is_ifc_layer(dependency) || dependency == BINDING_CORE)
}

/// Whether `package`'s default features reach the feature entry `wanted`.
fn default_reaches(package: &Package, wanted: &str) -> bool {
    let (mut seen, mut stack) = (BTreeSet::new(), vec!["default".to_owned()]);
    while let Some(feature) = stack.pop() {
        if feature == wanted {
            return true;
        }
        if seen.insert(feature.clone()) {
            stack.extend(
                package
                    .features
                    .get(&feature)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
        }
    }
    false
}

#[test]
fn the_cli_reaches_ifc_only_through_the_facade() {
    assert!(cli_allows(FACADE));
    assert!(cli_allows("clap"));
    assert!(!cli_allows("ifc-validate"));
    assert!(!cli_allows(BINDING_CORE));
    assert!(!cli_allows("axiolid-mesh-compile"));

    let package = metadata()
        .packages
        .into_iter()
        .find(|package| package.name.as_str() == CLI)
        .unwrap_or_else(|| panic!("{CLI} is missing"));
    let dependencies = production_dependencies(&package);
    assert!(
        dependencies.contains(FACADE),
        "{CLI} must depend on {FACADE}"
    );
    let bypass: Vec<_> = dependencies.iter().filter(|d| !cli_allows(d)).collect();
    assert!(
        bypass.is_empty(),
        "{CLI} bypasses the facade through {bypass:?}"
    );
    let facade = package
        .dependencies
        .iter()
        .find(|dependency| dependency.name == FACADE)
        .expect("facade dependency");
    assert!(
        facade.features.len() >= 3,
        "expected the facade's feature list, found {:?}",
        facade.features
    );
    for kernel in ["geometry", "mesh", "full"] {
        assert!(
            !facade.features.iter().any(|feature| feature == kernel),
            "{CLI} enables the facade's `{kernel}`, which links the geometry kernel"
        );
        assert!(
            !default_reaches(&package, &format!("{FACADE}/{kernel}")),
            "a default feature of {CLI} enables the facade's `{kernel}`; it is opt-in"
        );
    }
}
