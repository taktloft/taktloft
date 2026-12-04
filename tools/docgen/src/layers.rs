// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The crate layer rules of ADR 0009 (#373), checked on `cargo metadata`.
//!
//! ```text
//! crates/*/Cargo.toml   [package.metadata.taktloft] layer = "core"
//! Cargo.toml            [workspace.metadata.taktloft.layers]      layer → layers it may use
//!                       [workspace.metadata.taktloft.only]        crate → narrower list
//!                       [[workspace.metadata.taktloft.exception]] from, to, why
//! ```
//!
//! Every normal and build dependency of one of our crates on another must go to a layer its
//! own layer (or its narrower list) allows, or be a named exception. Dev dependencies are
//! free: a test may use anything. An exception that no dependency uses any more is an error
//! too, so the issue that removes the dependency also removes the exception.

use std::collections::BTreeMap;

use serde_json::Value;

/// The problems in `metadata` (the JSON of `cargo metadata --format-version 1 --no-deps`),
/// one readable line each; empty if the rules hold.
pub fn check(metadata: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    let rules = &metadata["metadata"]["taktloft"];
    let mut allowed: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    match rules["layers"].as_object() {
        Some(layers) => {
            for (layer, uses) in layers {
                allowed.insert(layer, strings(uses));
            }
        }
        None => problems.push(
            "Cargo.toml has no [workspace.metadata.taktloft.layers] table (ADR 0009)".to_string(),
        ),
    }
    for (layer, uses) in &allowed {
        for used in uses {
            if !allowed.contains_key(used) {
                problems.push(format!("layer {layer} may use unknown layer {used:?}"));
            }
        }
    }

    let packages = metadata["packages"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let mut layer_of: BTreeMap<&str, &str> = BTreeMap::new();
    for package in packages {
        let name = package["name"].as_str().unwrap_or("?");
        match package["metadata"]["taktloft"]["layer"].as_str() {
            Some(layer) if allowed.contains_key(layer) => {
                layer_of.insert(name, layer);
            }
            Some(layer) => problems.push(format!("{name}: unknown layer {layer:?}")),
            None => problems.push(format!(
                "{name}: no layer; add [package.metadata.taktloft] layer = \"…\" to its \
                 Cargo.toml (ADR 0009)"
            )),
        }
    }

    let mut only: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    if let Some(table) = rules["only"].as_object() {
        for (name, uses) in table {
            if !layer_of.contains_key(name.as_str()) {
                problems.push(format!(
                    "[workspace.metadata.taktloft.only]: no crate {name}"
                ));
            }
            only.insert(name, strings(uses));
        }
    }
    let exceptions: Vec<(&str, &str)> = rules["exception"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|e| {
            (
                e["from"].as_str().unwrap_or("?"),
                e["to"].as_str().unwrap_or("?"),
            )
        })
        .collect();
    let mut used_exceptions = vec![false; exceptions.len()];

    for package in packages {
        let name = package["name"].as_str().unwrap_or("?");
        let Some(&layer) = layer_of.get(name) else {
            continue;
        };
        let layer_allows = allowed.get(layer).map_or(&[][..], Vec::as_slice);
        let crate_allows = only.get(name);
        let deps = package["dependencies"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        for dep in deps {
            if dep["kind"].as_str() == Some("dev") {
                continue;
            }
            let target = dep["name"].as_str().unwrap_or("?");
            let Some(&target_layer) = layer_of.get(target) else {
                continue; // a third-party crate, or ours without a layer (reported above)
            };
            if let Some(i) = exceptions.iter().position(|&e| e == (name, target)) {
                used_exceptions[i] = true;
                continue;
            }
            let rule = if !layer_allows.contains(&target_layer) {
                format!("{layer} may not depend on {target_layer}")
            } else if let Some(only) = crate_allows.filter(|only| !only.contains(&target_layer)) {
                format!("{name} may only use {}", only.join(", "))
            } else {
                continue;
            };
            problems.push(format!("{name} → {target}: {rule} (ADR 0009)"));
        }
    }
    for ((from, to), used) in exceptions.iter().zip(used_exceptions) {
        if !used {
            problems.push(format!(
                "exception {from} → {to} is not needed any more: remove it from Cargo.toml"
            ));
        }
    }
    problems
}

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(Value::as_str)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn package(name: &str, layer: Option<&str>, deps: &[(&str, Option<&str>)]) -> Value {
        let deps: Vec<Value> = deps
            .iter()
            .map(|(name, kind)| json!({ "name": name, "kind": kind }))
            .collect();
        let metadata = match layer {
            Some(layer) => json!({ "taktloft": { "layer": layer } }),
            None => Value::Null,
        };
        json!({ "name": name, "metadata": metadata, "dependencies": deps })
    }

    fn workspace(packages: Vec<Value>) -> Value {
        json!({
            "packages": packages,
            "metadata": { "taktloft": {
                "layers": {
                    "core": ["score", "foundation"],
                    "score": ["score", "foundation"],
                    "foundation": ["foundation"],
                },
                "only": { "engine": ["score"] },
                "exception": [{ "from": "player", "to": "loader", "why": "test" }],
            }},
        })
    }

    #[test]
    fn allowed_edges_pass() {
        let metadata = workspace(vec![
            package(
                "engine",
                Some("core"),
                &[("document", None), ("anyhow", None)],
            ),
            package("player", Some("core"), &[("model", None), ("loader", None)]),
            package("loader", Some("core"), &[]),
            package(
                "document",
                Some("score"),
                &[("model", None), ("engine", Some("dev"))],
            ),
            package("model", Some("foundation"), &[]),
        ]);
        assert_eq!(check(&metadata), Vec::<String>::new());
    }

    #[test]
    fn forbidden_edges_missing_layers_and_stale_exceptions_fail() {
        let metadata = workspace(vec![
            package("engine", Some("core"), &[("model", None)]),
            package("player", Some("core"), &[("engine", Some("build"))]),
            package("document", Some("score"), &[("player", None)]),
            package("model", None, &[]),
            package("odd", Some("nowhere"), &[]),
        ]);
        assert_eq!(
            check(&metadata),
            [
                "model: no layer; add [package.metadata.taktloft] layer = \"…\" to its Cargo.toml (ADR 0009)",
                "odd: unknown layer \"nowhere\"",
                "player → engine: core may not depend on core (ADR 0009)",
                "document → player: score may not depend on core (ADR 0009)",
                "exception player → loader is not needed any more: remove it from Cargo.toml",
            ]
        );
        let metadata = workspace(vec![
            package("engine", Some("core"), &[("model", None)]),
            package("player", Some("core"), &[("loader", None)]),
            package("loader", Some("core"), &[]),
            package("model", Some("foundation"), &[]),
        ]);
        assert_eq!(
            check(&metadata),
            ["engine → model: engine may only use score (ADR 0009)"]
        );
        let metadata = workspace(vec![
            package("engine", Some("core"), &[("player", None)]),
            package("player", Some("core"), &[("loader", None)]),
            package("loader", Some("core"), &[]),
        ]);
        assert_eq!(
            check(&metadata),
            ["engine → player: core may not depend on core (ADR 0009)"]
        );
    }
}
