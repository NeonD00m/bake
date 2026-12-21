use super::run_cli_command;
use rmcp::ErrorData as McpError;
use std::path::Path;

pub struct SpaghettiAdapter<'a> {
    pub bin_path: &'a Path,
}

impl<'a> SpaghettiAdapter<'a> {
    pub fn new(bin_path: &'a Path) -> Self {
        Self { bin_path }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn tree(
        &self,
        path: Option<&str>,
        dep: bool,
        short: bool,
        loc: bool,
        symbols: bool,
        languages: Option<&[String]>,
        extensions: Option<&[String]>,
        include_extensions: Option<&[String]>,
        max_depth: Option<u32>,
        no_ignore: bool,
    ) -> Result<String, McpError> {
        let mut args = vec!["tree", "--json"];
        let depth_str;

        if let Some(p) = path {
            args.push(p);
        }
        if dep {
            args.push("--dep");
        }
        if short {
            args.push("--short");
        }
        if loc {
            args.push("--loc");
        }
        if symbols {
            args.push("--symbols");
        }
        if no_ignore {
            args.push("--no-ignore");
        }
        if let Some(d) = max_depth {
            args.push("--depth");
            depth_str = d.to_string();
            args.push(&depth_str);
        }
        if let Some(langs) = languages {
            for l in langs {
                args.push("-l");
                args.push(l);
            }
        }
        if let Some(exts) = extensions {
            for e in exts {
                args.push("-e");
                args.push(e);
            }
        }
        if let Some(inc) = include_extensions {
            for ie in inc {
                args.push("--include");
                args.push(ie);
            }
        }

        run_cli_command(self.bin_path, &args, 15).await
    }

    pub async fn loc(
        &self,
        path: Option<&str>,
        flat: bool,
        limit: Option<usize>,
        languages: Option<&[String]>,
        extensions: Option<&[String]>,
        include_extensions: Option<&[String]>,
    ) -> Result<String, McpError> {
        let mut args = vec!["loc", "--json"];
        let limit_str;

        if let Some(p) = path {
            args.push(p);
        }
        if flat {
            args.push("--flat");
        }
        if let Some(lim) = limit {
            args.push("--limit");
            limit_str = lim.to_string();
            args.push(&limit_str);
        }
        if let Some(langs) = languages {
            for l in langs {
                args.push("-l");
                args.push(l);
            }
        }
        if let Some(exts) = extensions {
            for e in exts {
                args.push("-e");
                args.push(e);
            }
        }
        if let Some(inc) = include_extensions {
            for ie in inc {
                args.push("--include");
                args.push(ie);
            }
        }

        run_cli_command(self.bin_path, &args, 10).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn diagnostics(
        &self,
        path: Option<&str>,
        wall: bool,
        warn_orphan: bool,
        warn_cycle: bool,
        warn_god: bool,
        god_loc_threshold: Option<usize>,
        warn_doc: bool,
        doc_ratio_threshold: Option<f32>,
    ) -> Result<String, McpError> {
        let mut args = vec!["diag", "--json"];
        let god_str;
        let doc_str;

        if let Some(p) = path {
            args.push(p);
        }
        if wall {
            args.push("-Wall");
        }
        if warn_orphan {
            args.push("-Worphan");
        }
        if warn_cycle {
            args.push("-Wcycle");
        }
        if warn_god {
            args.push("-Wgod");
        }
        if let Some(g) = god_loc_threshold {
            args.push("--god-loc");
            god_str = g.to_string();
            args.push(&god_str);
        }
        if warn_doc {
            args.push("-Wdoc");
        }
        if let Some(dr) = doc_ratio_threshold {
            args.push("--doc-ratio");
            doc_str = dr.to_string();
            args.push(&doc_str);
        }

        run_cli_command(self.bin_path, &args, 15).await
    }
}
