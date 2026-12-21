#[cfg(test)]
mod tests {
    use spaghetti::core::types::{CodeMetrics, FileNode, Language, SymbolKind};
    use spaghetti::graph::cycles::CycleDetector;
    use spaghetti::graph::dependency::DependencyGraph;
    use spaghetti::mcp::McpApi;
    use spaghetti::scanner::loc::count_lines;
    use spaghetti::scanner::symbols::extract_symbols;
    use std::{path::PathBuf, process::Command};

    #[test]
    fn test_loc_counter_rust() {
        let code = r#"
        // Line 1 is a comment
        /* Block comment */
        fn hello() {
            println!("Hello world");
        }
        "#;
        let metrics = count_lines(code, Language::Rust);
        assert_eq!(metrics.comments, 2);
        assert_eq!(metrics.sloc, 3);
    }

    #[test]
    fn test_loc_json_grouped_and_flat_limits() {
        let file = |path: &str, language, sloc| FileNode {
            path: PathBuf::from(path),
            rel_path: PathBuf::from(path),
            language,
            metrics: CodeMetrics {
                sloc,
                ..CodeMetrics::default()
            },
            symbols: Vec::new(),
            imports: Vec::new(),
        };
        let files = [
            file("a.rs", Language::Rust, 5),
            file("b.rs", Language::Rust, 6),
            file("c.py", Language::Python, 8),
        ];
        let output = |flat| {
            serde_json::from_str::<serde_json::Value>(&McpApi::loc_json(&files, flat, Some(1)))
                .unwrap()
        };

        assert_eq!(
            output(false),
            serde_json::json!({
                "total_sloc": 19,
                "groups": [
                    {"language": "Rust", "total_sloc": 11, "total_files": 2,
                     "files": [{"rel_path": "b.rs", "language": "Rust", "sloc": 6}]},
                    {"language": "Python", "total_sloc": 8, "total_files": 1,
                     "files": [{"rel_path": "c.py", "language": "Python", "sloc": 8}]},
                ],
            })
        );
        assert_eq!(
            output(true),
            serde_json::json!({
                "total_sloc": 19,
                "files": [{"rel_path": "c.py", "language": "Python", "sloc": 8}],
            })
        );
    }

    #[test]
    fn test_loc_counter_new_languages() {
        // Haskell
        let hs_code = "{- block -}\n-- line\nmain = putStrLn \"hi\"";
        let hs_metrics = count_lines(hs_code, Language::Haskell);
        assert_eq!(hs_metrics.comments, 2);
        assert_eq!(hs_metrics.sloc, 1);

        // HTML
        let html_code = "<!-- comment -->\n<div>Hello</div>";
        let html_metrics = count_lines(html_code, Language::Html);
        assert_eq!(html_metrics.comments, 1);
        assert_eq!(html_metrics.sloc, 1);

        // PHP
        let php_code = "<?php\n// comment\n# hash comment\n/* block */\necho 'hi';";
        let php_metrics = count_lines(php_code, Language::Php);
        assert_eq!(php_metrics.comments, 3);
        assert_eq!(php_metrics.sloc, 2);
    }

    #[test]
    fn test_symbol_extraction() {
        let rust_code = r#"
        pub struct MyEngine {
            val: usize,
        }
        pub enum Mode { Active, Inactive }
        pub trait Worker {}
        fn main() {}
        "#;
        let syms = extract_symbols(rust_code, Language::Rust);
        assert_eq!(syms.len(), 4);
        assert_eq!(syms[0].name, "MyEngine");
        assert_eq!(syms[0].kind, SymbolKind::Struct);
        assert_eq!(syms[1].name, "Mode");
        assert_eq!(syms[1].kind, SymbolKind::Enum);
        assert_eq!(syms[2].name, "Worker");
        assert_eq!(syms[2].kind, SymbolKind::Trait);
        assert_eq!(syms[3].name, "main");
        assert_eq!(syms[3].kind, SymbolKind::Function);
    }

    #[test]
    fn test_symbol_extraction_new_languages() {
        // Go
        let go_code = "type Server struct {}\ntype Handler interface {}\nfunc main() {}";
        let syms_go = extract_symbols(go_code, Language::Go);
        assert_eq!(syms_go.len(), 3);
        assert_eq!(syms_go[0].name, "Server");
        assert_eq!(syms_go[0].kind, SymbolKind::Struct);
        assert_eq!(syms_go[1].name, "Handler");
        assert_eq!(syms_go[1].kind, SymbolKind::Interface);
        assert_eq!(syms_go[2].name, "main");
        assert_eq!(syms_go[2].kind, SymbolKind::Function);

        // Haskell
        let hs_code = "data Tree = Leaf | Node\ntype Name = String\nclass Printable a";
        let syms_hs = extract_symbols(hs_code, Language::Haskell);
        assert_eq!(syms_hs.len(), 3);
        assert_eq!(syms_hs[0].name, "Tree");
        assert_eq!(syms_hs[0].kind, SymbolKind::Struct);
        assert_eq!(syms_hs[1].name, "Name");
        assert_eq!(syms_hs[1].kind, SymbolKind::Interface);
        assert_eq!(syms_hs[2].name, "Printable");
        assert_eq!(syms_hs[2].kind, SymbolKind::Trait);
    }

    #[test]
    fn test_custom_extensions() {
        use spaghetti::core::config::Config;
        let mut config = Config::default();
        config.custom_extensions.insert("proto".to_string());
        assert!(config.is_custom_ext("proto"));
        assert!(config.is_custom_ext("PROTO"));
        assert!(!config.is_custom_ext("graphql"));

        assert_eq!(Language::from_extension("php"), Some(Language::Php));
        assert_eq!(Language::from_extension("hs"), Some(Language::Haskell));
        assert_eq!(Language::from_extension("html"), Some(Language::Html));
        assert_eq!(Language::from_extension("css"), Some(Language::Css));
        assert_eq!(Language::from_extension("go"), Some(Language::Go));
        assert_eq!(Language::from_extension("cs"), Some(Language::CSharp));
        assert_eq!(Language::from_extension("proto"), None);
    }

    #[test]
    fn test_tree_color_flags_keep_the_plain_layout() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        for tree_flags in [vec![], vec!["--dep"]] {
            let run = |color_flags: &[&str]| {
                let output = Command::new(env!("CARGO_BIN_EXE_spaghetti"))
                    .arg("tree")
                    .arg(&root)
                    .args(["--loc", "--outline"])
                    .args(&tree_flags)
                    .args(color_flags)
                    .env("NO_COLOR", "1")
                    .env_remove("TERM")
                    .output()
                    .unwrap();
                assert!(output.status.success(), "{:?}", output.stderr);
                String::from_utf8(output.stdout).unwrap()
            };

            let plain = run(&[]);
            assert!(!plain.contains('\x1b'));
            assert_eq!(run(&["--no-color", "--color-distinct"]), plain);

            let colored = run(&["--color-distinct"]);
            assert!(colored.contains("\x1b[38;5;"));
            let mut chunks = colored.split("\x1b[");
            let mut stripped = chunks.next().unwrap().to_owned();
            for chunk in chunks {
                stripped.push_str(chunk.split_once('m').unwrap().1);
            }
            assert_eq!(stripped, plain);
        }
    }

    #[test]
    fn test_tree_json_options_keep_paths_and_expose_import_targets() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let run = |flags: &[&str]| {
            let output = Command::new(env!("CARGO_BIN_EXE_spaghetti"))
                .arg("tree")
                .arg(&root)
                .arg("--json")
                .args(flags)
                .output()
                .unwrap();
            assert!(output.status.success(), "{:?}", output.stderr);
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
        };

        let plain = run(&[]);
        let plain_files = plain["files"].as_array().unwrap();
        let main = plain_files
            .iter()
            .find(|row| row["rel_path"] == "main.rs")
            .unwrap();
        assert!(main["path"].as_str().unwrap().ends_with("/src/main.rs"));
        for field in ["sloc", "symbols", "imports", "in_degree", "out_degree"] {
            assert!(
                main.get(field).is_none(),
                "unexpected {field} on default tree"
            );
        }

        let sized = run(&["--loc"]);
        assert!(sized["files"][0]["sloc"].is_u64());
        assert!(sized["files"][0].get("symbols").is_none());

        let detailed = run(&["--dep", "--short", "--symbols"]);
        let files = detailed["files"].as_array().unwrap();
        assert_eq!(plain["total_files"], detailed["total_files"]);
        for path in ["core/mod.rs", "scanner/mod.rs"] {
            assert!(files.iter().any(|row| row["rel_path"] == path));
        }
        assert!(files.iter().all(|row| row.get("path").is_none()));
        let main = files
            .iter()
            .find(|row| row["rel_path"] == "main.rs")
            .unwrap();
        assert!(main.get("sloc").is_none());
        let imports = main["imports"].as_array().unwrap();
        assert!(imports.iter().any(|path| path == "mcp.rs"));
        assert_eq!(main["out_degree"].as_u64().unwrap() as usize, imports.len());
        assert!(
            imports
                .iter()
                .all(|path| files.iter().any(|file| &file["rel_path"] == path))
        );
        assert!(main["symbols"].as_array().unwrap().iter().any(|symbol| {
            symbol["name"] == "main"
                && symbol["kind"] == "fn"
                && symbol["line"].as_u64().is_some_and(|line| line > 0)
        }));
    }

    #[test]
    fn test_cycle_detection() {
        // Construct 2 synthetic nodes with A -> B and B -> A
        let node_a = FileNode {
            path: PathBuf::from("a.rs"),
            rel_path: PathBuf::from("a.rs"),
            language: Language::Rust,
            metrics: CodeMetrics::default(),
            symbols: vec![],
            imports: vec![spaghetti::core::types::ImportEdge {
                raw_specifier: "b".into(),
                resolved_path: Some(PathBuf::from("b.rs")),
                is_external: false,
                line: 1,
            }],
        };
        let node_b = FileNode {
            path: PathBuf::from("b.rs"),
            rel_path: PathBuf::from("b.rs"),
            language: Language::Rust,
            metrics: CodeMetrics::default(),
            symbols: vec![],
            imports: vec![spaghetti::core::types::ImportEdge {
                raw_specifier: "a".into(),
                resolved_path: Some(PathBuf::from("a.rs")),
                is_external: false,
                line: 1,
            }],
        };

        let graph = DependencyGraph::build(vec![node_a, node_b]);
        let detector = CycleDetector::find_cycles(&graph);
        assert!(
            !detector.cycles.is_empty(),
            "Should detect cycle between a and b"
        );
    }
}
