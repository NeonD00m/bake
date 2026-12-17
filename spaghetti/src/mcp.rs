use crate::core::config::Config;
use crate::core::types::FileNode;
use crate::graph::DependencyGraph;
use crate::render::diag::collect_diagnostics;
use crate::render::loc_rank::group_loc_by_language;
use crate::scanner::ScanResult;
use serde_json::json;
use std::cmp::Reverse;

pub struct McpApi;

pub struct TreeJsonOptions {
    pub short: bool,
    pub loc: bool,
    pub symbols: bool,
}

impl McpApi {
    pub fn tree_json(scan: &ScanResult, graph: Option<&DependencyGraph>) -> String {
        Self::tree_json_with_options(scan, graph, None)
    }

    pub fn tree_json_with_options(
        scan: &ScanResult,
        graph: Option<&DependencyGraph>,
        options: Option<TreeJsonOptions>,
    ) -> String {
        let legacy = options.is_none();
        let options = options.unwrap_or(TreeJsonOptions {
            short: false,
            loc: true,
            symbols: true,
        });
        let mut files_json = Vec::with_capacity(scan.files.len());

        for (idx, file) in scan.files.iter().enumerate() {
            let mut row = serde_json::Map::new();
            row.extend([
                (
                    "rel_path".into(),
                    json!(file.rel_path.to_string_lossy().replace('\\', "/")),
                ),
                ("language".into(), json!(file.language.name())),
            ]);
            if !options.short {
                row.insert(
                    "path".into(),
                    json!(file.path.to_string_lossy().replace('\\', "/")),
                );
            }
            if options.loc {
                row.insert("sloc".into(), json!(file.metrics.sloc));
            }
            if options.symbols {
                let symbols: Vec<_> = file
                    .symbols
                    .iter()
                    .map(|symbol| {
                        json!({
                            "name": symbol.name,
                            "kind": symbol.kind.badge(),
                            "line": symbol.line,
                        })
                    })
                    .collect();
                row.insert("symbols".into(), json!(symbols));
            }
            if let Some(graph) = graph {
                row.insert("in_degree".into(), json!(graph.in_degree(idx)));
                row.insert("out_degree".into(), json!(graph.out_degree(idx)));
                if !legacy {
                    let imports: Vec<_> = graph.adj[idx]
                        .iter()
                        .map(|&target| {
                            graph.files[target]
                                .rel_path
                                .to_string_lossy()
                                .replace('\\', "/")
                        })
                        .collect();
                    row.insert("imports".into(), json!(imports));
                }
            } else if legacy {
                row.insert("in_degree".into(), json!(0));
                row.insert("out_degree".into(), json!(0));
            }
            files_json.push(row);
        }

        json!({
            "total_files": scan.files.len(),
            "ignored_count": scan.ignored_count,
            "files": files_json,
        })
        .to_string()
    }

    pub fn diag_json(graph: &DependencyGraph, config: &Config) -> String {
        let diags = collect_diagnostics(graph, config);
        let diags_json: Vec<_> = diags
            .iter()
            .map(|d| {
                json!({
                    "tag": d.tag,
                    "message": d.message,
                    "file": d.file.to_string_lossy().replace('\\', "/"),
                    "level": match d.level {
                        crate::core::types::WarningLevel::Warning => "warning",
                        crate::core::types::WarningLevel::Error => "error",
                    }
                })
            })
            .collect();

        json!({
            "total_warnings": diags.len(),
            "warnings": diags_json,
        })
        .to_string()
    }

    pub fn loc_json(files: &[FileNode], flat: bool, limit: Option<usize>) -> String {
        let total_sloc: usize = files.iter().map(|file| file.metrics.sloc).sum();
        let file_json = |file: &FileNode| {
            json!({
                "rel_path": file.rel_path.to_string_lossy().replace('\\', "/"),
                "language": file.language.name(),
                "sloc": file.metrics.sloc,
            })
        };

        if flat {
            let mut ranked_files: Vec<_> = files.iter().collect();
            ranked_files.sort_by_key(|file| Reverse(file.metrics.sloc));
            let take_count = limit.unwrap_or(ranked_files.len());

            json!({
                "total_sloc": total_sloc,
                "files": ranked_files.into_iter().take(take_count).map(file_json).collect::<Vec<_>>(),
            })
            .to_string()
        } else {
            let groups: Vec<_> = group_loc_by_language(files)
                .into_iter()
                .map(|group| {
                    let total_files = group.files.len();
                    json!({
                        "language": group.language,
                        "total_sloc": group.total_sloc,
                        "total_files": total_files,
                        "files": group.files.into_iter().take(limit.unwrap_or(total_files))
                            .map(file_json).collect::<Vec<_>>(),
                    })
                })
                .collect();

            json!({
                "total_sloc": total_sloc,
                "groups": groups,
            })
            .to_string()
        }
    }
}
