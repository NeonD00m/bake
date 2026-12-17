use crate::tools::nullable_to_anyof;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
pub struct PalmEmptyRequest {}

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PalmShell {
    Powershell,
    Sh,
}

impl Default for PalmShell {
    fn default() -> Self {
        if cfg!(windows) {
            Self::Powershell
        } else {
            Self::Sh
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct PalmPrepareTaskRequest {
    pub task_id: usize,
    pub path: Option<String>,
    pub personal: Option<bool>,
    /// Shell where the command will be pasted. Defaults to PowerShell on Windows and sh on Unix.
    pub shell: Option<PalmShell>,
}
