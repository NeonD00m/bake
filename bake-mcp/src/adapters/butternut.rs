use crate::process::{CommandScope, run_cli_command_with_scope};
use rmcp::ErrorData as McpError;
use serde_json::Value;
use std::path::Path;

pub struct ButternutAdapter<'a> {
    pub bin_path: &'a Path,
}

impl<'a> ButternutAdapter<'a> {
    pub fn new(bin_path: &'a Path) -> Self {
        Self { bin_path }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn repo_activity(
        &self,
        path: Option<&str>,
        author: Option<&str>,
        me: bool,
        all_authors: bool,
        year: Option<i32>,
        since: Option<&str>,
        until: Option<&str>,
        weeks: Option<usize>,
    ) -> Result<String, McpError> {
        let mut args = vec!["--json", "--path", path.unwrap_or(".")];
        let yr_str;
        let weeks_str;

        if let Some(a) = author {
            args.push("--author");
            args.push(a);
        }
        if me {
            args.push("--me");
        }
        if all_authors {
            args.push("--all");
        }
        if let Some(y) = year {
            args.push("-y");
            yr_str = y.to_string();
            args.push(&yr_str);
        }
        if let Some(s) = since {
            args.push("--since");
            args.push(s);
        }
        if let Some(u) = until {
            args.push("--until");
            args.push(u);
        }
        if let Some(w) = weeks {
            args.push("-w");
            weeks_str = w.to_string();
            args.push(&weeks_str);
        }

        run_cli_command_with_scope(self.bin_path, &args, 15, CommandScope::Tree).await
    }

    pub async fn github_activity(
        &self,
        username: Option<&str>,
        year: Option<i32>,
        since: Option<&str>,
        until: Option<&str>,
        weeks: Option<usize>,
    ) -> Result<String, McpError> {
        let mut args = vec!["--json"];
        let yr_str;
        let weeks_str;

        if let Some(u) = username {
            args.push("-u");
            args.push(u);
        }
        if let Some(y) = year {
            args.push("-y");
            yr_str = y.to_string();
            args.push(&yr_str);
        }
        if let Some(s) = since {
            args.push("--since");
            args.push(s);
        }
        if let Some(u) = until {
            args.push("--until");
            args.push(u);
        }
        if let Some(w) = weeks {
            args.push("-w");
            weeks_str = w.to_string();
            args.push(&weeks_str);
        }

        run_cli_command_with_scope(self.bin_path, &args, 20, CommandScope::Tree).await
    }

    pub async fn streak_status(
        &self,
        path: Option<&str>,
        username: Option<&str>,
    ) -> Result<String, McpError> {
        let raw_json = if let Some(u) = username {
            self.github_activity(Some(u), None, None, None, Some(4))
                .await?
        } else {
            self.repo_activity(path, None, false, true, None, None, None, Some(4))
                .await?
        };

        let parsed: Value = serde_json::from_str(&raw_json).map_err(|e| {
            McpError::internal_error(format!("Failed to parse butternut output: {}", e), None)
        })?;

        let streaks = &parsed["streaks"];
        let is_active = streaks["is_active_today"].as_bool().unwrap_or(false);
        let current = streaks["current_streak"].as_u64().unwrap_or(0);
        let longest = streaks["longest_streak"].as_u64().unwrap_or(0);
        let today_count = streaks["today_count"].as_u64().unwrap_or(0);

        let status_message = if is_active {
            format!(
                "Streak active! {} days in a row ({} contributions today).",
                current, today_count
            )
        } else {
            format!("Streak inactive today. Last streak was {} days.", current)
        };

        let result = serde_json::json!({
            "is_active_today": is_active,
            "current_streak": current,
            "longest_streak": longest,
            "today_contributions": today_count,
            "status_message": status_message,
        });

        Ok(serde_json::to_string_pretty(&result).unwrap_or(raw_json))
    }
}
