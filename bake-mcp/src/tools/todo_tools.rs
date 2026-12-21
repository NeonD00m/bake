use crate::tools::nullable_to_anyof;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoListRequest {
    pub path: Option<String>,
    pub personal: Option<bool>,
    pub discover: Option<bool>,
    pub depth: Option<u32>,
    pub incomplete_only: Option<bool>,
    pub complete_only: Option<bool>,
    pub tag: Option<String>,
    pub not_tag: Option<String>,
    pub search: Option<String>,
    pub page: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoAddRequest {
    pub text: String,
    pub tags: Option<Vec<String>>,
    pub files: Option<Vec<String>>,
    pub personal: Option<bool>,
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoMutationRequest {
    pub task_ids: Option<Vec<usize>>,
    pub query_tag: Option<String>,
    pub query_not_tag: Option<String>,
    pub query_search: Option<String>,
    pub personal: Option<bool>,
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TodoTagAction {
    Add,
    Remove,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoTagManageRequest {
    pub action: TodoTagAction,
    pub tags: Vec<String>,
    pub task_id: Option<usize>,
    pub query_tag: Option<String>,
    pub personal: Option<bool>,
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TodoFileAction {
    Attach,
    Detach,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoFileAttachRequest {
    pub action: TodoFileAction,
    pub files: Vec<String>,
    pub task_id: usize,
    pub personal: Option<bool>,
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoDiscoverRequest {
    pub root_path: Option<String>,
    pub depth: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoScanRequest {
    pub paths: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct TodoImportRequest {
    pub markdown_paths: Vec<String>,
    pub personal: Option<bool>,
    pub path: Option<String>,
}
