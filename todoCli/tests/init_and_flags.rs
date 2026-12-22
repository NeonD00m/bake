use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::SystemTime,
};

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn create() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system time before Unix epoch")
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("todo-init-flags-{}-{stamp}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn todo(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_todo"))
        .current_dir(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("failed to execute todo")
}

#[test]
fn init_creates_in_cwd_without_traversing_up_or_using_todo_file() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let parent_list = scratch.0.join("my_todo.json");
    let env_list = scratch.0.join("env_todo.json");
    let original = r#"[{"text":"keep me","completed":false,"tags":[],"files":[]}]"#;
    fs::write(&parent_list, original)?;
    fs::write(&env_list, original)?;

    let child = scratch.0.join("project");
    fs::create_dir(&child)?;

    let output = Command::new(env!("CARGO_BIN_EXE_todo"))
        .current_dir(&child)
        .env("TODO_FILE", &env_list)
        .arg("init")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(child.join("my_todo.json"))?, "[]");
    assert_eq!(fs::read_to_string(&parent_list)?, original);
    assert_eq!(fs::read_to_string(&env_list)?, original);
    Ok(())
}

#[test]
fn init_refuses_to_overwrite_existing_list_in_cwd_and_json_mode() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let list = scratch.0.join("my_todo.json");
    let original = r#"[{"text":"do not wipe","completed":false,"tags":[],"files":[]}]"#;
    fs::write(&list, original)?;

    for args in [&["init"][..], &["init", "--json"][..]] {
        let output = todo(&scratch.0, args);
        assert!(!output.status.success(), "expected failure for {args:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).is_empty(),
            "expected empty stdout for {args:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("already exists") && stderr.contains("clean"),
            "unexpected stderr for {args:?}: {stderr}"
        );
        assert_eq!(fs::read_to_string(&list)?, original);
    }
    Ok(())
}

#[test]
fn init_refuses_existing_path_without_creating_sibling_targets() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let existing = scratch.0.join("existing.json");
    let new_list = scratch.0.join("new.json");
    let original = "[]";
    fs::write(&existing, original)?;

    let output = todo(
        &scratch.0,
        &[
            "init",
            "--path",
            existing.to_str().unwrap(),
            "--path",
            new_list.to_str().unwrap(),
        ],
    );
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&existing)?, original);
    assert!(!new_list.exists());
    Ok(())
}

#[test]
fn init_creates_new_list_with_path_flag_and_creates_parent_dir() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let target = scratch.0.join("nested").join("custom.json");

    let output = todo(&scratch.0, &["init", "--path", target.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&target)?, "[]");
    Ok(())
}

#[test]
fn init_rejects_positional_args_and_discover_flags() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let parent_list = scratch.0.join("my_todo.json");
    let original = r#"[{"text":"parent task","completed":false,"tags":[],"files":[]}]"#;
    fs::write(&parent_list, original)?;

    let child = scratch.0.join("child");
    fs::create_dir(&child)?;

    let positional = todo(&child, &["init", "."]);
    assert!(!positional.status.success());
    assert!(
        String::from_utf8_lossy(&positional.stderr).contains("Unexpected argument '.'"),
        "stderr: {}",
        String::from_utf8_lossy(&positional.stderr)
    );
    assert!(!child.join("my_todo.json").exists());
    assert_eq!(fs::read_to_string(&parent_list)?, original);

    for args in [
        &["init", "-d"][..],
        &["init", "--discover"][..],
        &["init", "--depth", "1"][..],
        &["-d", "init"][..],
    ] {
        let output = todo(&child, args);
        assert!(!output.status.success(), "expected failure for {args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Unknown flag"),
            "unexpected stderr for {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!child.join("my_todo.json").exists());
        assert_eq!(fs::read_to_string(&parent_list)?, original);
    }
    Ok(())
}

#[test]
fn unknown_flags_and_missing_flag_values_error_cleanly() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let list = scratch.0.join("my_todo.json");
    fs::write(
        &list,
        r#"[{"text":"task zero","completed":false,"tags":["work"],"files":[]}]"#,
    )?;
    let original = fs::read_to_string(&list)?;

    let invalid_cases: &[&[&str]] = &[
        &["--persona"],
        &["--unknown", "init"],
        &["delete", "0", "--persona"],
        &["new", "hello", "--unknown"],
        &["list", "--bogus"],
        &["list", "--all", "--bogus"],
        &["add", "0", "tag", "--tag", "extra"],
        &["remove", "0", "work", "--bogus"],
        &["edit", "0", "--bogus"],
        &["edit", "--bogus"],
        &["attach", "0", "README.md", "--bogus"],
        &["detach", "0", "README.md", "--bogus"],
        &["complete", "0", "-t", "work"],
        &["undo", "0", "--bogus"],
        &["scan", "--bogus"],
        &["import", "--bogus"],
        &["discover", "--bogus"],
        &["clean", "--bogus"],
        &["help", "--bogus"],
        &["--version", "--bogus"],
        &["init", "-p"],
        &["init", "-p", "--personal"],
        &["list", "-s"],
    ];

    for args in invalid_cases {
        let output = todo(&scratch.0, args);
        assert!(!output.status.success(), "expected failure for {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("Error:"),
            "expected error message for {args:?}, got stderr: {stderr}"
        );
        assert_eq!(
            fs::read_to_string(&list)?,
            original,
            "file was modified by invalid command {args:?}"
        );
    }
    Ok(())
}

#[test]
fn valid_flags_and_dashed_text_still_work() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    assert!(todo(&scratch.0, &["init"]).status.success());

    let added = todo(&scratch.0, &["new", "- buy milk", "-t", "work"]);
    assert!(
        added.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&added.stderr)
    );

    let listed = todo(&scratch.0, &["list", "--all", "--markdown", "-s", "- buy"]);
    assert!(
        listed.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&listed.stderr)
    );
    assert!(String::from_utf8_lossy(&listed.stdout).contains("- buy milk"));

    let edited = todo(&scratch.0, &["edit", "0", "-o", "updated", "task"]);
    assert!(
        edited.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&edited.stderr)
    );

    let completed = todo(&scratch.0, &["complete", "0", "-q", "-t", "work"]);
    assert!(
        completed.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let json = todo(&scratch.0, &["list", "--json"]);
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("updated task"));
    assert!(stdout.contains("\"completed\": true"));

    let help_init = todo(&scratch.0, &["help", "init"]);
    assert!(help_init.status.success());
    assert!(!String::from_utf8_lossy(&help_init.stdout).contains("--discover"));
    Ok(())
}

#[test]
fn unknown_flags_fail_even_when_discover_finds_no_targets() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let cases: &[&[&str]] = &[
        &["new", "-d", "--bogus"],
        &["add", "-d", "--bogus"],
        &["remove", "-d", "--bogus"],
        &["edit", "-d", "--bogus"],
        &["attach", "-d", "--bogus"],
        &["detach", "-d", "--bogus"],
        &["list", "-d", "--bogus"],
        &["complete", "-d", "--bogus"],
        &["undo", "-d", "--bogus"],
        &["delete", "-d", "--bogus"],
        &["scan", "-d", "--bogus"],
        &["import", "-d", "--bogus"],
    ];

    for args in cases {
        let output = todo(&scratch.0, args);
        assert!(!output.status.success(), "expected failure for {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("Unknown flag '--bogus'"),
            "unexpected stderr for {args:?}: {stderr}"
        );
    }
    Ok(())
}

#[test]
fn flag_shaped_values_are_rejected_for_value_flags() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    assert!(todo(&scratch.0, &["init"]).status.success());

    let cases: &[&[&str]] = &[
        &["new", "task", "--tag", "--persona"],
        &["init", "-p", "--bogus"],
        &["list", "-s", "--bogus"],
        &["list", "--page", "--bogus"],
    ];

    for args in cases {
        let output = todo(&scratch.0, args);
        assert!(!output.status.success(), "expected failure for {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("requires a value"),
            "unexpected stderr for {args:?}: {stderr}"
        );
    }
    Ok(())
}

#[test]
fn init_deduplicates_nonexistent_path_aliases() -> io::Result<()> {
    let scratch = ScratchDir::create()?;
    let abs = scratch.0.join("nested").join("list.json");
    let output = todo(
        &scratch.0,
        &[
            "init",
            "--path",
            "./nested/sub/../list.json",
            "--path",
            abs.to_str().unwrap(),
        ],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&abs)?, "[]");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout.lines().count(),
        1,
        "expected single initialized target, got: {stdout}"
    );
    Ok(())
}
