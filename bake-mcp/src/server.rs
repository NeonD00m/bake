use crate::adapters::butternut::ButternutAdapter;
use crate::adapters::palmtree::PalmtreeAdapter;
use crate::adapters::spaghetti::SpaghettiAdapter;
use crate::adapters::todo::TodoAdapter;
use crate::detector::SuiteDetector;
use crate::process::COMMAND_TIMEOUT;
use crate::tools::butternut_tools::*;
use crate::tools::palm_tools::*;
use crate::tools::spaghetti_tools::*;
use crate::tools::todo_tools::*;
use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::tool::{ToolCallContext, ToolRouter},
    handler::server::wrapper::Parameters,
    model::{
        CallToolRequestParams, CallToolResult, ContentBlock, Implementation, InitializeResult,
        ProtocolVersion, ServerCapabilities, ServerInfo,
    },
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize, JsonSchema)]
pub struct SuiteInfoRequest {}

#[derive(Clone)]
pub struct McpServer {
    tool_router: ToolRouter<Self>,
    detector: SuiteDetector,
}

impl McpServer {
    fn require_bin(&self, name: &str) -> Result<PathBuf, McpError> {
        self.detector
            .find_binary(name)
            .map_err(|error| McpError::internal_error(error, None))?
            .ok_or_else(|| {
                let env_key = crate::detector::override_key(name);
                McpError::internal_error(
                    format!("Tool '{name}' is not installed or not found. Install it beside bake-mcp or on PATH, or set {env_key} to its absolute executable path."),
                    None,
                )
            })
    }
}

#[tool_router]
impl McpServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
            detector: SuiteDetector::new(),
        }
    }

    #[tool(
        description = "Inspect the Bake productivity suite, detecting which CLI utilities (todo, spaghetti, butternut, palmtree) are installed on the user's system, their versions, and paths."
    )]
    async fn bake_suite_info(
        &self,
        _params: Parameters<SuiteInfoRequest>,
    ) -> Result<CallToolResult, McpError> {
        tracing::info!("bake_suite_info: scanning system for suite binaries");
        let status = self.detector.detect_suite().await;
        tracing::info!(
            "bake_suite_info: detected {} / {} tools installed",
            status.installed_count,
            crate::detector::SUITE_TOOLS.len()
        );

        let json_str = serde_json::to_string_pretty(&status)
            .map_err(|e| McpError::internal_error(format!("Serialization error: {}", e), None))?;

        Ok(CallToolResult::success(vec![ContentBlock::text(json_str)]))
    }

    // ==========================================
    // Todo Tools
    // ==========================================

    #[tool(
        description = "Lists tasks from the active project list, personal device list, or aggregates across discovered project files, with rich query and negative filtering."
    )]
    async fn todo_list(
        &self,
        params: Parameters<TodoListRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .list(
                params.path.as_deref(),
                params.personal.unwrap_or(false),
                params.discover.unwrap_or(false),
                params.depth,
                params.incomplete_only.unwrap_or(false),
                params.complete_only.unwrap_or(false),
                params.tag.as_deref(),
                params.not_tag.as_deref(),
                params.search.as_deref(),
                params.page,
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Creates a new task with optional tags, attached files, and target list scope. Guarantees tag deduplication."
    )]
    async fn todo_add(
        &self,
        params: Parameters<TodoAddRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .add(
                &params.text,
                params.tags.as_deref(),
                params.files.as_deref(),
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Marks one or more tasks as completed. Supports explicit task IDs or bulk query-based selection."
    )]
    async fn todo_complete(
        &self,
        params: Parameters<TodoMutationRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .complete(
                params.task_ids.as_deref(),
                params.query_tag.as_deref(),
                params.query_not_tag.as_deref(),
                params.query_search.as_deref(),
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Marks one or more tasks as incomplete/pending. Supports explicit task IDs or bulk query-based selection."
    )]
    async fn todo_undo(
        &self,
        params: Parameters<TodoMutationRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .undo(
                params.task_ids.as_deref(),
                params.query_tag.as_deref(),
                params.query_not_tag.as_deref(),
                params.query_search.as_deref(),
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(description = "Deletes tasks by ID or by query matching.")]
    async fn todo_delete(
        &self,
        params: Parameters<TodoMutationRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .delete(
                params.task_ids.as_deref(),
                params.query_tag.as_deref(),
                params.query_not_tag.as_deref(),
                params.query_search.as_deref(),
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(description = "Adds or removes tags from existing tasks.")]
    async fn todo_tag_manage(
        &self,
        params: Parameters<TodoTagManageRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .tag_manage(
                &params.action,
                &params.tags,
                params.task_id,
                params.query_tag.as_deref(),
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(description = "Attaches or detaches file paths to/from a task.")]
    async fn todo_file_attach(
        &self,
        params: Parameters<TodoFileAttachRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .file_attach(
                &params.action,
                &params.files,
                params.task_id,
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Recursively discovers all my_todo.json files in the workspace tree with task metrics."
    )]
    async fn todo_discover(
        &self,
        params: Parameters<TodoDiscoverRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .discover(params.root_path.as_deref(), params.depth)
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(description = "Scans codebase source files for // TODO: comments to convert or review.")]
    async fn todo_scan(
        &self,
        params: Parameters<TodoScanRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter.scan(params.paths.as_deref()).await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Parses Markdown checklists (- [ ], - [x]) from documentation files and imports them into tasks."
    )]
    async fn todo_import(
        &self,
        params: Parameters<TodoImportRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("todo")?;
        let adapter = TodoAdapter::new(&bin);
        let res = adapter
            .import(
                &params.markdown_paths,
                params.path.as_deref(),
                params.personal.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    // ==========================================
    // Spaghetti Tools
    // ==========================================

    #[tool(
        description = "Lists code files for repository navigation. Scope by directory, depth, or language. Request direct local imports to trace dependencies, symbols to jump to definitions, or SLOC to compare file sizes."
    )]
    async fn spaghetti_tree(
        &self,
        params: Parameters<SpaghettiTreeRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("spaghetti")?;
        let adapter = SpaghettiAdapter::new(&bin);
        let res = adapter
            .tree(
                params.path.as_deref(),
                params.dep.unwrap_or(false),
                params.short.unwrap_or(false),
                params.loc.unwrap_or(false),
                params.symbols.unwrap_or(false),
                params.languages.as_deref(),
                params.extensions.as_deref(),
                params.include_extensions.as_deref(),
                params.max_depth,
                params.no_ignore.unwrap_or(false),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Ranks codebase files by physical SLOC, supporting language grouping or global flat tables with limit thresholds."
    )]
    async fn spaghetti_loc(
        &self,
        params: Parameters<SpaghettiLocRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("spaghetti")?;
        let adapter = SpaghettiAdapter::new(&bin);
        let res = adapter
            .loc(
                params.path.as_deref(),
                params.flat.unwrap_or(false),
                params.limit,
                params.languages.as_deref(),
                params.extensions.as_deref(),
                params.include_extensions.as_deref(),
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Runs the compiler-style architectural linter detecting orphan files, cyclic imports, god-files, and under-documented modules."
    )]
    async fn spaghetti_diagnostics(
        &self,
        params: Parameters<SpaghettiDiagRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("spaghetti")?;
        let adapter = SpaghettiAdapter::new(&bin);
        let res = adapter
            .diagnostics(
                params.path.as_deref(),
                params.wall.unwrap_or(false),
                params.warn_orphan.unwrap_or(false),
                params.warn_cycle.unwrap_or(false),
                params.warn_god.unwrap_or(false),
                params.god_loc_threshold,
                params.warn_doc.unwrap_or(false),
                params.doc_ratio_threshold,
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    // ==========================================
    // Butternut Tools
    // ==========================================

    #[tool(
        description = "Analyzes a local Git repository to extract commit frequency, daily contribution grids, and author streaks."
    )]
    async fn butternut_repo_activity(
        &self,
        params: Parameters<ButternutRepoRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("butternut")?;
        let adapter = ButternutAdapter::new(&bin);
        let res = adapter
            .repo_activity(
                params.path.as_deref(),
                params.author.as_deref(),
                params.me.unwrap_or(false),
                params.all_authors.unwrap_or(false),
                params.year,
                params.since.as_deref(),
                params.until.as_deref(),
                params.weeks,
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Fetches GitHub contribution calendars and streaks via the gh CLI GraphQL API."
    )]
    async fn butternut_github_activity(
        &self,
        params: Parameters<ButternutGitHubRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("butternut")?;
        let adapter = ButternutAdapter::new(&bin);
        let res = adapter
            .github_activity(
                params.username.as_deref(),
                params.year,
                params.since.as_deref(),
                params.until.as_deref(),
                params.weeks,
            )
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Fast status check for productivity agents to verify if the user's coding streak is active today, the current streak length, and today's commit count."
    )]
    async fn butternut_streak_status(
        &self,
        params: Parameters<ButternutStreakRequest>,
    ) -> Result<CallToolResult, McpError> {
        let params = params.0;
        let bin = self.require_bin("butternut")?;
        let adapter = ButternutAdapter::new(&bin);
        let res = adapter
            .streak_status(params.path.as_deref(), params.username.as_deref())
            .await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    // ==========================================
    // Palmtree Tools
    // ==========================================

    #[tool(
        description = "Retrieves active Pomodoro work/break durations, cycle counts, sound alerts, and wait preferences."
    )]
    async fn palm_get_config(
        &self,
        _params: Parameters<PalmEmptyRequest>,
    ) -> Result<CallToolResult, McpError> {
        let bin = self.require_bin("palmtree")?;
        let adapter = PalmtreeAdapter::new(&bin);
        let res = adapter.get_config().await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Retrieves available productivity ratios (Standard Pomodoro, DeskTime 52/17, Flow 90/20)."
    )]
    async fn palm_get_presets(
        &self,
        _params: Parameters<PalmEmptyRequest>,
    ) -> Result<CallToolResult, McpError> {
        let bin = self.require_bin("palmtree")?;
        let adapter = PalmtreeAdapter::new(&bin);
        let res = adapter.get_presets().await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }

    #[tool(
        description = "Resolves a todo task and returns one copyable command to start an interactive Palmtree session in the selected shell."
    )]
    async fn palm_prepare_task(
        &self,
        params: Parameters<PalmPrepareTaskRequest>,
    ) -> Result<CallToolResult, McpError> {
        let bin = self.require_bin("palmtree")?;
        let todo_bin = self.require_bin("todo")?;
        let adapter = PalmtreeAdapter::new(&bin);
        let res = adapter.prepare_task(&params.0, &todo_bin).await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(res)]))
    }
}

#[tool_handler]
impl ServerHandler for McpServer {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let cancellation = context.ct.clone();
        let call = self
            .tool_router
            .call(ToolCallContext::new(self, request, context));
        let result = tokio::select! {
            biased;
            _ = cancellation.cancelled() => {
                return Ok(CallToolResult::error(vec![ContentBlock::text("Tool call cancelled")]));
            }
            result = call => result,
        };
        match result {
            Err(McpError {
                data: Some(data), ..
            }) if data["code"] == COMMAND_TIMEOUT => Ok(CallToolResult::structured_error(data)),
            result => result,
        }
    }

    fn get_info(&self) -> rmcp::model::ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(ProtocolVersion::V_2025_06_18)
            .with_server_info(Implementation::new(
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "I manage the Bake Productivity Suite (todo, palmtree, spaghetti, butternut).
Start by running `bake_suite_info` to detect which CLI tools are installed and available on this machine."
                    .to_string(),
            )
    }

    async fn initialize(
        &self,
        _request: rmcp::model::InitializeRequestParams,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> anyhow::Result<InitializeResult, McpError> {
        Ok(self.get_info())
    }
}
