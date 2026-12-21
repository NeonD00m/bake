use super::run_cli_command;
use crate::tools::todo_tools::{TodoFileAction, TodoTagAction};
use rmcp::ErrorData as McpError;
use std::path::Path;

pub struct TodoAdapter<'a> {
    pub bin_path: &'a Path,
}

impl<'a> TodoAdapter<'a> {
    pub fn new(bin_path: &'a Path) -> Self {
        Self { bin_path }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn list(
        &self,
        path: Option<&str>,
        personal: bool,
        discover: bool,
        depth: Option<u32>,
        incomplete_only: bool,
        complete_only: bool,
        tag: Option<&str>,
        not_tag: Option<&str>,
        search: Option<&str>,
        page: Option<u32>,
    ) -> Result<String, McpError> {
        let mut args = vec!["list", "--json"];
        let page_str;
        let depth_str;

        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }
        if discover {
            args.push("-d");
        }
        if let Some(d) = depth {
            args.push("--depth");
            depth_str = d.to_string();
            args.push(&depth_str);
        }
        if incomplete_only {
            args.push("-i");
        }
        if complete_only {
            args.push("-c");
        }
        if let Some(t) = tag {
            args.push("-t");
            args.push(t);
        }
        if let Some(nt) = not_tag {
            args.push("--not");
            args.push(nt);
        }
        if let Some(s) = search {
            args.push("-s");
            args.push(s);
        }
        if let Some(pg) = page {
            args.push("--page");
            page_str = pg.to_string();
            args.push(&page_str);
        }

        run_cli_command(self.bin_path, &args, 10).await
    }

    pub async fn add(
        &self,
        text: &str,
        tags: Option<&[String]>,
        files: Option<&[String]>,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        let mut args = vec!["new", text, "--json"];

        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }
        if let Some(tag_list) = tags {
            for t in tag_list {
                args.push("-t");
                args.push(t);
            }
        }
        if let Some(file_list) = files {
            for f in file_list {
                args.push("-a");
                args.push(f);
            }
        }

        run_cli_command(self.bin_path, &args, 5).await
    }

    pub async fn complete(
        &self,
        task_ids: Option<&[usize]>,
        query_tag: Option<&str>,
        query_not_tag: Option<&str>,
        query_search: Option<&str>,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        self.mutation(
            "complete",
            task_ids,
            query_tag,
            query_not_tag,
            query_search,
            path,
            personal,
        )
        .await
    }

    pub async fn undo(
        &self,
        task_ids: Option<&[usize]>,
        query_tag: Option<&str>,
        query_not_tag: Option<&str>,
        query_search: Option<&str>,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        self.mutation(
            "undo",
            task_ids,
            query_tag,
            query_not_tag,
            query_search,
            path,
            personal,
        )
        .await
    }

    pub async fn delete(
        &self,
        task_ids: Option<&[usize]>,
        query_tag: Option<&str>,
        query_not_tag: Option<&str>,
        query_search: Option<&str>,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        self.mutation(
            "delete",
            task_ids,
            query_tag,
            query_not_tag,
            query_search,
            path,
            personal,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn mutation(
        &self,
        subcmd: &str,
        task_ids: Option<&[usize]>,
        query_tag: Option<&str>,
        query_not_tag: Option<&str>,
        query_search: Option<&str>,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        let mut args = vec![subcmd, "--json"];
        let id_strs: Vec<String>;

        if let Some(ids) = task_ids {
            id_strs = ids.iter().map(|id| id.to_string()).collect();
            for s in &id_strs {
                args.push(s);
            }
        }
        if query_tag.is_some() || query_not_tag.is_some() || query_search.is_some() {
            args.push("-q");
            if let Some(t) = query_tag {
                args.push("-t");
                args.push(t);
            }
            if let Some(nt) = query_not_tag {
                args.push("--not");
                args.push(nt);
            }
            if let Some(s) = query_search {
                args.push("-s");
                args.push(s);
            }
        }
        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }

        run_cli_command(self.bin_path, &args, 5).await
    }

    pub async fn discover(
        &self,
        root_path: Option<&str>,
        depth: Option<u32>,
    ) -> Result<String, McpError> {
        let mut args = vec!["discover", "--json"];
        let depth_str;

        if let Some(p) = root_path {
            args.push("-p");
            args.push(p);
        }
        if let Some(d) = depth {
            args.push("--depth");
            depth_str = d.to_string();
            args.push(&depth_str);
        }

        run_cli_command(self.bin_path, &args, 10).await
    }

    pub async fn scan(&self, paths: Option<&[String]>) -> Result<String, McpError> {
        let mut args = vec!["scan", "--json"];

        if let Some(p_list) = paths {
            for p in p_list {
                args.push(p);
            }
        }

        run_cli_command(self.bin_path, &args, 15).await
    }

    pub async fn import(
        &self,
        markdown_paths: &[String],
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        let mut args = vec!["import", "--apply", "--json"];

        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }
        for md in markdown_paths {
            args.push(md);
        }

        run_cli_command(self.bin_path, &args, 10).await
    }

    pub async fn tag_manage(
        &self,
        action: TodoTagAction,
        tags: &[String],
        task_id: Option<usize>,
        query_tag: Option<&str>,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        let command = match action {
            TodoTagAction::Add => "add",
            TodoTagAction::Remove => "remove",
        };
        let mut args = vec![command, "--json"];
        let id_str;

        if let Some(id) = task_id {
            id_str = id.to_string();
            args.push(&id_str);
        }
        for t in tags {
            args.push(t);
        }
        if let Some(qt) = query_tag {
            args.push("-q");
            args.push("-t");
            args.push(qt);
        }
        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }

        run_cli_command(self.bin_path, &args, 5).await
    }

    pub async fn file_attach(
        &self,
        action: TodoFileAction,
        files: &[String],
        task_id: usize,
        path: Option<&str>,
        personal: bool,
    ) -> Result<String, McpError> {
        let command = match action {
            TodoFileAction::Attach => "attach",
            TodoFileAction::Detach => "detach",
        };
        let mut args = vec![command, "--json"];
        let id_str = task_id.to_string();
        args.push(&id_str);

        for f in files {
            args.push(f);
        }
        if let Some(p) = path {
            args.push("-p");
            args.push(p);
        }
        if personal {
            args.push("--personal");
        }

        run_cli_command(self.bin_path, &args, 5).await
    }
}
