use super::columns::format_with_commas;
use crate::core::config::Config;
use crate::core::types::FileNode;
use std::cmp::Reverse;
use std::collections::BTreeMap;

pub(crate) struct LanguageLocGroup<'a> {
    pub language: &'static str,
    pub total_sloc: usize,
    pub files: Vec<&'a FileNode>,
}

pub fn render_loc_rank(
    files: &[FileNode],
    flat: bool,
    outline: bool,
    limit: Option<usize>,
    _config: &Config,
) {
    if files.is_empty() {
        println!("No code files found.");
        return;
    }

    if flat {
        render_flat_loc(files, outline, limit);
    } else {
        render_grouped_loc(files, outline, limit);
    }
}

pub(crate) fn group_loc_by_language(files: &[FileNode]) -> Vec<LanguageLocGroup<'_>> {
    let mut by_lang: BTreeMap<&'static str, Vec<&FileNode>> = BTreeMap::new();
    for file in files {
        by_lang.entry(file.language.name()).or_default().push(file);
    }

    let mut groups: Vec<_> = by_lang
        .into_iter()
        .map(|(language, mut files)| {
            files.sort_by_key(|file| Reverse(file.metrics.sloc));
            LanguageLocGroup {
                language,
                total_sloc: files.iter().map(|file| file.metrics.sloc).sum(),
                files,
            }
        })
        .collect();
    groups.sort_by_key(|group| Reverse(group.total_sloc));
    groups
}

fn render_grouped_loc(files: &[FileNode], outline: bool, limit: Option<usize>) {
    let groups = group_loc_by_language(files);
    let total_sloc: usize = groups.iter().map(|group| group.total_sloc).sum();

    for group in groups {
        println!(
            "{} ({} files, {} loc)",
            group.language.to_uppercase(),
            group.files.len(),
            format_with_commas(group.total_sloc)
        );

        let take_count = limit.unwrap_or(group.files.len());
        for file in group.files.into_iter().take(take_count) {
            let path_str = file.rel_path.to_string_lossy().replace('\\', "/");
            println!(
                "    {:<35} {:>7} loc",
                path_str,
                format_with_commas(file.metrics.sloc)
            );

            if outline && !file.symbols.is_empty() {
                for sym in &file.symbols {
                    println!("        • [{:<6}] {}", sym.kind.badge(), sym.name);
                }
            }
        }
        println!();
    }

    if outline {
        let total_types: usize = files.iter().map(|file| file.symbols.len()).sum();
        println!(
            "Total: {} files | {} types defined",
            files.len(),
            total_types
        );
    } else {
        println!(
            "Total: {} code files | {} SLOC",
            files.len(),
            format_with_commas(total_sloc)
        );
    }
}

fn render_flat_loc(files: &[FileNode], outline: bool, limit: Option<usize>) {
    let mut sorted: Vec<&FileNode> = files.iter().collect();
    sorted.sort_by_key(|b| Reverse(b.metrics.sloc));

    println!("RANK   {:<35} {:<10} {:>8}", "FILE", "LANG", "SLOC");

    let count = limit.unwrap_or(sorted.len());
    for (idx, file) in sorted.into_iter().take(count).enumerate() {
        let rank = idx + 1;
        let path_str = file.rel_path.to_string_lossy().replace('\\', "/");
        println!(
            "{:>4}.   {:<35} {:<10} {:>8}",
            rank,
            path_str,
            file.language.name(),
            format_with_commas(file.metrics.sloc)
        );

        if outline && !file.symbols.is_empty() {
            for sym in &file.symbols {
                println!("           • [{:<6}] {}", sym.kind.badge(), sym.name);
            }
        }
    }
}
