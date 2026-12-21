use super::{COMMAND_TIMEOUT, CommandScope, run_command};
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tokio::process::Command;
use tokio::time::{sleep, timeout};

const FIXTURE_DIR: &str = "BAKE_MCP_PROCESS_TEST_DIR";
const FIXTURE_MODE: &str = "BAKE_MCP_PROCESS_TEST_MODE";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "bake-mcp-process-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn command(&self) -> Command {
        Command::from(fixture_command(&self.0, "parent"))
    }

    async fn wait_for_helper(&self) {
        timeout(Duration::from_secs(4), async {
            while !self.0.join("ready").is_file() {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("subprocess did not start");
    }

    async fn assert_helper_exited(&self) {
        let lock = File::options()
            .read(true)
            .write(true)
            .open(self.0.join("helper.lock"))
            .unwrap();
        timeout(Duration::from_secs(2), async {
            loop {
                match lock.try_lock() {
                    Ok(()) => break,
                    Err(TryLockError::WouldBlock) => sleep(Duration::from_millis(10)).await,
                    Err(error) => panic!("could not check helper lock: {error}"),
                }
            }
        })
        .await
        .expect("subprocess survived cleanup");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture_command(path: &Path, mode: &str) -> std::process::Command {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "process::tests::subprocess_fixture"])
        .env(FIXTURE_DIR, path)
        .env(FIXTURE_MODE, mode);
    command
}

#[test]
fn subprocess_fixture() {
    let Some(path) = std::env::var_os(FIXTURE_DIR).map(PathBuf::from) else {
        return;
    };
    if std::env::var(FIXTURE_MODE).as_deref() == Ok("parent") {
        // Let the parent exit while its child still holds the inherited output pipes.
        let child = fixture_command(&path, "helper").spawn().unwrap();
        drop(child);
    } else {
        let lock = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(path.join("helper.lock"))
            .unwrap();
        lock.lock().unwrap();
        fs::write(path.join("ready"), b"").unwrap();
        std::thread::sleep(Duration::from_secs(15));
        drop(lock);
    }
}

#[tokio::test]
async fn timeout_reports_details_and_stops_descendant_after_parent_exits() {
    let fixture = Fixture::new();
    let error = run_command(
        fixture.command(),
        Duration::from_secs(2),
        CommandScope::Tree,
    )
    .await
    .unwrap_err();
    let data = error.data.unwrap();
    assert_eq!(data["code"], COMMAND_TIMEOUT);
    assert_eq!(data["timeout_ms"], 2000);
    assert!(fixture.0.join("ready").is_file());
    fixture.assert_helper_exited().await;
}

#[tokio::test]
async fn cancelling_the_runner_stops_its_descendants() {
    let fixture = Fixture::new();
    let task = tokio::spawn(run_command(
        fixture.command(),
        Duration::from_secs(10),
        CommandScope::Tree,
    ));
    fixture.wait_for_helper().await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    fixture.assert_helper_exited().await;
}
