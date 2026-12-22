use file_id::{FileId, get_file_id};
use serde::Deserialize;
use serde::Serialize;
use std::{
    env, fs,
    io::{self, IsTerminal, Read, Write, stdin},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub text: String,
    pub completed: bool,
    pub tags: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
}

pub const CMD_NAME: &str = "todo";
pub const FILE_NAME: &str = "my_todo.json";
pub const PAGE_LENGTH: usize = 10;
pub const CHECK_MARK: char = '🗹';
pub const UNCHECKED: char = '☐';

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TodoTarget {
    pub path: PathBuf,
    pub is_personal: bool,
    pub display_name: String,
}

pub fn find_arg_and_remove(
    args: &mut Vec<String>,
    short_flag: &str,
    long_flag: &str,
) -> Option<usize> {
    if let Some(pos) = args
        .iter()
        .position(|arg| arg == short_flag || arg == long_flag)
    {
        args.remove(pos);
        return Some(pos);
    }
    None
}

pub fn is_flag_token(arg: &str) -> bool {
    arg.starts_with('-') && arg.len() > 1 && !arg.chars().any(char::is_whitespace)
}

pub fn reject_unknown_flags(args: &[String], cmd: &str) {
    if let Some(flag) = args.iter().find(|arg| is_flag_token(arg)) {
        eprintln!(
            "Error: Unknown flag '{}' for '{}'. Run '{} help {}' for usage.",
            flag, cmd, CMD_NAME, cmd
        );
        process::exit(1);
    }
}

pub fn extract_flag_values(
    args: &mut Vec<String>,
    short_flag: &str,
    long_flag: &str,
) -> Vec<String> {
    let mut values = Vec::new();
    while let Some(pos) = args
        .iter()
        .position(|arg| arg == short_flag || arg == long_flag)
    {
        let flag = args.remove(pos);
        if pos >= args.len() || is_flag_token(&args[pos]) {
            eprintln!("Error: Flag '{}' requires a value.", flag);
            process::exit(1);
        }
        values.push(args.remove(pos));
    }
    values
}

pub fn value_flag(args: &[String], short_flag: &str, long_flag: &str) -> Option<(String, usize)> {
    args.iter()
        .position(|arg| arg == short_flag || arg == long_flag)
        .and_then(|pos| args.get(pos + 1).cloned().map(|s| (s, pos)))
}

pub fn personal_path() -> Option<PathBuf> {
    dirs::home_dir().map(|p| p.join("my_todo.json"))
}

pub fn path_to_file(path: &Path) -> PathBuf {
    if path.is_dir() {
        path.join(FILE_NAME)
    } else if path.file_name().map(|n| n == FILE_NAME).unwrap_or(false) {
        path.to_path_buf()
    } else if path.extension().is_none()
        || path.to_string_lossy().ends_with('/')
        || path.to_string_lossy().ends_with('\\')
    {
        path.join(FILE_NAME)
    } else {
        path.to_path_buf()
    }
}

pub fn make_target(path: PathBuf, is_personal: bool) -> TodoTarget {
    let file_path = path_to_file(&path);
    let display_name = if is_personal {
        "personal".to_string()
    } else if let Ok(current_dir) = env::current_dir() {
        if let Ok(rel) = file_path.strip_prefix(&current_dir) {
            let rel_str = rel.to_string_lossy().to_string();
            if rel_str.is_empty() {
                format!("./{}", FILE_NAME)
            } else {
                rel_str
            }
        } else {
            file_path.to_string_lossy().to_string()
        }
    } else {
        file_path.to_string_lossy().to_string()
    };

    TodoTarget {
        path: file_path,
        is_personal,
        display_name,
    }
}

pub fn discover_todo_files(start_path: &Path, max_depth: Option<usize>) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let mut visited_dirs = Vec::new();
    discover_recursive(start_path, 0, max_depth, &mut results, &mut visited_dirs);
    results.sort();
    results.dedup();
    results
}

fn discover_recursive(
    dir: &Path,
    current_depth: usize,
    max_depth: Option<usize>,
    results: &mut Vec<PathBuf>,
    visited_dirs: &mut Vec<PathBuf>,
) {
    if let Ok(canonical) = dir.canonicalize() {
        if visited_dirs.contains(&canonical) {
            return;
        }
        visited_dirs.push(canonical);
    }

    let candidate = dir.join(FILE_NAME);
    if candidate.is_file() {
        results.push(candidate);
    }

    if let Some(limit) = max_depth {
        if current_depth >= limit {
            return;
        }
    } else if current_depth >= 25 {
        return;
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let child_path = entry.path();
            if child_path.is_dir() {
                let name = child_path.file_name().unwrap_or_default().to_string_lossy();
                if name.starts_with('.')
                    || name == "target"
                    || name == "node_modules"
                    || name == "vendor"
                    || name == "build"
                    || name == "dist"
                {
                    continue;
                }
                discover_recursive(
                    &child_path,
                    current_depth + 1,
                    max_depth,
                    results,
                    visited_dirs,
                );
            }
        }
    }
}

fn normalize_target_path(path: &Path) -> PathBuf {
    use std::path::Component;

    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }

    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut normalized = PathBuf::new();
    for component in abs.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    normalized.push(component);
                }
            }
            _ => normalized.push(component),
        }
    }

    let mut tail = Vec::new();
    let mut existing = normalized.as_path();
    while let Some(name) = existing.file_name() {
        if let Ok(canonical) = existing.canonicalize() {
            let mut result = canonical;
            for part in tail.into_iter().rev() {
                result.push(part);
            }
            return result;
        }
        tail.push(name);
        match existing.parent() {
            Some(parent) => existing = parent,
            None => break,
        }
    }

    if let Ok(canonical) = existing.canonicalize() {
        let mut result = canonical;
        for part in tail.into_iter().rev() {
            result.push(part);
        }
        return result;
    }

    normalized
}

fn deduplicate_targets(raw_targets: Vec<TodoTarget>) -> Vec<TodoTarget> {
    let mut deduplicated: Vec<TodoTarget> = Vec::new();
    for target in raw_targets {
        let normalized = normalize_target_path(&target.path);
        let is_dup = deduplicated
            .iter()
            .any(|existing| normalize_target_path(&existing.path) == normalized);
        if !is_dup {
            deduplicated.push(target);
        }
    }

    deduplicated
}

pub fn resolve_init_targets(args: &mut Vec<String>) -> Vec<TodoTarget> {
    let use_personal = find_arg_and_remove(args, "--personal", "--personal").is_some();
    let path_inputs = extract_flag_values(args, "-p", "--path");

    let mut raw_targets: Vec<TodoTarget> = Vec::new();
    for p_str in path_inputs {
        raw_targets.push(make_target(PathBuf::from(p_str), false));
    }

    if use_personal {
        let Some(personal) = personal_path() else {
            eprintln!("Error: Could not determine the user's home directory for '--personal'.");
            process::exit(1);
        };
        raw_targets.push(make_target(personal, true));
    }

    if raw_targets.is_empty() {
        raw_targets.push(make_target(PathBuf::from(FILE_NAME), false));
    }

    deduplicate_targets(raw_targets)
}

pub fn resolve_targets(args: &mut Vec<String>, is_discover_cmd: bool) -> Vec<TodoTarget> {
    let use_personal = find_arg_and_remove(args, "--personal", "--personal").is_some();
    let path_inputs = extract_flag_values(args, "-p", "--path");
    let discover_flag = find_arg_and_remove(args, "-d", "--discover").is_some();
    let depth_str = extract_flag_values(args, "--depth", "--depth").pop();
    let max_depth = depth_str.and_then(|s| s.parse::<usize>().ok());

    let do_discover = is_discover_cmd || discover_flag;

    let mut raw_targets: Vec<TodoTarget> = Vec::new();

    if do_discover {
        if path_inputs.is_empty() {
            let found = discover_todo_files(Path::new("."), max_depth);
            for p in found {
                raw_targets.push(make_target(p, false));
            }
        } else {
            for p_str in &path_inputs {
                let p = Path::new(p_str);
                if p.is_dir() {
                    let found = discover_todo_files(p, max_depth);
                    for f in found {
                        raw_targets.push(make_target(f, false));
                    }
                } else {
                    raw_targets.push(make_target(PathBuf::from(p_str), false));
                }
            }
        }
    } else if !path_inputs.is_empty() {
        for p_str in path_inputs {
            raw_targets.push(make_target(PathBuf::from(p_str), false));
        }
    }

    if use_personal && let Some(personal) = personal_path() {
        raw_targets.push(make_target(personal, true));
    }

    if raw_targets.is_empty() && !do_discover {
        raw_targets.push(make_target(find_file(), false));
    }

    deduplicate_targets(raw_targets)
}

fn get_volume_id(path: &Path) -> io::Result<u64> {
    let id = get_file_id(path)?;

    // destructure enum to get device/volume serial identifier
    Ok(match id {
        FileId::Inode { device_id, .. } => device_id,
        FileId::LowRes {
            volume_serial_number,
            ..
        } => volume_serial_number as u64,
        FileId::HighRes {
            volume_serial_number,
            ..
        } => volume_serial_number,
    })
}

pub fn find_file() -> PathBuf {
    if let Ok(s) = env::var("TODO_FILE")
        && let p = PathBuf::from(s)
        && p.exists()
    {
        return p;
    }
    let current_dir = env::current_dir().expect("Error getting current directory.");
    let default = PathBuf::from(FILE_NAME.to_string());
    let initial_id = match get_volume_id(&current_dir) {
        Ok(id) => id,
        Err(_) => {
            return default;
        } // Skip files where metadata permissions are blocked
    };
    let mut new_dir = current_dir.as_path();
    if !default.exists() {
        // recursively check parent directory until we find a file or there is no parent
        loop {
            // end search if we have changed devices
            if let Ok(id) = get_volume_id(new_dir)
                && id != initial_id
            {
                break;
            }

            // check to see if we find the target file
            if new_dir.join(FILE_NAME).exists() {
                return new_dir.join(FILE_NAME);
            }
            new_dir = match new_dir.parent() {
                Some(p) => p,
                None => {
                    break;
                }
            };
        }
    };
    default
}

fn todo_directory(todo_path: &Path) -> PathBuf {
    let file = path_to_file(todo_path);
    if let Ok(resolved) = file.canonicalize()
        && let Some(directory) = resolved.parent()
    {
        return directory.to_path_buf();
    }

    let directory = file
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    directory
        .canonicalize()
        .unwrap_or_else(|_| directory.to_path_buf())
}

pub fn get_relative_to_todo(target_path: &Path, todo_path: &Path) -> String {
    let Ok(target) = target_path.canonicalize() else {
        return target_path.to_string_lossy().into_owned();
    };
    let directory = todo_directory(todo_path);
    if let Ok(relative) = target.strip_prefix(&directory) {
        return relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
    }

    // Keep references between sibling projects portable within the checkout.
    if let Some(root) = directory
        .ancestors()
        .find(|path| path.join(".git").exists())
        && let Ok(target_from_root) = target.strip_prefix(root)
        && let Ok(directory_from_root) = directory.strip_prefix(root)
    {
        let mut relative: PathBuf = directory_from_root.components().map(|_| "..").collect();
        relative.push(target_from_root);
        return relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
    }

    target.to_string_lossy().into_owned()
}

pub fn attached_file_index(files: &[String], candidate: &str, todo_path: &Path) -> Option<usize> {
    let candidate = Path::new(candidate);
    if let Some(index) = files.iter().position(|file| Path::new(file) == candidate) {
        return Some(index);
    }

    // Older lists may store the same attachment as an absolute path.
    let directory = todo_directory(todo_path);
    let candidate = directory.join(candidate).canonicalize().ok()?;
    files.iter().position(|file| {
        directory
            .join(file)
            .canonicalize()
            .is_ok_and(|stored| stored == candidate)
    })
}

pub fn get_tasks(path: &Path) -> Vec<Task> {
    let path = path_to_file(path);
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content).expect("Error reading JSON."),
        Err(_) => Vec::new(),
    }
}

pub struct ListWrite {
    path: PathBuf,
    _lock: fs::File,
}

impl ListWrite {
    pub fn lock(path: &Path) -> Self {
        list_io(path, Self::acquire(&path_to_file(path), true))
    }

    fn acquire(path: &Path, create_parent: bool) -> io::Result<Self> {
        // Leave time to commit before the MCP subprocess deadline.
        const LOCK_WAIT: Duration = Duration::from_secs(3);
        const RETRY_INTERVAL: Duration = Duration::from_millis(10);

        if create_parent {
            fs::create_dir_all(list_parent(path))?;
        }
        let deadline = Instant::now() + LOCK_WAIT;
        loop {
            let resolved = resolve_list_path(path)?;
            let mut lock_name = resolved
                .file_name()
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "missing list filename")
                })?
                .to_os_string();
            lock_name.push(".todo-lock");
            // Keep this file in place so all waiters lock the same file, even across saves.
            let lock = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(resolved.with_file_name(lock_name))?;
            loop {
                match lock.try_lock() {
                    Ok(()) => break,
                    Err(fs::TryLockError::Error(error)) => return Err(error),
                    Err(fs::TryLockError::WouldBlock) => {
                        let remaining = deadline.saturating_duration_since(Instant::now());
                        if remaining.is_zero() {
                            return Err(io::Error::new(
                                io::ErrorKind::WouldBlock,
                                "list is busy; try again",
                            ));
                        }
                        thread::sleep(RETRY_INTERVAL.min(remaining));
                    }
                }
            }
            // A concurrent clean may have removed a symlink while this writer waited.
            if resolve_list_path(path)? == resolved {
                return Ok(Self {
                    path: resolved,
                    _lock: lock,
                });
            }
        }
    }

    pub fn load(&self) -> Vec<Task> {
        list_io(&self.path, read_task_file(&self.path))
    }

    pub fn save(self, tasks: &[Task]) {
        list_io(&self.path, save_tasks(tasks, &self.path));
    }
}

fn list_parent(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn resolve_list_path(path: &Path) -> io::Result<PathBuf> {
    match path.canonicalize() {
        Ok(resolved) => Ok(resolved),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let name = path.file_name().ok_or(error)?;
            Ok(list_parent(path).canonicalize()?.join(name))
        }
        Err(error) => Err(error),
    }
}

pub fn create_empty_list(path: &Path) -> io::Result<()> {
    let path = path_to_file(path);
    let list = ListWrite::acquire(&path, true)?;
    if path.symlink_metadata().is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "todo list already exists",
        ));
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&list.path)?;
    let result = file.write_all(b"[]").and_then(|()| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(&list.path);
    }
    result
}

pub fn remove_list(path: &Path) -> io::Result<()> {
    let path = path_to_file(path);
    let _list = ListWrite::acquire(&path, false)?;
    fs::remove_file(path)
}

fn list_io<T>(path: &Path, result: io::Result<T>) -> T {
    result.unwrap_or_else(|error| {
        eprintln!("Error accessing todo list '{}': {error}", path.display());
        process::exit(1);
    })
}

pub fn list_changed(path: &Path) -> ! {
    eprintln!(
        "Todo list '{}' changed while waiting for input; review the list and try again.",
        path.display()
    );
    process::exit(1);
}

pub fn selection_is_current(
    preview: &[Task],
    current: &[Task],
    indices: impl IntoIterator<Item = usize>,
) -> bool {
    if preview == current {
        return true;
    }

    // Equal duplicate tasks have no stable identity once the list changes.
    let is_unique = |tasks: &[Task], selected: &Task| {
        tasks
            .iter()
            .filter(|task| *task == selected)
            .take(2)
            .count()
            == 1
    };
    indices
        .into_iter()
        .all(|index| match (preview.get(index), current.get(index)) {
            (None, None) => true,
            (Some(before), Some(after)) if before == after => {
                is_unique(preview, before) && is_unique(current, after)
            }
            _ => false,
        })
}

pub fn preview_tasks(path: &Path) -> Vec<Task> {
    let path = path_to_file(path);
    list_io(&path, read_task_file(&path))
}

fn read_task_file(path: &Path) -> io::Result<Vec<Task>> {
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn save_tasks(tasks: &[Task], path: &Path) -> io::Result<()> {
    replace_file(path, |file| {
        let json = serde_json::to_vec_pretty(tasks)?;
        file.write_all(&json)
    })
}

fn replace_file(
    path: &Path,
    write_contents: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    // Resolve a symlink before replacing the destination so the link stays in place.
    let (path, permissions) = match path.symlink_metadata() {
        Ok(metadata) if metadata.is_symlink() => {
            let path = path.canonicalize()?;
            let permissions = path.metadata()?.permissions();
            (path, Some(permissions))
        }
        Ok(metadata) => (path.to_path_buf(), Some(metadata.permissions())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (path.to_path_buf(), None),
        Err(error) => return Err(error),
    };

    if permissions.as_ref().is_some_and(fs::Permissions::readonly) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "file is read-only",
        ));
    }

    let parent = list_parent(&path);
    fs::create_dir_all(parent)?;

    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if permissions.is_some() {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let (temp_path, mut temp_file) = loop {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".todo-{}-{id}.tmp", process::id()));
        if candidate.file_name() == path.file_name() {
            continue;
        }
        match options.open(&candidate) {
            Ok(temp_file) => break (candidate, temp_file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };

    let mut result = write_contents(&mut temp_file);
    if let Some(permissions) = permissions {
        result = result.and_then(|()| temp_file.set_permissions(permissions));
    }
    let result = result.and_then(|()| temp_file.sync_all());
    drop(temp_file);

    let result = result.and_then(|()| fs::rename(&temp_path, &path));
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

pub fn get_piped() -> Option<String> {
    let stdin = stdin();
    if !stdin.is_terminal() {
        let mut buffer = String::new();
        if stdin.lock().read_to_string(&mut buffer).is_ok() && !buffer.trim().is_empty() {
            return Some(buffer);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_to_file_dir_vs_file() {
        let dir_path = Path::new("some_dir/");
        assert_eq!(
            path_to_file(dir_path),
            PathBuf::from("some_dir").join(FILE_NAME)
        );

        let file_path = Path::new("custom_file.json");
        assert_eq!(path_to_file(file_path), PathBuf::from("custom_file.json"));

        let exact_todo = Path::new("my_todo.json");
        assert_eq!(path_to_file(exact_todo), PathBuf::from("my_todo.json"));
    }

    #[test]
    fn test_extract_and_remove_flags() {
        let mut args = vec![
            "todo".to_string(),
            "-p".to_string(),
            "path1".to_string(),
            "-p".to_string(),
            "path2".to_string(),
            "-v".to_string(),
            "list".to_string(),
        ];
        let paths = extract_flag_values(&mut args, "-p", "--path");
        assert_eq!(paths, vec!["path1", "path2"]);
        assert_eq!(find_arg_and_remove(&mut args, "-v", "--verbose"), Some(1));
        assert_eq!(args, vec!["todo", "list"]);
    }

    #[test]
    fn test_resolve_targets_fallback() {
        let mut args = vec!["todo".to_string(), "list".to_string()];
        let targets = resolve_targets(&mut args, false);
        assert_eq!(targets.len(), 1);
        assert!(!targets[0].is_personal);
    }

    #[test]
    fn test_save_keeps_original_on_partial_write() -> io::Result<()> {
        let unique_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = env::temp_dir().join(format!("todo-test-{}-{unique_id}", process::id()));
        fs::create_dir(&directory)?;
        let path = directory.join(FILE_NAME);
        save_tasks(&[], &path)?;

        let failed_save = replace_file(&path, |file| {
            file.write_all(b"[{")?;
            Err(io::ErrorKind::StorageFull.into())
        });
        let original = fs::read_to_string(&path)?;
        let files_after_failure = fs::read_dir(&directory)?.count();

        save_tasks(
            &[Task {
                text: "Updated task".into(),
                completed: false,
                tags: vec![],
                files: vec![],
            }],
            &path,
        )?;
        let updated = get_tasks(&path);
        fs::remove_file(&path)?;
        fs::remove_dir(&directory)?;

        assert_eq!(failed_save.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!(original, "[]");
        assert_eq!(files_after_failure, 1);
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].text, "Updated task");
        Ok(())
    }
}
