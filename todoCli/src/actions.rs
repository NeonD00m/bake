use crate::core::*;
use crate::output::*;
use rustyline::{DefaultEditor, error::ReadlineError};
use std::{
    io::{Write, stdin, stdout},
    path::{Path, PathBuf},
};

pub fn discover_cmd(targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    if json_mode {
        let results: Vec<crate::json_output::DiscoverJson> = targets
            .iter()
            .map(|target| {
                let tasks = get_tasks(&target.path);
                let completed = tasks.iter().filter(|t| t.completed).count();
                let incomplete = tasks.len().saturating_sub(completed);
                crate::json_output::DiscoverJson {
                    path: target.path.to_string_lossy().replace('\\', "/"),
                    display_name: target.display_name.clone(),
                    is_personal: target.is_personal,
                    total_tasks: tasks.len(),
                    incomplete_tasks: incomplete,
                    completed_tasks: completed,
                }
            })
            .collect();
        crate::json_output::print_json(&results);
        return;
    }

    println!("Discovered {} todo list(s):", targets.len());
    for (i, target) in targets.iter().enumerate() {
        let tasks = get_tasks(&target.path);
        let completed = tasks.iter().filter(|t| t.completed).count();
        let incomplete = tasks.len().saturating_sub(completed);
        let personal_tag = if target.is_personal {
            " [personal]"
        } else {
            ""
        };
        println!(
            "  [{}] {}{} ({} task{}, {} completed, {} incomplete)",
            i,
            target.display_name,
            personal_tag,
            tasks.len(),
            if tasks.len() == 1 { "" } else { "s" },
            completed,
            incomplete
        );
    }
}

pub fn new_task(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            eprintln!("Error: No todo file target available.");
            std::process::exit(1);
        }
        println!("No todo file target available.");
        return;
    }

    let verbose = find_arg_and_remove(&mut args, "-v", "--verbose").is_some();
    let raw_tags = extract_flag_values(&mut args, "-t", "--tag");
    let mut tags = Vec::new();
    for t in raw_tags {
        if !tags.contains(&t) {
            tags.push(t);
        }
    }

    let raw_files = extract_flag_values(&mut args, "-a", "--attach");
    reject_unknown_flags(&args[2..], "new");
    let valid_files: Vec<PathBuf> = raw_files
        .iter()
        .filter_map(|p| {
            let file_path = Path::new(p);
            if !file_path.exists() {
                if json_mode {
                    eprintln!("Warning: File '{}' does not exist. Skipping.", p);
                } else {
                    println!("Warning: File '{}' does not exist. Skipping.", p);
                }
                None
            } else {
                Some(file_path.to_path_buf())
            }
        })
        .collect();

    // If description provided on command line (args.len() >= 3)
    if args.len() >= 3 {
        let text = args[2..].join(" ");
        let mut created_tasks = Vec::new();
        for target in targets {
            let target_files: Vec<String> = valid_files
                .iter()
                .map(|f| get_relative_to_todo(f, &target.path))
                .collect();

            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            tasks.push(Task {
                text: text.clone(),
                completed: false,
                tags: tags.clone(),
                files: target_files.clone(),
            });
            let new_id = tasks.len() - 1;
            list.save(&tasks);

            created_tasks.push(crate::json_output::TaskJson {
                id: new_id,
                text: text.clone(),
                completed: false,
                tags: tags.clone(),
                files: target_files,
                path: if targets.len() > 1 || target.is_personal {
                    Some(target.path.to_string_lossy().replace('\\', "/"))
                } else {
                    None
                },
            });

            if !json_mode && verbose {
                if targets.len() > 1 {
                    println!("[{}] New Task Id: {}", target.display_name, new_id);
                } else {
                    println!("New Task Id: {}", new_id);
                }
            }
        }

        if json_mode {
            if created_tasks.len() == 1 {
                crate::json_output::print_json(&created_tasks[0]);
            } else {
                crate::json_output::print_json(&created_tasks);
            }
        }
        return;
    }

    // Otherwise check for piped input
    let pipe = get_piped();
    if let Some(buffer) = pipe {
        let mut count = 0;
        let mut lines = Vec::new();
        for line in buffer.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
                count += 1;
            }
        }
        if count == 0 {
            if json_mode {
                eprintln!("Error: No task description provided in pipe.");
                std::process::exit(1);
            }
            println!(
                "No task description provided.\nTry '{} help new' for more details.",
                CMD_NAME
            );
            return;
        }

        let mut created_tasks = Vec::new();
        for target in targets {
            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            for line in &lines {
                tasks.push(Task {
                    text: line.clone(),
                    completed: false,
                    tags: tags.clone(),
                    files: Vec::new(),
                });
                let new_id = tasks.len() - 1;
                created_tasks.push(crate::json_output::TaskJson {
                    id: new_id,
                    text: line.clone(),
                    completed: false,
                    tags: tags.clone(),
                    files: Vec::new(),
                    path: if targets.len() > 1 || target.is_personal {
                        Some(target.path.to_string_lossy().replace('\\', "/"))
                    } else {
                        None
                    },
                });
            }
            list.save(&tasks);
        }

        if json_mode {
            crate::json_output::print_json(&created_tasks);
            return;
        }

        if targets.len() > 1 {
            println!(
                "Added {} new task(s) from piped input across {} todo files.",
                count,
                targets.len()
            );
        } else {
            println!("Added {} new task(s) from piped input.", count);
        }
        return;
    }

    if json_mode {
        eprintln!("Error: No task description provided.");
        std::process::exit(1);
    }
    println!(
        "No task description provided.\nTry '{} help new' for more details.",
        CMD_NAME
    );
}

pub fn add_tags(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let verbose = find_arg_and_remove(&mut args, "-v", "--verbose").is_some();
    let has_query = find_arg_and_remove(&mut args, "-q", "--query").is_some();

    if has_query {
        let query = config_query(&mut args);
        reject_unknown_flags(&args[2..], "add");
        if args.len() < 3 {
            if json_mode {
                eprintln!("Error: No tags provided to add.");
                std::process::exit(1);
            }
            println!(
                "No tags provided to add.\nTry '{} help add' for more details.",
                CMD_NAME
            );
            return;
        }
        let mut tags_to_add = Vec::new();
        for tag in &args[2..] {
            if !tag.starts_with('-') && !tags_to_add.contains(tag) {
                tags_to_add.push(tag.clone());
            }
        }

        let mut total_affected = 0;
        let mut mutated = Vec::new();
        for target in targets {
            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            let matching_indices: Vec<usize> =
                query_tasks(tasks.clone(), query.clone(), Vec::new())
                    .into_iter()
                    .map(|(idx, _)| idx)
                    .collect();

            if matching_indices.is_empty() {
                continue;
            }

            let mut target_added_count = 0;
            let path_str = target.path.to_string_lossy().replace('\\', "/");
            for idx in matching_indices {
                if let Some(task) = tasks.get_mut(idx) {
                    for tag in &tags_to_add {
                        if !task.tags.contains(tag) {
                            task.tags.push(tag.clone());
                            target_added_count += 1;
                        }
                    }
                    total_affected += 1;
                    mutated.push(crate::json_output::TaskJson {
                        id: idx,
                        text: task.text.clone(),
                        completed: task.completed,
                        tags: task.tags.clone(),
                        files: task.files.clone(),
                        path: Some(path_str.clone()),
                    });
                }
            }
            list.save(&tasks);
            if !json_mode && verbose {
                println!(
                    "[{}] Added {} unique tag(s) across matching task(s).",
                    target.display_name, target_added_count
                );
            }
        }
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: "add_tags".to_string(),
                count: total_affected,
                tasks: mutated,
            });
            return;
        }
        println!("Added tag(s) to {} task(s).", total_affected);
        return;
    }

    // Operating by task index
    reject_unknown_flags(&args[2..], "add");
    if targets.len() > 1 {
        eprintln!(
            "Error: Cannot use task indices across multiple todo files. Use a single file with --path or use --query instead."
        );
        return;
    }

    if args.len() < 3 {
        if json_mode {
            eprintln!("Error: No task number provided.");
            std::process::exit(1);
        }
        println!(
            "No task number provided.\nTry '{} help add' for more details.",
            CMD_NAME
        );
        return;
    }
    let task_number: usize = match args[2].parse() {
        Ok(num) => num,
        Err(_) => {
            if json_mode {
                eprintln!("Error: Invalid task index: {}", args[2]);
                std::process::exit(1);
            }
            println!("Invalid task index: {}", args[2]);
            return;
        }
    };
    let path = &targets[0].path;
    let list = ListWrite::lock(path);
    let mut tasks = list.load();

    let task = match tasks.get_mut(task_number) {
        Some(t) => t,
        None => {
            if json_mode {
                eprintln!("Error: Task #{} not found.", task_number);
                std::process::exit(1);
            }
            println!("Task #{} not found.", task_number);
            return;
        }
    };

    let mut count = 0;
    for i in 3..args.len() {
        if let Some(tag) = args.get(i)
            && !tag.starts_with('-')
            && !task.tags.contains(tag)
        {
            task.tags.push(tag.to_string());
            count += 1;
        }
    }

    let task_json = crate::json_output::TaskJson {
        id: task_number,
        text: task.text.clone(),
        completed: task.completed,
        tags: task.tags.clone(),
        files: task.files.clone(),
        path: Some(path.to_string_lossy().replace('\\', "/")),
    };

    list.save(&tasks);
    if json_mode {
        crate::json_output::print_json(&crate::json_output::MutationJson {
            action: "add_tags".to_string(),
            count: if count > 0 { 1 } else { 0 },
            tasks: vec![task_json],
        });
        return;
    }
    if verbose {
        println!("Added {} unique tag(s) to task #{}.", count, task_number);
    }
}

pub fn remove_tags(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let has_query = find_arg_and_remove(&mut args, "-q", "--query").is_some();
    if has_query {
        let query = config_query(&mut args);
        reject_unknown_flags(&args[2..], "remove");
        if args.len() < 3 {
            if json_mode {
                eprintln!("Error: No tags provided to remove.");
                std::process::exit(1);
            }
            println!(
                "No tags provided to remove.\nTry '{} help remove' for more details.",
                CMD_NAME
            );
            return;
        }
        let tags_to_remove: Vec<String> = args[2..]
            .iter()
            .filter(|t| !t.starts_with('-'))
            .cloned()
            .collect();

        let mut total_affected = 0;
        let mut mutated = Vec::new();
        for target in targets {
            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            let matching_indices: Vec<usize> =
                query_tasks(tasks.clone(), query.clone(), Vec::new())
                    .into_iter()
                    .map(|(idx, _)| idx)
                    .collect();

            if matching_indices.is_empty() {
                continue;
            }

            let path_str = target.path.to_string_lossy().replace('\\', "/");
            for idx in matching_indices {
                if let Some(task) = tasks.get_mut(idx) {
                    let before_len = task.tags.len();
                    task.tags.retain(|t| !tags_to_remove.contains(t));
                    if task.tags.len() != before_len {
                        total_affected += 1;
                        mutated.push(crate::json_output::TaskJson {
                            id: idx,
                            text: task.text.clone(),
                            completed: task.completed,
                            tags: task.tags.clone(),
                            files: task.files.clone(),
                            path: Some(path_str.clone()),
                        });
                    }
                }
            }
            list.save(&tasks);
        }
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: "remove_tags".to_string(),
                count: total_affected,
                tasks: mutated,
            });
            return;
        }
        println!("Removed tag(s) from {} task(s).", total_affected);
        return;
    }

    // Operating by task index
    reject_unknown_flags(&args[2..], "remove");
    if targets.len() > 1 {
        eprintln!(
            "Error: Cannot use task indices across multiple todo files. Use a single file with --path or use --query instead."
        );
        return;
    }

    if args.len() < 3 {
        if json_mode {
            eprintln!("Error: No task number provided.");
            std::process::exit(1);
        }
        println!(
            "No task number provided.\nTry '{} help remove' for more details.",
            CMD_NAME
        );
        return;
    }
    let task_number: usize = match args[2].parse() {
        Ok(num) => num,
        Err(_) => {
            if json_mode {
                eprintln!("Error: Invalid task index: {}", args[2]);
                std::process::exit(1);
            }
            println!("Invalid task index: {}", args[2]);
            return;
        }
    };
    let path = &targets[0].path;
    let list = ListWrite::lock(path);
    let mut tasks = list.load();

    let task = match tasks.get_mut(task_number) {
        Some(t) => t,
        None => {
            if json_mode {
                eprintln!("Error: Task #{} not found.", task_number);
                std::process::exit(1);
            }
            println!("Task #{} not found.", task_number);
            return;
        }
    };

    let before_len = task.tags.len();
    let tags = &mut task.tags;
    for i in 3..args.len() {
        let tag = match args.get(i) {
            Some(val) => val,
            None => continue,
        };
        tags.retain(|t| t != tag);
    }
    let changed = task.tags.len() != before_len;

    let task_json = crate::json_output::TaskJson {
        id: task_number,
        text: task.text.clone(),
        completed: task.completed,
        tags: task.tags.clone(),
        files: task.files.clone(),
        path: Some(path.to_string_lossy().replace('\\', "/")),
    };

    list.save(&tasks);
    if json_mode {
        crate::json_output::print_json(&crate::json_output::MutationJson {
            action: "remove_tags".to_string(),
            count: if changed { 1 } else { 0 },
            tasks: vec![task_json],
        });
    }
}

pub fn edit_task(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            eprintln!("Error: No todo files found.");
            std::process::exit(1);
        }
        println!("No todo files found.");
        return;
    }

    if targets.len() > 1 {
        eprintln!(
            "Error: Cannot edit tasks across multiple todo files. Specify a single file with --path."
        );
        return;
    }

    let overwrite = find_arg_and_remove(&mut args, "-o", "--overwrite").is_some();
    let rewrite = find_arg_and_remove(&mut args, "-r", "--rewrite").is_some();
    reject_unknown_flags(&args[2..], "edit");

    let path = &targets[0].path;
    let pipe = get_piped();
    if args.len() < 3 && pipe.is_none() {
        if json_mode {
            eprintln!("Error: No task number provided.");
            std::process::exit(1);
        }
        println!(
            "No task number provided.\nTry '{} help edit' for more details.",
            CMD_NAME
        );
        return;
    }
    let task_number: usize = match args.get(2).and_then(|s| s.parse().ok()) {
        Some(num) => num,
        None => {
            if json_mode {
                eprintln!("Error: Invalid task index.");
                std::process::exit(1);
            }
            panic!("Invalid task index.");
        }
    };
    let direct = pipe.is_some() || overwrite;
    let list = direct.then(|| ListWrite::lock(path));
    let mut tasks = match &list {
        Some(list) => list.load(),
        None => preview_tasks(path),
    };
    let task = match tasks.get_mut(task_number) {
        Some(t) => t,
        None => {
            if json_mode {
                eprintln!("Error: Task #{} not found.", task_number);
                std::process::exit(1);
            }
            println!("Task #{} not found.", task_number);
            return;
        }
    };

    if let Some(list) = list {
        task.text = if let Some(buffer) = pipe {
            let new_text = buffer.lines().next().unwrap_or_default().trim();
            if new_text.is_empty() {
                if json_mode {
                    eprintln!("Error: Piped input is empty.");
                    std::process::exit(1);
                }
                println!("Piped input is empty. Task not edited.");
                return;
            }
            new_text.to_string()
        } else {
            if args.len() < 4 {
                if json_mode {
                    eprintln!("Error: No task description provided.");
                    std::process::exit(1);
                }
                println!(
                    "No task description provided.\nTry '{} help edit' for more details.",
                    CMD_NAME
                );
                return;
            }
            args[3..]
                .iter()
                .filter(|s| !s.starts_with('-'))
                .cloned()
                .collect::<Vec<String>>()
                .join(" ")
        };
        let task_json = crate::json_output::TaskJson {
            id: task_number,
            text: task.text.clone(),
            completed: task.completed,
            tags: task.tags.clone(),
            files: task.files.clone(),
            path: Some(path.to_string_lossy().replace('\\', "/")),
        };
        list.save(&tasks);
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: "edit".to_string(),
                count: 1,
                tasks: vec![task_json],
            });
        }
        return;
    }

    if json_mode {
        eprintln!(
            "Error: Interactive editing not supported in --json mode. Use -o/--overwrite or piped input."
        );
        std::process::exit(1);
    }

    // get input
    let mut rl = match DefaultEditor::new() {
        Err(e) => {
            eprintln!("Failed to load history: {}", e);
            return;
        }
        Ok(r) => r,
    };

    match rl.readline_with_initial("> ", (if rewrite { "" } else { task.text.as_str() }, "")) {
        Ok(line) => {
            if let Err(e) = rl.add_history_entry(line.as_str()) {
                eprintln!("Failed to add history entry: {}", e);
            }
            let list = ListWrite::lock(path);
            let mut current = list.load();
            if !selection_is_current(&tasks, &current, [task_number]) {
                list_changed(path);
            }
            current[task_number].text = line;
            list.save(&current);
        }
        Err(ReadlineError::Eof) => {
            println!("Input ended unexpectedly. Task not edited.");
        }
        Err(ReadlineError::Interrupted) => {
            println!("Input interrupted. Task not edited.");
        }
        Err(err) => {
            println!("Error reading input: {:?}", err);
        }
    };
}

pub fn attach_files(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let verbose = find_arg_and_remove(&mut args, "-v", "--verbose").is_some();
    let has_query = find_arg_and_remove(&mut args, "-q", "--query").is_some();

    if has_query {
        let query = config_query(&mut args);
        reject_unknown_flags(&args[2..], "attach");
        let file_args: Vec<String> = args[2..]
            .iter()
            .filter(|a| !a.starts_with('-'))
            .cloned()
            .collect();
        if file_args.is_empty() {
            if json_mode {
                eprintln!("Error: No files provided to attach.");
                std::process::exit(1);
            }
            println!(
                "No files provided to attach.\nTry '{} help attach' for more details.",
                CMD_NAME
            );
            return;
        }

        let mut total_attached = 0;
        let mut mutated = Vec::new();
        for target in targets {
            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            let matching_indices: Vec<usize> =
                query_tasks(tasks.clone(), query.clone(), Vec::new())
                    .into_iter()
                    .map(|(idx, _)| idx)
                    .collect();

            if matching_indices.is_empty() {
                continue;
            }

            let mut target_attached = 0;
            let path_str = target.path.to_string_lossy().replace('\\', "/");
            for idx in matching_indices {
                if let Some(task) = tasks.get_mut(idx) {
                    let mut changed = false;
                    for path_str in &file_args {
                        let file_path = Path::new(path_str);
                        if !file_path.exists() {
                            if json_mode {
                                eprintln!("Warning: File '{}' does not exist. Skipping.", path_str);
                            } else {
                                println!("Warning: File '{}' does not exist. Skipping.", path_str);
                            }
                            continue;
                        }
                        let safe_path = get_relative_to_todo(file_path, &target.path);
                        if attached_file_index(&task.files, &safe_path, &target.path).is_none() {
                            task.files.push(safe_path);
                            target_attached += 1;
                            changed = true;
                        }
                    }
                    if changed {
                        mutated.push(crate::json_output::TaskJson {
                            id: idx,
                            text: task.text.clone(),
                            completed: task.completed,
                            tags: task.tags.clone(),
                            files: task.files.clone(),
                            path: Some(path_str.clone()),
                        });
                    }
                }
            }
            list.save(&tasks);
            total_attached += target_attached;
            if !json_mode && verbose {
                println!(
                    "[{}] Attached {} file(s) across matching task(s).",
                    target.display_name, target_attached
                );
            }
        }
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: "attach_files".to_string(),
                count: total_attached,
                tasks: mutated,
            });
            return;
        }
        println!("Attached {} file(s) in total.", total_attached);
        return;
    }

    reject_unknown_flags(&args[2..], "attach");
    if targets.len() > 1 {
        eprintln!(
            "Error: Cannot use task indices across multiple todo files. Use a single file with --path or use --query instead."
        );
        return;
    }

    if args.len() < 4 {
        if json_mode {
            eprintln!("Error: No task number provided.");
            std::process::exit(1);
        }
        println!(
            "No task number provided.\nTry '{} help attach' for more details.",
            CMD_NAME
        );
        return;
    }
    let task_number: usize = match args[2].parse() {
        Ok(num) => num,
        Err(_) => {
            if json_mode {
                eprintln!("Error: Invalid task index: {}", args[2]);
                std::process::exit(1);
            }
            println!("Invalid task index: {}", args[2]);
            return;
        }
    };
    let path = &targets[0].path;
    let list = ListWrite::lock(path);
    let mut tasks = list.load();
    let task = match tasks.get_mut(task_number) {
        Some(t) => t,
        None => {
            if json_mode {
                eprintln!("Error: Task #{} not found.", task_number);
                std::process::exit(1);
            }
            println!("Task #{} not found.", task_number);
            return;
        }
    };

    let mut count = 0;
    for path_str in &args[3..] {
        let file_path = Path::new(path_str);
        if !file_path.exists() {
            if json_mode {
                eprintln!("Warning: File '{}' does not exist. Skipping.", path_str);
            } else {
                println!("Warning: File '{}' does not exist. Skipping.", path_str);
            }
            continue;
        }

        let safe_path = get_relative_to_todo(file_path, path);
        if attached_file_index(&task.files, &safe_path, path).is_none() {
            task.files.push(safe_path);
            count += 1;
        }
    }
    let len = task.files.len();
    let task_json = crate::json_output::TaskJson {
        id: task_number,
        text: task.text.clone(),
        completed: task.completed,
        tags: task.tags.clone(),
        files: task.files.clone(),
        path: Some(path.to_string_lossy().replace('\\', "/")),
    };
    list.save(&tasks);
    if json_mode {
        crate::json_output::print_json(&crate::json_output::MutationJson {
            action: "attach_files".to_string(),
            count: if count > 0 { 1 } else { 0 },
            tasks: vec![task_json],
        });
        return;
    }
    if verbose {
        println!(
            "Attached {} file(s) to task #{} ({} total files attached).",
            count, task_number, len
        );
    }
}

pub fn detach_files(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let verbose = find_arg_and_remove(&mut args, "-v", "--verbose").is_some();
    let has_query = find_arg_and_remove(&mut args, "-q", "--query").is_some();

    if has_query {
        let query = config_query(&mut args);
        reject_unknown_flags(&args[2..], "detach");
        let file_args: Vec<String> = args[2..]
            .iter()
            .filter(|a| !a.starts_with('-'))
            .cloned()
            .collect();
        if file_args.is_empty() {
            if json_mode {
                eprintln!("Error: No files provided to detach.");
                std::process::exit(1);
            }
            println!(
                "No files provided to detach.\nTry '{} help detach' for more details.",
                CMD_NAME
            );
            return;
        }

        let mut total_detached = 0;
        let mut mutated = Vec::new();
        for target in targets {
            let list = ListWrite::lock(&target.path);
            let mut tasks = list.load();
            let matching_indices: Vec<usize> =
                query_tasks(tasks.clone(), query.clone(), Vec::new())
                    .into_iter()
                    .map(|(idx, _)| idx)
                    .collect();

            if matching_indices.is_empty() {
                continue;
            }

            let mut target_detached = 0;
            let path_str = target.path.to_string_lossy().replace('\\', "/");
            for idx in matching_indices {
                if let Some(task) = tasks.get_mut(idx) {
                    let mut changed = false;
                    for path_str in &file_args {
                        let file_path = Path::new(path_str);
                        let safe_path = get_relative_to_todo(file_path, &target.path);
                        if let Some(pos) =
                            attached_file_index(&task.files, &safe_path, &target.path)
                        {
                            task.files.remove(pos);
                            target_detached += 1;
                            changed = true;
                        }
                    }
                    if changed {
                        mutated.push(crate::json_output::TaskJson {
                            id: idx,
                            text: task.text.clone(),
                            completed: task.completed,
                            tags: task.tags.clone(),
                            files: task.files.clone(),
                            path: Some(path_str.clone()),
                        });
                    }
                }
            }
            list.save(&tasks);
            total_detached += target_detached;
            if !json_mode && verbose {
                println!(
                    "[{}] Detached {} file(s) across matching task(s).",
                    target.display_name, target_detached
                );
            }
        }
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: "detach_files".to_string(),
                count: total_detached,
                tasks: mutated,
            });
            return;
        }
        println!("Detached {} file(s) in total.", total_detached);
        return;
    }

    reject_unknown_flags(&args[2..], "detach");
    if targets.len() > 1 {
        eprintln!(
            "Error: Cannot use task indices across multiple todo files. Use a single file with --path or use --query instead."
        );
        return;
    }

    if args.len() < 4 {
        if json_mode {
            eprintln!("Error: No task number provided.");
            std::process::exit(1);
        }
        println!(
            "No task number provided.\nTry '{} help detach' for more details.",
            CMD_NAME
        );
        return;
    }
    let task_number: usize = match args[2].parse() {
        Ok(num) => num,
        Err(_) => {
            if json_mode {
                eprintln!("Error: Invalid task index: {}", args[2]);
                std::process::exit(1);
            }
            println!("Invalid task index: {}", args[2]);
            return;
        }
    };
    let path = &targets[0].path;
    let list = ListWrite::lock(path);
    let mut tasks = list.load();
    let task = match tasks.get_mut(task_number) {
        Some(t) => t,
        None => {
            if json_mode {
                eprintln!("Error: Task #{} not found.", task_number);
                std::process::exit(1);
            }
            println!("Task #{} not found.", task_number);
            return;
        }
    };

    let mut count = 0;
    for path_str in &args[3..] {
        let file_path = Path::new(path_str);
        if !file_path.exists() {
            if json_mode {
                eprintln!("Warning: File '{}' does not exist. Skipping.", path_str);
            } else {
                println!("Warning: File '{}' does not exist. Skipping.", path_str);
            }
            continue;
        }

        let safe_path = get_relative_to_todo(file_path, path);
        if let Some(i) = attached_file_index(&task.files, &safe_path, path) {
            task.files.remove(i);
            count += 1;
        }
    }

    let len = task.files.len();
    let task_json = crate::json_output::TaskJson {
        id: task_number,
        text: task.text.clone(),
        completed: task.completed,
        tags: task.tags.clone(),
        files: task.files.clone(),
        path: Some(path.to_string_lossy().replace('\\', "/")),
    };
    list.save(&tasks);
    if json_mode {
        crate::json_output::print_json(&crate::json_output::MutationJson {
            action: "detach_files".to_string(),
            count: if count > 0 { 1 } else { 0 },
            tasks: vec![task_json],
        });
        return;
    }
    if verbose {
        println!(
            "Detached {} file(s) to task #{} ({} total files attached).",
            count, task_number, len
        );
    }
}

pub fn complete_task(mut args: Vec<String>, targets: &[TodoTarget], mark: bool, json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    let cmd_name = if mark { "complete" } else { "undo" };
    if args.len() < 3 {
        if json_mode {
            eprintln!("Error: No task number provided.");
            std::process::exit(1);
        }
        println!(
            "No task number provided.\nTry '{} help {}' for more details.",
            CMD_NAME, cmd_name
        );
        return;
    }
    args.remove(0); // remove command name
    args.remove(0); // remove subcommand name

    let has_query = find_arg_and_remove(&mut args, "-q", "--query").is_some();
    let query = if has_query {
        config_query(&mut args)
    } else {
        QueryConfig::DEFAULT
    };
    reject_unknown_flags(&args, cmd_name);

    let loose_indices: Vec<usize> = args
        .iter()
        .filter(|arg| !arg.starts_with('-'))
        .filter_map(|arg| match arg.parse::<usize>() {
            Ok(num) => Some(num),
            Err(e) => {
                if json_mode {
                    eprintln!("Arg '{}' could not be parsed into task number: {}", arg, e);
                } else {
                    println!("Arg '{}' could not be parsed into task number: {}", arg, e);
                }
                None
            }
        })
        .collect();

    if targets.len() > 1 && !loose_indices.is_empty() {
        eprintln!(
            "Error: Cannot use task indices across multiple todo files. Use a single file with --path or use --query instead."
        );
        return;
    }

    if targets.len() == 1 {
        let path = &targets[0].path;
        let list = ListWrite::lock(path);
        let mut tasks = list.load();
        let mut to_mark: Vec<usize> = Vec::new();

        if has_query {
            let queried = query_tasks(tasks.clone(), query, Vec::new());
            to_mark.extend(queried.iter().map(|(idx, _)| *idx));
            if !json_mode {
                println!("Appending {} queried tasks to mark.", queried.len());
            }
        }
        to_mark.extend(loose_indices);

        let mut count = 0;
        let mut mutated = Vec::new();
        let path_str = path.to_string_lossy().replace('\\', "/");
        for task_number in to_mark {
            if let Some(task) = tasks.get_mut(task_number) {
                task.completed = mark;
                count += 1;
                mutated.push(crate::json_output::TaskJson {
                    id: task_number,
                    text: task.text.clone(),
                    completed: task.completed,
                    tags: task.tags.clone(),
                    files: task.files.clone(),
                    path: Some(path_str.clone()),
                });
            } else if json_mode {
                eprintln!("Task #{} not found.", task_number);
            } else {
                println!("Task #{} not found.", task_number);
            }
        }
        list.save(&tasks);
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: if mark { "complete" } else { "undo" }.to_string(),
                count,
                tasks: mutated,
            });
            return;
        }
        println!(
            "Marked {} task(s) {}.",
            count,
            if mark { "complete" } else { "incomplete" }
        );
        return;
    }

    // Multiple targets with query
    if !has_query || query.is_empty() {
        if json_mode {
            eprintln!("Error: No query provided across multiple todo files.");
            std::process::exit(1);
        }
        println!(
            "No query provided across multiple todo files.\nTry '{} help complete' for more details.",
            CMD_NAME
        );
        return;
    }

    let mut total_count = 0;
    let mut mutated = Vec::new();
    for target in targets {
        let list = ListWrite::lock(&target.path);
        let mut tasks = list.load();
        let queried = query_tasks(tasks.clone(), query.clone(), Vec::new());
        if queried.is_empty() {
            continue;
        }

        let mut count = 0;
        let path_str = target.path.to_string_lossy().replace('\\', "/");
        for (idx, _) in queried {
            if let Some(task) = tasks.get_mut(idx) {
                task.completed = mark;
                count += 1;
                mutated.push(crate::json_output::TaskJson {
                    id: idx,
                    text: task.text.clone(),
                    completed: task.completed,
                    tags: task.tags.clone(),
                    files: task.files.clone(),
                    path: Some(path_str.clone()),
                });
            }
        }
        list.save(&tasks);
        if !json_mode {
            println!(
                "[{}] Marked {} task(s) {}.",
                target.display_name,
                count,
                if mark { "complete" } else { "incomplete" }
            );
        }
        total_count += count;
    }
    if json_mode {
        crate::json_output::print_json(&crate::json_output::MutationJson {
            action: if mark { "complete" } else { "undo" }.to_string(),
            count: total_count,
            tasks: mutated,
        });
        return;
    }
    println!(
        "Marked {} task(s) {} across {} todo file(s).",
        total_count,
        if mark { "complete" } else { "incomplete" },
        targets.len()
    );
}

pub fn delete_task(mut args: Vec<String>, targets: &[TodoTarget], json_mode: bool) {
    if targets.is_empty() {
        if json_mode {
            println!("[]");
        } else {
            println!("No todo files found.");
        }
        return;
    }

    if args.len() < 3 {
        if json_mode {
            eprintln!("Error: No task number or query provided.");
            std::process::exit(1);
        }
        println!(
            "No task number or query provided.\nTry '{} help delete' for more details.",
            CMD_NAME
        );
        return;
    }
    args.remove(0); // remove command name
    args.remove(0); // remove subcommand name

    let has_query = find_arg_and_remove(&mut args, "-q", "--query").is_some();
    let query = if has_query {
        config_query(&mut args)
    } else {
        QueryConfig::DEFAULT
    };
    reject_unknown_flags(&args, "delete");

    let loose_indices: Vec<usize> = args
        .iter()
        .filter(|arg| !arg.starts_with('-'))
        .filter_map(|arg| match arg.parse::<usize>() {
            Ok(num) => Some(num),
            Err(e) => {
                if json_mode {
                    eprintln!("Arg '{}' could not be parsed into task number: {}", arg, e);
                } else {
                    println!("Arg '{}' could not be parsed into task number: {}", arg, e);
                }
                None
            }
        })
        .collect();

    if targets.len() > 1 && !loose_indices.is_empty() {
        eprintln!(
            "Error: Cannot use task indices across multiple todo files. Use a single file with --path or use --query instead."
        );
        return;
    }

    if targets.len() == 1 {
        let path = &targets[0].path;
        let confirm = has_query && !json_mode && get_piped().is_none();
        let preview = confirm.then(|| {
            let tasks = preview_tasks(path);
            let queried = query_tasks(tasks.clone(), query.clone(), Vec::new());
            (tasks, queried)
        });
        let mut to_delete: Vec<usize> = Vec::new();

        if let Some((_, queried)) = &preview {
            loop {
                print!(
                    "Are you sure you want to delete {} queried tasks? (y/N/i to inspect): ",
                    queried.len()
                );
                Write::flush(&mut stdout()).expect("Error flushing stdout.");

                let mut input = String::new();
                stdin().read_line(&mut input).expect("Error reading input.");

                if input.trim().eq_ignore_ascii_case("y") {
                    break;
                } else if input.trim().eq_ignore_ascii_case("i") {
                    println!();
                    for (original_index, task) in queried {
                        println!(
                            "{}",
                            format_task(*original_index, task, &DisplayConfig::DEFAULT)
                        );
                    }
                    println!();
                } else {
                    println!("Deletion cancelled.");
                    return;
                }
            }
        }

        let list = ListWrite::lock(path);
        let mut tasks = list.load();
        if has_query {
            let queried = query_tasks(tasks.clone(), query, Vec::new());
            to_delete.extend(queried.iter().map(|(idx, _)| *idx));
            if let Some((before, matches)) = &preview {
                let selected = to_delete.iter().chain(&loose_indices).copied();
                if queried != *matches || !selection_is_current(before, &tasks, selected) {
                    list_changed(path);
                }
            } else if !json_mode {
                println!("Appending {} queried tasks to delete.", queried.len());
            }
        }

        to_delete.extend(loose_indices);
        to_delete.sort_by(|a, b| b.cmp(a));
        to_delete.dedup();

        let mut count = 0;
        let mut deleted = Vec::new();
        let path_str = path.to_string_lossy().replace('\\', "/");
        for task_number in to_delete {
            if task_number < tasks.len() {
                let removed = tasks.remove(task_number);
                deleted.push(crate::json_output::TaskJson {
                    id: task_number,
                    text: removed.text,
                    completed: removed.completed,
                    tags: removed.tags,
                    files: removed.files,
                    path: Some(path_str.clone()),
                });
                count += 1;
            } else if json_mode {
                eprintln!("Task #{} not found.", task_number);
            } else {
                println!("Task #{} not found.", task_number);
            }
        }
        list.save(&tasks);
        if json_mode {
            crate::json_output::print_json(&crate::json_output::MutationJson {
                action: "delete".to_string(),
                count,
                tasks: deleted,
            });
            return;
        }
        println!("Deleted {} task(s).", count);
        return;
    }

    // Multiple targets with query
    if !has_query || query.is_empty() {
        if json_mode {
            eprintln!("Error: No query provided across multiple todo files.");
            std::process::exit(1);
        }
        println!(
            "No query provided across multiple todo files.\nTry '{} help delete' for more details.",
            CMD_NAME
        );
        return;
    }

    let confirm = !json_mode && get_piped().is_none();
    let mut target_matches = Vec::new();
    if confirm {
        for target in targets {
            let tasks = preview_tasks(&target.path);
            let queried = query_tasks(tasks.clone(), query.clone(), Vec::new());
            if !queried.is_empty() {
                target_matches.push((target, tasks, queried));
            }
        }
        let total_matches: usize = target_matches
            .iter()
            .map(|(_, _, matched)| matched.len())
            .sum();
        if total_matches == 0 {
            println!("No matching tasks found across todo files.");
            return;
        }

        loop {
            print!(
                "Are you sure you want to delete {} queried task(s) across {} todo file(s)? (y/N/i to inspect): ",
                total_matches,
                target_matches.len()
            );
            Write::flush(&mut stdout()).expect("Error flushing stdout.");

            let mut input = String::new();
            stdin().read_line(&mut input).expect("Error reading input.");

            if input.trim().eq_ignore_ascii_case("y") {
                break;
            } else if input.trim().eq_ignore_ascii_case("i") {
                println!();
                for (target, _, queried) in &target_matches {
                    println!(
                        "=== [{}] ({}) ===",
                        target.display_name,
                        target.path.display()
                    );
                    for (idx, task) in queried {
                        println!("{}", format_task(*idx, task, &DisplayConfig::DEFAULT));
                    }
                    println!();
                }
            } else {
                println!("Deletion cancelled.");
                return;
            }
        }
    }

    let mut deleted = Vec::new();
    for target in targets {
        let preview = target_matches
            .iter()
            .find(|(candidate, _, _)| *candidate == target);
        if confirm && preview.is_none() {
            continue;
        }
        let list = ListWrite::lock(&target.path);
        let mut tasks = list.load();
        let queried = query_tasks(tasks.clone(), query.clone(), Vec::new());
        if let Some((_, before, matches)) = preview {
            let selected = queried.iter().map(|(idx, _)| *idx);
            if queried != *matches || !selection_is_current(before, &tasks, selected) {
                list_changed(&target.path);
            }
        }
        if queried.is_empty() {
            continue;
        }

        let path_str = target.path.to_string_lossy().replace('\\', "/");
        for (idx, _) in queried.into_iter().rev() {
            let removed = tasks.remove(idx);
            deleted.push(crate::json_output::TaskJson {
                id: idx,
                text: removed.text,
                completed: removed.completed,
                tags: removed.tags,
                files: removed.files,
                path: Some(path_str.clone()),
            });
        }
        list.save(&tasks);
    }
    if json_mode {
        crate::json_output::print_json(&crate::json_output::MutationJson {
            action: "delete".to_string(),
            count: deleted.len(),
            tasks: deleted,
        });
        return;
    }
    if deleted.is_empty() {
        println!("No matching tasks found across todo files.");
    } else {
        println!("Deleted {} task(s) across todo file(s).", deleted.len());
    }
}

pub fn clean_task(targets: &[TodoTarget], json_mode: bool) {
    if targets.len() > 1 {
        eprintln!(
            "Error: Cannot clean multiple todo files at once to prevent accidental mass deletion."
        );
        return;
    }
    if targets.is_empty() {
        if json_mode {
            println!("{{\"action\":\"clean\",\"status\":\"empty\"}}");
        } else {
            println!("No todo file to clean.");
        }
        return;
    }

    match remove_list(&targets[0].path) {
        Ok(()) => {
            if json_mode {
                println!("{{\"action\":\"clean\",\"status\":\"deleted\"}}");
            } else {
                println!("File deleted successfully.");
            }
        }
        Err(err) => {
            if json_mode {
                eprintln!("Error: Failed to delete file: {}", err);
                std::process::exit(1);
            } else {
                println!("Failed to delete file, error: {}", err);
            }
        }
    };
}
