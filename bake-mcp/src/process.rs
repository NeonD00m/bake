#[cfg(test)]
mod tests;
mod tree;

use rmcp::ErrorData as McpError;
use serde_json::json;
use std::io;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;
use tree::ProcessTree;

pub(crate) const COMMAND_TIMEOUT: &str = "command_timeout";
const CLEANUP_DEADLINE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
pub(crate) enum CommandScope {
    Child,
    Tree,
}

pub async fn run_cli_command(
    bin_path: &Path,
    args: &[&str],
    timeout_secs: u64,
) -> Result<String, McpError> {
    run_cli_command_with_scope(bin_path, args, timeout_secs, CommandScope::Child).await
}

pub(crate) async fn run_cli_command_with_scope(
    bin_path: &Path,
    args: &[&str],
    timeout_secs: u64,
    scope: CommandScope,
) -> Result<String, McpError> {
    let mut command = Command::new(bin_path);
    command.args(args);
    let output = run_command(command, Duration::from_secs(timeout_secs), scope).await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else if !stdout.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            format!(
                "Process exited with status code: {:?}",
                output.status.code()
            )
        };
        return Err(McpError::internal_error(detail, None));
    }

    String::from_utf8(output.stdout).map_err(|error| {
        McpError::internal_error(format!("Invalid UTF-8 in stdout: {error}"), None)
    })
}

async fn run_command(
    mut command: Command,
    deadline: Duration,
    scope: CommandScope,
) -> Result<Output, McpError> {
    let program = command
        .as_std()
        .get_program()
        .to_string_lossy()
        .into_owned();
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let (mut child, process_tree) = match scope {
        CommandScope::Child => command.spawn().map(|child| (child, None)),
        CommandScope::Tree => {
            ProcessTree::spawn(&mut command).map(|(child, tree)| (child, Some(tree)))
        }
    }
    .map_err(|error| {
        McpError::internal_error(format!("Failed to spawn {program}: {error}"), None)
    })?;

    match timeout(deadline, collect_output(&mut child)).await {
        Ok(Ok(output)) => {
            if let Some(tree) = process_tree {
                tree.finish();
            }
            Ok(output)
        }
        Ok(Err(error)) => {
            stop_child(&mut child, process_tree).await;
            Err(McpError::internal_error(
                format!("Process execution error: {error}"),
                None,
            ))
        }
        Err(_) => {
            stop_child(&mut child, process_tree).await;
            let timeout_ms = deadline.as_millis();
            let message = format!("Process execution timed out after {timeout_ms} ms: {program}");
            Err(McpError::internal_error(
                message.clone(),
                Some(json!({
                    "code": COMMAND_TIMEOUT,
                    "message": message,
                    "timeout_ms": timeout_ms,
                })),
            ))
        }
    }
}

async fn collect_output(child: &mut Child) -> io::Result<Output> {
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let mut stdout_bytes = Vec::new();
    let mut stderr_bytes = Vec::new();
    // Keep the group leader unreaped while a descendant can still hold a pipe open.
    tokio::try_join!(
        stdout.read_to_end(&mut stdout_bytes),
        stderr.read_to_end(&mut stderr_bytes)
    )?;
    let status = child.wait().await?;
    Ok(Output {
        status,
        stdout: stdout_bytes,
        stderr: stderr_bytes,
    })
}

async fn stop_child(child: &mut Child, tree: Option<ProcessTree>) {
    drop(tree);
    match timeout(CLEANUP_DEADLINE, child.kill()).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "could not terminate CLI child"),
        Err(_) => tracing::warn!("CLI child did not exit within the cleanup deadline"),
    }
}
