use crate::core::*;
use std::fs;
use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::path::Path;

struct ScannedTodo {
    line_number: Option<usize>,
    text: String,
    file_path: String,
    complete: bool,
}

fn matches_scanned_task(task: &Task, comment: &str, text: &str, file: &str) -> bool {
    task.text == comment
        || (task.text == text && task.files.iter().any(|attached| attached == file))
}

fn scan_directory(dir: &Path, found: &mut Vec<ScannedTodo>, path: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let target_path = entry.path();

            // Skip common noise directories like .git, node_modules, target
            if target_path.is_dir() {
                let name = target_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                if !name.starts_with('.')
                    && name != "target"
                    && name != "node_modules"
                    && name != "vendor"
                {
                    scan_directory(&target_path, found, path);
                }
                continue;
            }

            // Scan file contents line-by-line
            if let Ok(file) = fs::File::open(&target_path) {
                let reader = BufReader::new(file);
                for result in reader.lines() {
                    let line = match result {
                        Ok(l) => l,
                        Err(e) => {
                            eprintln!("Warning: read error in '{}': {}", target_path.display(), e);
                            continue;
                        }
                    };
                    let trimmed = line.trim();

                    // Match common comment styles
                    let comment_content = if let Some(idx) = trimmed.find("// TODO:") {
                        Some(&trimmed[idx + 8..])
                    } else if let Some(idx) = trimmed.find("# TODO:") {
                        Some(&trimmed[idx + 7..])
                    } else {
                        trimmed.find("-- TODO:").map(|idx| &trimmed[idx + 8..])
                    };

                    if let Some(content) = comment_content {
                        let clean_text = content.trim();
                        if !clean_text.is_empty() {
                            found.push(ScannedTodo {
                                line_number: None,
                                text: clean_text.to_string(),
                                file_path: get_relative_to_todo(&target_path, path),
                                complete: false,
                            });
                        }
                    }
                }
            }
        }
    }
}

fn scan_path(target_path: &Path, found: &mut Vec<ScannedTodo>, path: &Path) {
    if !target_path.exists() {
        println!(
            "Warning: Path '{}' does not exist. Skipping.",
            target_path.display()
        );
        return;
    }

    if target_path.is_dir() {
        scan_directory(target_path, found, path);
    } else if target_path.is_file() {
        // Scan a single file directly
        if let Ok(file) = fs::File::open(target_path) {
            let reader = BufReader::new(file);
            for result in reader.lines() {
                let line = match result {
                    Ok(l) => l,
                    Err(e) => {
                        eprintln!("Warning: read error in '{}': {}", target_path.display(), e);
                        continue;
                    }
                };
                let trimmed = line.trim();

                let comment_content = if let Some(idx) = trimmed.find("// TODO:") {
                    Some(&trimmed[idx + 8..])
                } else if let Some(idx) = trimmed.find("# TODO:") {
                    Some(&trimmed[idx + 7..])
                } else {
                    trimmed.find("-- TODO:").map(|idx| &trimmed[idx + 8..])
                };

                if let Some(content) = comment_content {
                    let clean_text = content.trim();
                    if !clean_text.is_empty() {
                        found.push(ScannedTodo {
                            line_number: None,
                            text: clean_text.to_string(),
                            file_path: get_relative_to_todo(target_path, path),
                            complete: false,
                        });
                    }
                }
            }
        }
    }
}

pub fn scan_tasks(args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    reject_unknown_flags(&args[2..], "scan");
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let mut found_todos = Vec::new();
    let primary_path = &targets[0].path;

    if args.len() > 2 {
        // User provided specific files or directories: `todo scan src/main.rs tests/`
        if !json_mode {
            println!("Scanning specified target(s)...");
        }
        for path_str in &args[2..] {
            scan_path(Path::new(path_str), &mut found_todos, primary_path);
        }
    } else {
        // Default to current directory if no args given: `todo scan`
        if !json_mode {
            println!("Scanning current project directory...");
        }
        scan_path(Path::new("."), &mut found_todos, primary_path);
    }

    if json_mode {
        let results: Vec<crate::json_output::ScanJson> = found_todos
            .into_iter()
            .map(|item| crate::json_output::ScanJson {
                file: item.file_path,
                line: item.line_number,
                comment: item.text,
            })
            .collect();
        crate::json_output::print_json(&results);
        return;
    }

    if found_todos.is_empty() {
        println!("No TODO comments found!");
        return;
    }

    let preview = preview_tasks(primary_path);
    let mut approved: Vec<(String, Task)> = Vec::new();
    let mut ignored_files = Vec::new();

    for item in found_todos {
        if ignored_files.contains(&item.file_path) {
            continue;
        }
        let text = match item.line_number {
            Some(line) => format!("{} (line {line})", item.text),
            None => item.text.clone(),
        };
        let matches = |task: &Task| matches_scanned_task(task, &item.text, &text, &item.file_path);
        if preview
            .iter()
            .chain(approved.iter().map(|(_, task)| task))
            .any(matches)
        {
            continue;
        }

        println!("\nFound: \"{}\" in {}", item.text, item.file_path);
        print!("Add as task with attached file? (y/N/i to ignore file): ");
        Write::flush(&mut stdout()).expect("Error flushing stdout.");

        let mut input = String::new();
        stdin().read_line(&mut input).expect("Error reading input.");

        if input.trim().eq_ignore_ascii_case("y") {
            let new_task = Task {
                text,
                completed: false,
                tags: vec!["code-todo".to_string()],
                files: vec![item.file_path],
            };
            approved.push((item.text, new_task));
        } else if input.trim().eq_ignore_ascii_case("i") {
            ignored_files.push(item.file_path);
        }
    }

    let mut added_count = 0;
    if !approved.is_empty() {
        for target in targets {
            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            let original_count = tasks.len();
            let candidates = if target.path == *primary_path {
                approved.iter().collect::<Vec<_>>()
            } else {
                approved.iter().rev().collect()
            };
            for (comment, candidate) in candidates {
                if !tasks.iter().any(|task| {
                    matches_scanned_task(task, comment, &candidate.text, &candidate.files[0])
                }) {
                    tasks.push(candidate.clone());
                }
            }
            if tasks.len() > original_count {
                added_count = added_count.max(tasks.len() - original_count);
                list.save(&tasks);
            }
        }
    }
    if added_count > 0 {
        println!("\nSuccessfully imported {} new task(s)!", added_count);
    } else {
        println!("\nNo new tasks added.");
    }
}

pub fn import_tasks(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let apply = find_arg_and_remove(&mut args, "--apply", "--apply").is_some();
    reject_unknown_flags(&args[2..], "import");
    let primary_path = &targets[0].path;
    let mut found_todos = Vec::new();

    for path_str in &args[2..] {
        let p = Path::new(path_str);
        if !p.exists() {
            if json_mode {
                eprintln!("Warning: Path '{}' does not exist. Skipping.", p.display());
            } else {
                println!("Warning: Path '{}' does not exist. Skipping.", p.display());
            }
            continue;
        }

        let file = match fs::File::open(p) {
            Ok(f) => f,
            Err(e) => {
                if json_mode {
                    eprintln!("Couldn't open file: {}", e);
                } else {
                    println!("Couldn't open file: {}", e);
                }
                continue;
            }
        };
        let reader = BufReader::new(file);
        for result in reader.lines() {
            let line = match result {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("Warning: read error in '{}': {}", p.display(), e);
                    continue;
                }
            };
            let trimmed = line.trim();
            if !trimmed.starts_with("- [") {
                continue;
            }
            let complete = trimmed
                .get(3..4)
                .map(|s| s.eq_ignore_ascii_case("x"))
                .unwrap_or(false);
            let text = match trimmed.split_once("] ").map(|s| s.1.trim().to_string()) {
                Some(s) => s,
                None => {
                    if json_mode {
                        eprintln!("Warning: Malformed task line: '{}'. Skipping.", trimmed);
                    } else {
                        println!("Warning: Malformed task line: '{}'. Skipping.", trimmed);
                    }
                    continue;
                }
            };
            found_todos.push(ScannedTodo {
                line_number: None,
                text,
                file_path: get_relative_to_todo(p, primary_path),
                complete,
            });
        }
    }

    if json_mode {
        if apply && !found_todos.is_empty() {
            let list = ListWrite::lock(primary_path);
            let mut tasks = list.load();
            for item in &found_todos {
                let exists = tasks.iter().any(|t| t.text == item.text);
                if !exists {
                    tasks.push(Task {
                        text: item.text.clone(),
                        completed: item.complete,
                        tags: vec!["markdown-import".to_string()],
                        files: vec![item.file_path.clone()],
                    });
                }
            }
            list.save(&tasks);
        }
        let results: Vec<crate::json_output::ImportJson> = found_todos
            .into_iter()
            .map(|item| crate::json_output::ImportJson {
                file: item.file_path,
                text: item.text,
                completed: item.complete,
            })
            .collect();
        crate::json_output::print_json(&results);
        return;
    }

    if found_todos.is_empty() {
        println!("No check list items found!");
        return;
    }

    let preview = preview_tasks(primary_path);
    let mut tasks = preview.clone();
    let mut updated_count = 0;

    for item in found_todos {
        println!("\nFound: \"{}\"", item.text);
        if let Some(i) = tasks.iter().position(|t| t.text == item.text) {
            let t = tasks
                .get_mut(i)
                .expect("Failed to get task at index where it was found.");
            if t.completed == item.complete {
                continue;
            }
            print!(
                "Update existing task completion status to {}? (Y/n): ",
                if item.complete { CHECK_MARK } else { UNCHECKED }
            );
            Write::flush(&mut stdout()).expect("Error flushing stdout.");

            let mut input = String::new();
            stdin().read_line(&mut input).expect("Error reading input.");

            if !input.trim().eq_ignore_ascii_case("n") {
                t.completed = item.complete;
                updated_count += 1;
            }
            continue;
        }

        print!("Add as task? (Y/n): ");
        Write::flush(&mut stdout()).expect("Error flushing stdout.");

        let mut input = String::new();
        stdin().read_line(&mut input).expect("Error reading input.");

        if !input.trim().eq_ignore_ascii_case("n") {
            tasks.push(Task {
                text: item.text,
                completed: item.complete,
                tags: vec!["md-todo".to_string()],
                files: vec![item.file_path],
            });
            updated_count += 1;
        }
    }

    if updated_count > 0 {
        let changed = preview
            .iter()
            .zip(&tasks)
            .enumerate()
            .filter_map(|(i, (old, new))| (old.completed != new.completed).then_some(i))
            .collect::<Vec<_>>();
        let primary = ListWrite::lock(primary_path);
        let mut current = primary.load();
        if !selection_is_current(&preview, &current, changed.iter().copied()) {
            list_changed(primary_path);
        }
        for index in changed {
            current[index].completed = tasks[index].completed;
        }
        for task in &tasks[preview.len()..] {
            if current.iter().any(|existing| existing.text == task.text) {
                updated_count -= 1;
            } else {
                current.push(task.clone());
            }
        }
        primary.save(&current);

        // Keep the existing import behavior of copying missing preview tasks to other lists.
        for target in targets.iter().skip(1) {
            let list = ListWrite::lock(&target.path);
            let mut target_tasks = list.load();
            let original_count = target_tasks.len();
            for task in &tasks {
                if !target_tasks
                    .iter()
                    .any(|existing| existing.text == task.text)
                {
                    target_tasks.push(task.clone());
                }
            }
            if target_tasks.len() > original_count {
                list.save(&target_tasks);
            }
        }
        if updated_count > 0 {
            println!("\nSuccessfully imported {} task(s)!", updated_count);
        } else {
            println!("\nNo tasks imported.");
        }
    } else {
        println!("\nNo tasks imported.");
    }
}
