use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

struct ScratchLists(PathBuf);

impl ScratchLists {
    fn create() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system time before Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("todo-writes-{}-{stamp}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for ScratchLists {
    fn drop(&mut self) {
        if let Ok(entries) = fs::read_dir(&self.0) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn add(path: &Path, text: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_todo"));
    command
        .args(["new", text, "--json", "--path"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

#[test]
fn concurrent_adds_wait_for_their_own_list_and_all_persist() -> io::Result<()> {
    let scratch = ScratchLists::create()?;
    let shared = scratch.0.join("shared.json");
    let separate = scratch.0.join("separate.json");
    let held = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(scratch.0.join("shared.json.todo-lock"))?;
    held.lock()?;

    let mut writers = (0..12)
        .map(|i| add(&shared, &format!("task-{i}")).spawn())
        .collect::<io::Result<Vec<_>>>()?;
    let independent = add(&separate, "independent").output()?;
    assert!(
        independent.status.success(),
        "{}",
        String::from_utf8_lossy(&independent.stderr)
    );
    for writer in &mut writers {
        assert!(writer.try_wait()?.is_none(), "a writer bypassed the lock");
    }
    drop(held);

    let mut added = Vec::new();
    for (i, writer) in writers.into_iter().enumerate() {
        let output = writer.wait_with_output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let created: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(created["text"], format!("task-{i}"));
        added.push(created);
    }
    let saved: Vec<Value> = serde_json::from_slice(&fs::read(shared)?)?;
    assert_eq!(saved.len(), added.len());
    for task in added {
        let id = task["id"].as_u64().expect("numeric task ID") as usize;
        assert_eq!(saved[id]["text"], task["text"]);
    }
    Ok(())
}
