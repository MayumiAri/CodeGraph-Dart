// Copyright 2024-2026 Andrey Vasilevsky <anvanster@gmail.com>
// SPDX-License-Identifier: Apache-2.0

//! Integration tests for Dart parser

use codegraph::CodeGraph;
use codegraph_dart::DartParser;
use codegraph_parser_api::CodeParser;
use std::path::Path;

const SAMPLE_APP: &str = include_str!("fixtures/sample_app.dart");

#[test]
fn test_parse_sample_app_classes() {
    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();

    let file_info = parser
        .parse_source(SAMPLE_APP, Path::new("sample_app.dart"), &mut graph)
        .unwrap();

    // Should find Entity, User, Product, UserService classes
    assert!(
        file_info.classes.len() >= 4,
        "Expected at least 4 classes, found {}",
        file_info.classes.len()
    );

    let mut class_names = Vec::new();
    for class_id in &file_info.classes {
        let node = graph.get_node(*class_id).unwrap();
        if let Some(codegraph::PropertyValue::String(name)) = node.properties.get("name") {
            class_names.push(name.clone());
        }
    }

    assert!(
        class_names.iter().any(|n| n.contains("Entity")),
        "Should contain Entity class, found: {:?}",
        class_names
    );
    assert!(
        class_names
            .iter()
            .any(|n| n.contains("User") && !n.contains("UserService")),
        "Should contain User class, found: {:?}",
        class_names
    );
    assert!(
        class_names.iter().any(|n| n.contains("Product")),
        "Should contain Product class, found: {:?}",
        class_names
    );
    assert!(
        class_names.iter().any(|n| n.contains("UserService")),
        "Should contain UserService class, found: {:?}",
        class_names
    );

    println!("Classes found: {:?}", class_names);
}

#[test]
fn test_parse_sample_app_functions() {
    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();

    let file_info = parser
        .parse_source(SAMPLE_APP, Path::new("sample_app.dart"), &mut graph)
        .unwrap();

    // Should find multiple methods
    assert!(
        file_info.functions.len() >= 5,
        "Expected at least 5 functions/methods, found {}",
        file_info.functions.len()
    );

    let mut func_names = Vec::new();
    for func_id in &file_info.functions {
        let node = graph.get_node(*func_id).unwrap();
        if let Some(codegraph::PropertyValue::String(name)) = node.properties.get("name") {
            func_names.push(name.clone());
        }
    }

    // Check for specific methods
    assert!(
        func_names.iter().any(|n| n.contains("addRole")),
        "Should contain addRole method, found: {:?}",
        func_names
    );
    assert!(
        func_names.iter().any(|n| n.contains("createUser")),
        "Should contain createUser method, found: {:?}",
        func_names
    );

    println!("Functions found: {} total", func_names.len());
    println!(
        "Sample functions: {:?}",
        &func_names[..func_names.len().min(10)]
    );
}

#[test]
fn test_parse_sample_app_imports() {
    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();

    let file_info = parser
        .parse_source(SAMPLE_APP, Path::new("sample_app.dart"), &mut graph)
        .unwrap();

    // Should find dart:async and dart:convert imports
    assert!(
        file_info.imports.len() >= 2,
        "Expected at least 2 imports, found {}",
        file_info.imports.len()
    );

    let mut import_names = Vec::new();
    for import_id in &file_info.imports {
        let node = graph.get_node(*import_id).unwrap();
        if let Some(codegraph::PropertyValue::String(name)) = node.properties.get("name") {
            import_names.push(name.clone());
        }
    }

    println!("Imports found: {:?}", import_names);
}

#[test]
fn test_file_imports_link_to_indexed_files_and_survive_reindex() {
    use codegraph::{Direction, EdgeType, NodeType};
    use std::fs;

    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    for dir in [".dart_tool", "lib", "test", "unrelated/lib"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(
        root.join(".dart_tool/package_config.json"),
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )
    .unwrap();

    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();
    let sources = [
        (
            "test/widget_test.dart",
            "import 'package:app/main.dart'; import 'package:flutter/material.dart'; import '../lib/helper.dart';",
        ),
        ("lib/main.dart", "void main() {}"),
        ("unrelated/lib/main.dart", "void main() {}"),
        ("lib/helper.dart", "void helper() {}"),
    ];
    let ids: Vec<_> = sources
        .iter()
        .map(|(relative, text)| {
            let path = root.join(relative);
            fs::write(&path, text).unwrap();
            parser.parse_file(&path, &mut graph).unwrap().file_id
        })
        .collect();
    let imports = |graph: &CodeGraph| {
        graph
            .get_neighbors_by_edge_type(ids[0], Direction::Outgoing, EdgeType::Imports)
            .unwrap()
    };

    codegraph_dart::resolve_file_imports(&mut graph);
    let resolved = imports(&graph);
    assert_eq!(resolved.len(), 3);
    assert!(resolved.contains(&ids[1]));
    assert!(!resolved.contains(&ids[2]));
    assert!(resolved.contains(&ids[3]));
    assert!(resolved.iter().any(
        |&id| graph.get_node(id).unwrap().properties.get_string("name")
            == Some("package:flutter/material.dart")
    ));
    let edge_count = graph.edge_count();
    codegraph_dart::resolve_file_imports(&mut graph);
    assert_eq!(graph.edge_count(), edge_count);

    graph.delete_node(ids[1]).unwrap();
    codegraph_dart::resolve_file_imports(&mut graph);
    assert!(imports(&graph).iter().any(|&id| {
        let node = graph.get_node(id).unwrap();
        node.node_type == NodeType::Module
            && node.properties.get_string("name") == Some("package:app/main.dart")
    }));
    let replacement = parser
        .parse_file(&root.join("lib/main.dart"), &mut graph)
        .unwrap();
    codegraph_dart::resolve_file_imports(&mut graph);
    assert_eq!(imports(&graph).len(), 3);
    assert!(imports(&graph).contains(&replacement.file_id));
}

#[test]
fn test_dart_call_edges_resolve_receiver_types() {
    use codegraph::{Direction, EdgeType};

    let source = r#"
class Other {
  void divide() {}
  void move() {}
}

class Cell {
  void divide() { move(); }
  void move() {}
  int get value => compute();
  int compute() => 1;
}

void main() {
  final cell = Cell();
  cell.divide();
  {
    final cell = Other();
    cell.divide();
  }
  cell.move();
}

void dynamicCall(dynamic unknown) { unknown.divide(); }
"#;
    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();

    let file = parser
        .parse_source(source, Path::new("call_edges.dart"), &mut graph)
        .unwrap();

    let symbol = |id| {
        let node = graph.get_node(id).unwrap();
        let name = node.properties.get_string("name").unwrap();
        match node.properties.get_string("parent_class") {
            Some(class) => format!("{class}.{name}"),
            None => name.to_string(),
        }
    };
    let callees = |caller: &str| {
        let id = *file
            .functions
            .iter()
            .find(|&&id| symbol(id) == caller)
            .unwrap();
        let mut names: Vec<_> = graph
            .get_neighbors_by_edge_type(id, Direction::Outgoing, EdgeType::Calls)
            .unwrap()
            .into_iter()
            .map(symbol)
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        callees("main"),
        ["Cell.divide", "Cell.move", "Other.divide"]
    );
    assert_eq!(callees("Cell.divide"), ["Cell.move"]);
    assert_eq!(callees("Cell.value"), ["Cell.compute"]);
    assert!(callees("Other.divide").is_empty());
    assert!(callees("dynamicCall").is_empty());

    let class = *file
        .classes
        .iter()
        .find(|&&id| symbol(id) == "Cell")
        .unwrap();
    let mut members: Vec<_> = graph
        .get_neighbors_by_edge_type(class, Direction::Outgoing, EdgeType::Contains)
        .unwrap()
        .into_iter()
        .map(symbol)
        .collect();
    members.sort();
    assert_eq!(
        members,
        ["Cell.compute", "Cell.divide", "Cell.move", "Cell.value"]
    );
}

#[test]
fn test_parse_sample_app_complexity() {
    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();

    let file_info = parser
        .parse_source(SAMPLE_APP, Path::new("sample_app.dart"), &mut graph)
        .unwrap();

    // At least one function should have complexity > 1 (addRole, _validateRole have if-statements)
    let mut found_complex = false;
    for func_id in &file_info.functions {
        let node = graph.get_node(*func_id).unwrap();
        if let Some(codegraph::PropertyValue::Int(complexity)) = node.properties.get("complexity") {
            if *complexity > 1 {
                found_complex = true;
                let name = node
                    .properties
                    .get("name")
                    .and_then(|v| {
                        if let codegraph::PropertyValue::String(s) = v {
                            Some(s.as_str())
                        } else {
                            None
                        }
                    })
                    .unwrap_or("?");
                println!("Complex function: {} (complexity={})", name, complexity);
            }
        }
    }

    assert!(
        found_complex,
        "Expected at least one function with complexity > 1"
    );
}

#[test]
fn test_parse_sample_app_summary() {
    let parser = DartParser::new();
    let mut graph = CodeGraph::in_memory().unwrap();

    let file_info = parser
        .parse_source(SAMPLE_APP, Path::new("sample_app.dart"), &mut graph)
        .unwrap();

    println!("\n=== Dart Parser Sample App Summary ===");
    println!("File: sample_app.dart");
    println!("Lines: {}", file_info.line_count);
    println!("Classes: {}", file_info.classes.len());
    println!("Functions: {}", file_info.functions.len());
    println!("Imports: {}", file_info.imports.len());
    println!("Parse time: {:?}", file_info.parse_time);
    println!("======================================\n");

    assert!(file_info.line_count > 50);
    assert!(!file_info.classes.is_empty());
    assert!(!file_info.functions.is_empty());
}
