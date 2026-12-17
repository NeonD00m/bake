use super::columns::{ColumnFormatter, format_with_commas};
use crate::core::config::Config;
use crate::core::palette::{get_hash_color, language_color};
use crate::core::types::FileNode;
use crate::graph::{DependencyGraph, RootDetector};
use crossterm::style::{Color, Colored};
use std::collections::{BTreeMap, HashSet};
use std::io::{self, IsTerminal};
use std::path::Path;

#[derive(Clone, Copy)]
enum TreeColors {
    Plain,
    Language,
    Distinct,
}

impl TreeColors {
    fn from_config(config: &Config) -> Self {
        if config.no_color {
            return Self::Plain;
        }

        let terminal = io::stdout().is_terminal();
        #[cfg(windows)]
        if terminal && !crossterm::ansi_support::supports_ansi() {
            return Self::Plain;
        }

        if config.color_distinct {
            Self::Distinct
        } else if terminal && !Colored::ansi_color_disabled_memoized() {
            Self::Language
        } else {
            Self::Plain
        }
    }

    fn file_color(self, file: &FileNode) -> Option<Color> {
        match self {
            Self::Plain => None,
            Self::Language => Some(language_color(file.language.name())),
            Self::Distinct => {
                let path = file.rel_path.to_string_lossy().replace('\\', "/");
                Some(get_hash_color(&path))
            }
        }
    }
}

fn print_file_label(prefix: &str, label: &str, suffix: &str, color: Option<Color>) {
    if let Some(Color::AnsiValue(index)) = color {
        println!("{prefix}\x1b[38;5;{index}m{label}\x1b[39m{suffix}");
    } else {
        println!("{prefix}{label}{suffix}");
    }
}

fn print_file_row(
    prefix: &str,
    label: &str,
    file: &FileNode,
    show_loc: bool,
    show_symbols: bool,
    colors: TreeColors,
) {
    let branch_and_name = format!("{prefix}{label}");
    let loc = show_loc.then(|| ColumnFormatter::format_loc(file.metrics.sloc));
    let symbols = show_symbols.then(|| ColumnFormatter::format_symbols(&file.symbols));
    let line =
        ColumnFormatter::format_tree_line(&branch_and_name, 36, loc.as_deref(), symbols.as_deref());
    // Add ANSI styling after measuring the unstyled label for column padding.
    print_file_label(
        prefix,
        label,
        &line[branch_and_name.len()..],
        colors.file_color(file),
    );
}

// --- Filesystem Tree ---

enum FsTreeNode {
    Dir(BTreeMap<String, FsTreeNode>),
    File(usize), // index into files
}

pub fn render_fs_tree(
    files: &[FileNode],
    ignored_count: usize,
    show_loc: bool,
    show_symbols: bool,
    config: &Config,
) {
    if files.is_empty() {
        println!("No code files found.");
        return;
    }

    let root_name = config
        .root_dir
        .file_name()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| "project".into());

    println!("{}/", root_name);

    // Build hierarchy
    let mut root_node = BTreeMap::new();
    for (idx, file) in files.iter().enumerate() {
        insert_into_tree(&mut root_node, &file.rel_path, idx);
    }

    let mut total_sloc = 0;
    let mut total_types = 0;
    for file in files {
        total_sloc += file.metrics.sloc;
        total_types += file.symbols.len();
    }

    let colors = TreeColors::from_config(config);
    render_fs_node(&root_node, "", files, show_loc, show_symbols, colors);

    // Footer summary
    println!();
    let file_label = if files.len() == 1 {
        "code file"
    } else {
        "code files"
    };
    if show_loc || show_symbols {
        println!(
            "Total: {} {} | {} SLOC | {} types defined",
            files.len(),
            file_label,
            format_with_commas(total_sloc),
            total_types
        );
    } else {
        println!(
            "{} {} found. Ignored {} non-code/ignored files.",
            files.len(),
            file_label,
            ignored_count
        );
    }
}

fn insert_into_tree(tree: &mut BTreeMap<String, FsTreeNode>, rel_path: &Path, file_idx: usize) {
    let components: Vec<String> = rel_path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();

    if components.is_empty() {
        return;
    }

    let mut current = tree;
    for (i, comp) in components.iter().enumerate() {
        if i == components.len() - 1 {
            current.insert(comp.clone(), FsTreeNode::File(file_idx));
        } else {
            let entry = current
                .entry(comp.clone())
                .or_insert_with(|| FsTreeNode::Dir(BTreeMap::new()));
            if let FsTreeNode::Dir(sub) = entry {
                current = sub;
            } else {
                break;
            }
        }
    }
}

fn render_fs_node(
    tree: &BTreeMap<String, FsTreeNode>,
    prefix: &str,
    files: &[FileNode],
    show_loc: bool,
    show_symbols: bool,
    colors: TreeColors,
) {
    let count = tree.len();
    for (idx, (name, node)) in tree.iter().enumerate() {
        let is_last = idx + 1 == count;
        let branch = if is_last { "└── " } else { "├── " };
        let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });

        match node {
            FsTreeNode::Dir(sub) => {
                println!("{}{}{}/", prefix, branch, name);
                render_fs_node(sub, &next_prefix, files, show_loc, show_symbols, colors);
            }
            FsTreeNode::File(file_idx) => {
                print_file_row(
                    &format!("{prefix}{branch}"),
                    name,
                    &files[*file_idx],
                    show_loc,
                    show_symbols,
                    colors,
                );
            }
        }
    }
}

// --- Dependency Tree ---

pub fn render_dep_tree(
    graph: &DependencyGraph,
    show_loc: bool,
    show_symbols: bool,
    concise: bool,
    config: &Config,
) {
    if graph.files.is_empty() {
        println!("No code files found.");
        return;
    }

    let roots = RootDetector::find_roots(graph);
    let root_idx = roots[0];
    let root_file = &graph.files[root_idx];

    let root_path_str = root_file.rel_path.to_string_lossy().replace('\\', "/");
    println!("Project Dependency Map (Root: {})", root_path_str);

    let colors = TreeColors::from_config(config);
    print_file_row(
        "",
        &root_path_str,
        root_file,
        show_loc,
        show_symbols,
        colors,
    );

    let mut visited_global = HashSet::new();
    visited_global.insert(root_idx);

    let mut current_path = Vec::new();
    current_path.push(root_idx);

    render_dep_children(
        root_idx,
        "",
        graph,
        &mut visited_global,
        &mut current_path,
        show_loc,
        show_symbols,
        concise,
        colors,
    );

    // Render any disjoint root components if present
    for &extra_root in roots.iter().skip(1) {
        if !visited_global.contains(&extra_root) {
            println!();
            let extra_file = &graph.files[extra_root];
            let extra_str = extra_file.rel_path.to_string_lossy().replace('\\', "/");
            print_file_label("", &extra_str, "", colors.file_color(extra_file));
            visited_global.insert(extra_root);
            current_path.clear();
            current_path.push(extra_root);

            render_dep_children(
                extra_root,
                "",
                graph,
                &mut visited_global,
                &mut current_path,
                show_loc,
                show_symbols,
                concise,
                colors,
            );
        }
    }

    println!();
    println!(
        "Found {} root entrypoint(s), {} files in dependency graph.",
        roots.len(),
        graph.files.len()
    );
}

#[allow(clippy::too_many_arguments)]
fn render_dep_children(
    u: usize,
    prefix: &str,
    graph: &DependencyGraph,
    visited_global: &mut HashSet<usize>,
    current_path: &mut Vec<usize>,
    show_loc: bool,
    show_symbols: bool,
    concise: bool,
    colors: TreeColors,
) {
    let children = &graph.adj[u];
    let count = children.len();

    for (idx, &v) in children.iter().enumerate() {
        let is_last = idx + 1 == count;
        let branch = if is_last { "└── " } else { "├── " };
        let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });

        let child_file = &graph.files[v];
        let file_path = (if !concise {
            child_file.rel_path.to_string_lossy()
        } else {
            child_file
                .rel_path
                .file_name()
                .expect("Error getting file name")
                .to_string_lossy()
        })
        .replace('\\', "/");
        let line_prefix = format!("{prefix}{branch}");

        // Cycle check: is v currently on the active stack?
        if current_path.contains(&v) {
            print_file_label(
                &line_prefix,
                &file_path,
                " (cycle ⟲) [WARNING: -Wcycle]",
                colors.file_color(child_file),
            );
            continue;
        }

        // Dedup check: was v already expanded in a previous branch?
        if visited_global.contains(&v) {
            print_file_label(
                &line_prefix,
                &file_path,
                " (dedup ↷)",
                colors.file_color(child_file),
            );
            continue;
        }

        print_file_row(
            &line_prefix,
            &file_path,
            child_file,
            show_loc,
            show_symbols,
            colors,
        );

        visited_global.insert(v);
        current_path.push(v);

        render_dep_children(
            v,
            &next_prefix,
            graph,
            visited_global,
            current_path,
            show_loc,
            show_symbols,
            concise,
            colors,
        );

        current_path.pop();
    }
}
