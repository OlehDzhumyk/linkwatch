//! The layer order of the workspace (ADR 0007, docs/ARCHITECTURE.md section 3.0), checked
//! against the dependency lists that `cargo metadata` reports. The compiler stops an import of a
//! crate that is not in a `Cargo.toml`; this test stops a wrong line in a `Cargo.toml`.
//!
//! It fails on an upward edge, on tokio in a pure crate and on a crate that is in no layer.
//! Every kind of dependency counts: normal, dev, build, optional and per target.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::process::Command;

use serde_json::Value;

/// The layers, lowest first. A crate may depend on crates of its own layer or of a lower one.
/// This test is the enforced order. The diagram and the table in ARCHITECTURE section 3.0 are
/// copies and must agree with it; a new crate gets its place here first.
const LAYERS: &[(&str, &[&str])] = &[
    ("model", &["lw-model"]),
    ("core", &["lw-core"]),
    ("config", &["lw-config"]),
    ("adapters", &["lw-clock", "lw-sense", "lw-store"]),
    ("live", &["lw-live"]),
    ("extensions", &["lw-tls", "lw-notify", "lw-security", "lw-site", "lw-speed", "lw-router"]),
    ("services", &["lw-session", "lw-run", "lw-check"]),
    ("surfaces", &["lw-support-report", "lw-web"]),
    ("binary", &["linkwatch"]),
];

/// The crates with no IO and no async runtime (their `clippy.toml` bans the rest).
const PURE: &[&str] = &["lw-model", "lw-core", "lw-security"];

/// One dependency line of a crate.
struct Dep {
    name: String,
    dev: bool,
}

/// Crate name of every workspace member, with its dependency lines.
type Graph = BTreeMap<String, Vec<Dep>>;

/// Dependency lines of a made-up graph: (crate, dependency, is dev).
type Edges = &'static [(&'static str, &'static str, bool)];

fn layer_of(name: &str) -> Option<(usize, &'static str)> {
    LAYERS.iter().enumerate().find(|(_, (_, crates))| crates.contains(&name)).map(|(rank, (layer, _))| (rank, *layer))
}

fn is_tokio(name: &str) -> bool {
    name == "tokio" || name.starts_with("tokio-")
}

/// The chain of crates from `name` to tokio, if there is one. A dev-dependency counts for the
/// crate that is checked (`own`), but Cargo does not pass it on to a crate above.
fn path_to_tokio(graph: &Graph, name: &str, own: bool, seen: &mut BTreeSet<String>) -> Option<String> {
    for dep in graph.get(name)?.iter().filter(|d| own || !d.dev) {
        if is_tokio(&dep.name) {
            return Some(format!("{name} -> {}", dep.name));
        }
        if seen.insert(dep.name.clone())
            && let Some(rest) = path_to_tokio(graph, &dep.name, false, seen)
        {
            return Some(format!("{name} -> {rest}"));
        }
    }
    None
}

/// Every broken rule, one line each; empty when the graph is right.
fn violations(graph: &Graph) -> Vec<String> {
    let mut found = Vec::new();
    for (name, deps) in graph {
        let Some((rank, layer)) = layer_of(name) else {
            found.push(format!("{name} is in no layer: add it to LAYERS and to ARCHITECTURE section 3.0"));
            continue;
        };
        for dep in deps {
            if let Some((dep_rank, dep_layer)) = layer_of(&dep.name)
                && dep_rank > rank
            {
                found.push(format!("upward edge: {name} ({layer}) depends on {} ({dep_layer})", dep.name));
            }
        }
        if PURE.contains(&name.as_str())
            && let Some(path) = path_to_tokio(graph, name, true, &mut BTreeSet::new())
        {
            found.push(format!("pure crate takes tokio: {path}"));
        }
    }
    found
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value[key].as_str().ok_or_else(|| format!("cargo metadata: no text field `{key}`"))
}

fn list<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    value[key].as_array().ok_or_else(|| format!("cargo metadata: no list field `{key}`"))
}

#[expect(clippy::disallowed_methods, reason = "a test of the manifests asks cargo itself; the product still starts no subprocess")]
fn workspace_graph() -> Result<Graph, Box<dyn Error>> {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--offline", "--format-version", "1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    let metadata: Value = serde_json::from_slice(&out.stdout)?;
    let mut graph = Graph::new();
    for package in list(&metadata, "packages")? {
        let mut deps = Vec::new();
        for dep in list(package, "dependencies")? {
            deps.push(Dep { name: text(dep, "name")?.to_owned(), dev: dep["kind"].as_str() == Some("dev") });
        }
        graph.insert(text(package, "name")?.to_owned(), deps);
    }
    Ok(graph)
}

#[test]
fn the_workspace_keeps_the_layer_order() {
    let graph = workspace_graph().unwrap();
    // A name in LAYERS with no crate means a stale table, or metadata that was not read.
    for name in LAYERS.iter().flat_map(|(_, crates)| crates.iter()) {
        assert!(graph.contains_key(*name), "LAYERS names {name}, which is not in the workspace");
    }
    let found = violations(&graph);
    assert!(found.is_empty(), "layer rules broken (ADR 0007):\n{}", found.join("\n"));
}

fn graph_of(edges: Edges) -> Graph {
    let mut graph = Graph::new();
    for (from, to, dev) in edges {
        let dep = Dep { name: (*to).to_owned(), dev: *dev };
        graph.entry((*from).to_owned()).or_default().push(dep);
    }
    graph
}

#[test]
fn each_rule_fails_on_a_known_bad_graph() {
    const NORMAL: bool = false;
    const DEV: bool = true;
    // (edges, the text of the one violation; "" for none)
    let rows: &[(Edges, &str)] = &[
        (&[("lw-run", "lw-web", NORMAL)], "upward edge: lw-run (services) depends on lw-web (surfaces)"),
        (&[("lw-store", "lw-live", DEV)], "upward edge: lw-store (adapters) depends on lw-live (live)"),
        (&[("lw-core", "lw-config", NORMAL)], "upward edge: lw-core (core) depends on lw-config (config)"),
        (&[("lw-core", "tokio", NORMAL)], "pure crate takes tokio: lw-core -> tokio"),
        (&[("lw-model", "tokio-util", DEV)], "pure crate takes tokio: lw-model -> tokio-util"),
        (&[("lw-security", "lw-sense", NORMAL), ("lw-sense", "tokio", NORMAL)], "pure crate takes tokio: lw-security -> lw-sense -> tokio"),
        (&[("lw-new", "lw-model", NORMAL)], "lw-new is in no layer"),
        // Allowed: the same layer, a lower layer, and a dev-only tokio of a crate below.
        (&[("lw-run", "lw-session", DEV), ("lw-run", "lw-model", NORMAL)], ""),
        (&[("lw-security", "lw-model", NORMAL), ("lw-model", "serde", NORMAL)], ""),
        (&[("lw-security", "lw-sense", NORMAL), ("lw-sense", "tokio", DEV)], ""),
    ];
    for (edges, want) in rows {
        let found = violations(&graph_of(edges));
        if want.is_empty() {
            assert!(found.is_empty(), "{edges:?}: {found:?}");
        } else {
            assert_eq!(found.len(), 1, "{edges:?}: {found:?}");
            assert!(found[0].starts_with(want), "{edges:?}: {found:?}");
        }
    }
}
