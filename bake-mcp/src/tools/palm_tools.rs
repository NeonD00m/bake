use crate::tools::nullable_to_anyof;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
pub struct PalmEmptyRequest {}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct PalmPrepareTaskRequest {
    pub task_id: usize,
    pub path: Option<String>,
    pub personal: Option<bool>,
}
