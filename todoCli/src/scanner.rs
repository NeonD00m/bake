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
                if !name.starts_with('.') && name != "target" && name != "node_modules" && name != "vendor" {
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

    let mut tasks = get_tasks(primary_path);
    let mut added_count = 0;
    let mut ignored_files = Vec::new();

    for item in found_todos {
        if ignored_files.contains(&item.file_path) {
            continue;
        }
        let exists = tasks.iter().any(|t| t.text == item.text);
        if exists {
            continue;
        }

        println!("\nFound: \"{}\" in {}", item.text, item.file_path);
        print!("Add as task with attached file? (y/N/i to ignore file): ");
        Write::flush(&mut stdout()).expect("Error flushing stdout.");

        let mut input = String::new();
        stdin().read_line(&mut input).expect("Error reading input.");

        if input.trim().eq_ignore_ascii_case("y") {
            let new_task = Task {
                text: item.text
                    + item
                        .line_number
                        .map(|ln| format!(" (line {})", ln))
                        .unwrap_or_default()
                        .as_str(),
                completed: false,
                tags: vec!["code-todo".to_string()],
                files: vec![item.file_path],
            };
            tasks.push(new_task);
            added_count += 1;
        } else if input.trim().eq_ignore_ascii_case("i") {
            ignored_files.push(item.file_path);
        }
    }

    if added_count > 0 {
        for target in targets {
            if target.path == *primary_path {
                save_tasks(tasks.clone(), &target.path);
            } else {
                let mut target_tasks = get_tasks(&target.path);
                for t in tasks.iter().rev().take(added_count) {
                    target_tasks.push(Task {
                        text: t.text.clone(),
                        completed: t.completed,
                        tags: t.tags.clone(),
                        files: t.files.clone(),
                    });
                }
                save_tasks(target_tasks, &target.path);
            }
        }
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
            let mut tasks = get_tasks(primary_path);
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
            save_tasks(tasks, primary_path);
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

    let mut tasks = get_tasks(primary_path);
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
        for target in targets {
            if target.path == *primary_path {
                save_tasks(tasks.clone(), &target.path);
            } else {
                let mut target_tasks = get_tasks(&target.path);
                for t in &tasks {
                    if !target_tasks.iter().any(|existing| existing.text == t.text) {
                        target_tasks.push(Task {
                            text: t.text.clone(),
                            completed: t.completed,
                            tags: t.tags.clone(),
                            files: t.files.clone(),
                        });
                    }
                }
                save_tasks(target_tasks, &target.path);
            }
        }
        println!("\nSuccessfully imported {} task(s)!", updated_count);
    } else {
        println!("\nNo tasks imported.");
    }
}
