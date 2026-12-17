use super::run_cli_command;
use crate::tools::palm_tools::{PalmPrepareTaskRequest, PalmShell};
use rmcp::ErrorData as McpError;
use serde_json::Value;
use std::path::{self, Path};

pub struct PalmtreeAdapter<'a> {
    pub bin_path: &'a Path,
}

impl<'a> PalmtreeAdapter<'a> {
    pub fn new(bin_path: &'a Path) -> Self {
        Self { bin_path }
    }

    pub async fn get_config(&self) -> Result<String, McpError> {
        let args = ["--config", "--json"];
        run_cli_command(self.bin_path, &args, 5).await
    }

    pub async fn get_presets(&self) -> Result<String, McpError> {
        let args = ["presets", "--json"];
        run_cli_command(self.bin_path, &args, 5).await
    }

    pub async fn prepare_task(
        &self,
        request: &PalmPrepareTaskRequest,
        todo_bin: &Path,
    ) -> Result<String, McpError> {
        let task_id = request.task_id;
        let id_str = task_id.to_string();
        let list_path = request
            .path
            .as_deref()
            .map(path::absolute)
            .transpose()
            .map_err(|error| {
                McpError::invalid_params(
                    format!("Cannot resolve the todo list path: {error}"),
                    None,
                )
            })?;
        let mut selectors = Vec::new();
        if let Some(path) = list_path.as_deref() {
            selectors.extend(["-p", path_text(path)?]);
        }
        let personal = request.personal.unwrap_or(false);
        if personal {
            selectors.push("--personal");
        }

        let mut args = vec!["list", id_str.as_str(), "--json"];
        args.extend(&selectors);
        let output = run_cli_command(todo_bin, &args, 5).await?;
        if list_path.is_some() && personal && output.trim().is_empty() {
            return Err(McpError::invalid_params(
                "A task ID must identify one list. Use either path or personal.",
                None,
            ));
        }
        let parsed: Value = serde_json::from_str(&output).map_err(|e| {
            McpError::internal_error(format!("Failed to parse todo output: {}", e), None)
        })?;

        let tasks = parsed
            .as_array()
            .ok_or_else(|| McpError::internal_error("Expected task list array from todo", None))?;

        let task = tasks.first().ok_or_else(|| {
            McpError::invalid_params(format!("Task with id {} was not found", task_id), None)
        })?;

        let text = task.get("text").and_then(|v| v.as_str()).unwrap_or("");

        let shell = request.shell.unwrap_or_default();
        let todo = shell_executable(shell, todo_bin)?;
        let palmtree = shell_executable(shell, self.bin_path)?;
        let mut print_args = vec!["print".to_string(), id_str];
        if let Some(path) = list_path.as_deref() {
            print_args.push("-p".to_string());
            print_args.push(shell_path(shell, path)?);
        }
        if personal {
            print_args.push("--personal".to_string());
        }
        let pipe_command = format!("{todo} {} | {palmtree} start", print_args.join(" "));

        let result = serde_json::json!({
            "task_id": task_id,
            "task_text": text,
            "pipe_command": pipe_command,
        });

        Ok(serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string()))
    }
}

fn path_text(path: &Path) -> Result<&str, McpError> {
    path.to_str()
        .filter(|text| !text.contains(['\r', '\n']))
        .ok_or_else(|| {
            McpError::invalid_params("The path must be valid Unicode without line breaks.", None)
        })
}

fn shell_path(shell: PalmShell, path: &Path) -> Result<String, McpError> {
    let text = path_text(path)?;
    Ok(match shell {
        PalmShell::Powershell => {
            // PowerShell also treats typographic single quotes as delimiters.
            let escaped: String = text
                .chars()
                .flat_map(|ch| {
                    let duplicate =
                        matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}');
                    std::iter::once(ch).chain(duplicate.then_some(ch))
                })
                .collect();
            format!("'{escaped}'")
        }
        PalmShell::Sh => {
            let text = if cfg!(windows) && !text.starts_with(r"\\?\") {
                text.replace('\\', "/")
            } else {
                text.to_owned()
            };
            format!("'{}'", text.replace('\'', "'\\''"))
        }
    })
}

fn shell_executable(shell: PalmShell, path: &Path) -> Result<String, McpError> {
    let path = shell_path(shell, path)?;
    Ok(match shell {
        PalmShell::Powershell => format!("& {path}"),
        PalmShell::Sh => path,
    })
}
