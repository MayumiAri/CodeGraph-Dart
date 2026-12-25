// Copyright 2024-2026 Andrey Vasilevsky <anvanster@gmail.com>
// SPDX-License-Identifier: Apache-2.0

use codegraph::{CodeGraph, Direction, EdgeType, NodeType, PropertyMap};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use url::Url;

pub(crate) fn is_file_import(uri: &str) -> bool {
    uri.starts_with("package:")
        || matches!(
            Url::parse(uri),
            Err(url::ParseError::RelativeUrlWithoutBase)
        )
}

#[derive(Deserialize)]
struct PackageConfig {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    name: String,
    root_uri: String,
    package_uri: String,
}

fn directory_url(mut url: Url) -> Option<Url> {
    if !url.path().ends_with('/') {
        url.path_segments_mut().ok()?.push("");
    }
    Some(url)
}

fn read_packages(config: &Path) -> HashMap<String, Url> {
    let Some((config_url, config)) = Url::from_file_path(config).ok().zip(
        std::fs::read(config)
            .ok()
            .and_then(|data| serde_json::from_slice::<PackageConfig>(&data).ok()),
    ) else {
        return HashMap::new();
    };
    config
        .packages
        .into_iter()
        .filter_map(|package| {
            let root = directory_url(config_url.join(&package.root_uri).ok()?)?;
            let base = directory_url(root.join(&package.package_uri).ok()?)?;
            Some((package.name, base))
        })
        .collect()
}

fn find_package_file(packages: &HashMap<String, Url>, uri: &str) -> Option<PathBuf> {
    let (name, relative) = uri.strip_prefix("package:")?.split_once('/')?;
    let base = packages.get(name)?;
    let target = base.join(relative).ok()?;
    let path = target.to_file_path().ok()?;
    if target.query().is_some()
        || target.fragment().is_some()
        || !path.starts_with(base.to_file_path().ok()?)
    {
        return None;
    }
    path.canonicalize().ok()
}

/// Connect Dart relative and package imports to indexed files.
pub fn resolve_file_imports(graph: &mut CodeGraph) {
    let dart_files: Vec<_> = graph
        .query()
        .node_type(NodeType::CodeFile)
        .property("language", "dart")
        .execute()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| {
            let node = graph.get_node(id).ok()?;
            let path = Path::new(node.properties.get_string("path")?);
            Some((path.canonicalize().ok()?, id))
        })
        .collect();
    let file_ids: HashMap<_, _> = dart_files.iter().map(|(path, id)| (path, *id)).collect();
    let mut configs = HashMap::new();

    for (path, source) in &dart_files {
        let mut imports: HashSet<_> = graph
            .get_node(*source)
            .ok()
            .and_then(|node| node.properties.get_string_list_compat("dart_file_imports"))
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut edges_by_uri: HashMap<String, Vec<_>> = HashMap::new();
        for target in graph
            .get_neighbors_by_edge_type(*source, Direction::Outgoing, EdgeType::Imports)
            .unwrap_or_default()
        {
            let Ok(node) = graph.get_node(target) else {
                continue;
            };
            let placeholder = if node.node_type == NodeType::Module {
                node.properties
                    .get_string("name")
                    .filter(|name| is_file_import(name))
            } else {
                None
            };
            for id in graph.get_edges_between(*source, target).unwrap_or_default() {
                let Ok(edge) = graph.get_edge(id) else {
                    continue;
                };
                if edge.edge_type == EdgeType::Imports {
                    if let Some(uri) =
                        placeholder.or_else(|| edge.properties.get_string("dart_import_uri"))
                    {
                        edges_by_uri.entry(uri.to_string()).or_default().push((
                            id,
                            target,
                            edge.properties.clone(),
                        ));
                    }
                }
            }
        }

        // Indexes created before package resolution only have placeholder edges.
        if edges_by_uri.keys().any(|uri| !imports.contains(uri)) {
            imports.extend(edges_by_uri.keys().cloned());
            if let Ok(node) = graph.get_node(*source) {
                let props = node.properties.clone().with(
                    "dart_file_imports",
                    imports.iter().cloned().collect::<Vec<_>>(),
                );
                let _ = graph.update_node_properties(*source, props);
            }
        }
        if imports.is_empty() {
            continue;
        }

        let config = if imports.iter().any(|uri| uri.starts_with("package:")) {
            path.ancestors()
                .skip(1)
                .map(|dir| dir.join(".dart_tool/package_config.json"))
                .find(|file| file.is_file())
        } else {
            None
        };
        let packages = config.as_ref().map(|file| {
            configs
                .entry(file.clone())
                .or_insert_with(|| read_packages(file))
        });
        for uri in imports {
            let imported_path = if uri.starts_with("package:") {
                packages
                    .as_deref()
                    .and_then(|packages| find_package_file(packages, &uri))
            } else {
                Url::from_file_path(path).ok().and_then(|base| {
                    let target = base.join(&uri).ok()?;
                    if target.query().is_some() || target.fragment().is_some() {
                        return None;
                    }
                    target.to_file_path().ok()?.canonicalize().ok()
                })
            };
            let target = imported_path.and_then(|path| file_ids.get(&path).copied());
            let edges = edges_by_uri.remove(&uri).unwrap_or_default();
            let existing = edges.iter().find(|(_, id, _)| match target {
                Some(target) => *id == target,
                None => graph
                    .get_node(*id)
                    .is_ok_and(|node| node.node_type == NodeType::Module),
            });
            let edge_to_keep = if let Some((id, _, _)) = existing {
                *id
            } else {
                let target = match target {
                    Some(id) => id,
                    None => {
                        let props = PropertyMap::new()
                            .with("name", uri.clone())
                            .with("is_external", "true");
                        let Ok(id) = graph.add_node(NodeType::Module, props) else {
                            continue;
                        };
                        id
                    }
                };
                let props = edges
                    .first()
                    .map(|(_, _, props)| props.clone())
                    .unwrap_or_default()
                    .with("dart_import_uri", uri);
                let Ok(id) = graph.add_edge(*source, target, EdgeType::Imports, props) else {
                    continue;
                };
                id
            };
            for (id, _, _) in edges {
                if id != edge_to_keep {
                    let _ = graph.delete_edge(id);
                }
            }
        }
    }
}
