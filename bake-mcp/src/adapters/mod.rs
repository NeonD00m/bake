use rmcp::ErrorData as McpError;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;

pub mod butternut;
pub mod palmtree;
pub mod spaghetti;
pub mod todo;

pub async fn run_cli_command(
    bin_path: &Path,
    args: &[&str],
    timeout_secs: u64,
) -> Result<String, McpError> {
    let mut cmd = Command::new(bin_path);
    cmd.args(args);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let child = cmd.spawn().map_err(|e| {
        McpError::internal_error(
            format!("Failed to spawn {}: {}", bin_path.display(), e),
            None,
        )
    })?;

    let output = match timeout(Duration::from_secs(timeout_secs), child.wait_with_output()).await {
        Ok(res) => res.map_err(|e| {
            McpError::internal_error(format!("Process execution error: {}", e), None)
        })?,
        Err(_) => {
            return Err(McpError::internal_error(
                format!(
                    "Process execution timed out after {} seconds: {}",
                    timeout_secs,
                    bin_path.display()
                ),
                None,
            ));
        }
    };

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

    let stdout_str = String::from_utf8(output.stdout)
        .map_err(|e| McpError::internal_error(format!("Invalid UTF-8 in stdout: {}", e), None))?;

    Ok(stdout_str)
}
