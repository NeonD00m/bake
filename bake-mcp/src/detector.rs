use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const SUITE_TOOLS: &[&str] = &["todo", "spaghetti", "butternut", "palmtree"];

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolStatus {
    pub installed: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lookup_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SuiteStatus {
    pub installed_count: usize,
    pub tools: HashMap<String, ToolStatus>,
}

#[derive(Clone, Debug, Default)]
pub struct SuiteDetector;

impl SuiteDetector {
    pub fn new() -> Self {
        Self
    }

    pub fn find_binary(&self, name: &str) -> Result<Option<PathBuf>, String> {
        let env_key = override_key(name);
        if let Some(value) = env::var_os(&env_key) {
            let path = PathBuf::from(value);
            if is_executable(&path) {
                return Ok(Some(path));
            }
            return Err(format!(
                "{env_key} must point to an existing executable using an absolute path. Got: {}",
                path.display()
            ));
        }

        let exe_name = format!("{name}{}", env::consts::EXE_SUFFIX);
        let server = env::current_exe().ok();
        let server_dir = server.as_deref().and_then(Path::parent);
        if let Some(candidate) = server_dir
            .map(|dir| dir.join(&exe_name))
            .filter(|p| is_executable(p))
        {
            return Ok(Some(candidate));
        }

        if let Some(path) = find_on_path(name) {
            return Ok(Some(path));
        }

        if env::var("BAKE_DEV_LOOKUP").as_deref() == Ok("1") {
            let current_dir = env::current_dir().ok();
            return Ok(find_workspace_binary(
                name,
                &exe_name,
                current_dir.as_deref(),
                server_dir,
            ));
        }

        Ok(None)
    }

    /// Probe a tool's version by running `<bin> --version`
    pub fn probe_version(&self, path: &PathBuf) -> Option<String> {
        let mut cmd = Command::new(path);
        cmd.arg("--version");

        // Execute with timeout / output inspection
        let output = cmd.output().ok()?;
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let first_line = stdout.lines().next()?.trim();
            if !first_line.is_empty() {
                return Some(first_line.to_string());
            }
        }
        None
    }

    /// Detect the entire Bake productivity suite status
    pub fn detect_suite(&self) -> SuiteStatus {
        let mut tools = HashMap::new();
        let mut installed_count = 0;

        for &tool_name in SUITE_TOOLS {
            let (path, lookup_error) = match self.find_binary(tool_name) {
                Ok(path) => (path, None),
                Err(error) => (None, Some(error)),
            };
            if let Some(path) = path {
                let version = self.probe_version(&path);
                installed_count += 1;
                tools.insert(
                    tool_name.to_string(),
                    ToolStatus {
                        installed: true,
                        version,
                        path: Some(path.to_string_lossy().to_string()),
                        lookup_error: None,
                    },
                );
            } else {
                tools.insert(
                    tool_name.to_string(),
                    ToolStatus {
                        installed: false,
                        version: None,
                        path: None,
                        lookup_error,
                    },
                );
            }
        }

        SuiteStatus {
            installed_count,
            tools,
        }
    }
}

pub fn override_key(name: &str) -> String {
    format!("BAKE_{}_BIN", name.to_uppercase())
}

fn is_executable(path: &Path) -> bool {
    path.is_absolute()
        && path.is_file()
        && which::which_in(path, None::<&str>, Path::new("")).is_ok_and(|found| {
            found == path
                || (cfg!(windows)
                    && found.canonicalize().is_ok_and(|canonical| {
                        path.canonicalize()
                            .is_ok_and(|requested| requested == canonical)
                    }))
        })
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let absolute_dirs =
        env::join_paths(env::split_paths(&path).filter(|dir| dir.is_absolute())).ok()?;
    which::which_in_global(name, Some(absolute_dirs))
        .ok()?
        .find(|path| path.is_absolute() && path.is_file())
}

fn find_workspace_binary(
    name: &str,
    exe_name: &str,
    current_dir: Option<&Path>,
    server_dir: Option<&Path>,
) -> Option<PathBuf> {
    let crate_dir = if name == "todo" { "todoCli" } else { name };
    current_dir
        .into_iter()
        .map(|dir| dir.join(exe_name))
        .chain(
            current_dir
                .into_iter()
                .chain(server_dir)
                .flat_map(Path::ancestors)
                .flat_map(|root| {
                    [root.join("target"), root.join(crate_dir).join("target")]
                        .into_iter()
                        .flat_map(|target| [target.join("debug"), target.join("release")])
                        .map(|dir| dir.join(exe_name))
                }),
        )
        .find(|path| is_executable(path))
}
