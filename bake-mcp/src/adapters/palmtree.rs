use super::run_cli_command;
use rmcp::ErrorData as McpError;
use serde_json::Value;
use std::path::Path;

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
        task_id: usize,
        path: Option<&str>,
        personal: bool,
        todo_bin: &Path,
    ) -> Result<String, McpError> {
        let id_str = task_id.to_string();
        let mut args = vec!["list", id_str.as_str(), "--json"];
        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }

        let output = run_cli_command(todo_bin, &args, 5).await?;
        let parsed: Value = serde_json::from_str(&output)
            .map_err(|e| McpError::internal_error(format!("Failed to parse todo output: {}", e), None))?;

        let tasks = parsed.as_array().ok_or_else(|| {
            McpError::internal_error("Expected task list array from todo", None)
        })?;

        let task = tasks.first().ok_or_else(|| {
            McpError::invalid_params(format!("Task with id {} was not found", task_id), None)
        })?;

        let text = task.get("text").and_then(|v| v.as_str()).unwrap_or("");

        let pipe_command = if personal {
            format!("todo print {} --personal | palmtree start", task_id)
        } else if let Some(p) = path {
            format!("todo print {} -p \"{}\" | palmtree start", task_id, p)
        } else {
            format!("todo print {} | palmtree start", task_id)
        };

        let result = serde_json::json!({
            "task_id": task_id,
            "task_text": text,
            "pipe_command": pipe_command,
        });

        Ok(serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string()))
    }
}
