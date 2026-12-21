use crate::tools::nullable_to_anyof;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct ButternutRepoRequest {
    pub path: Option<String>,
    pub author: Option<String>,
    pub me: Option<bool>,
    pub all_authors: Option<bool>,
    pub year: Option<i32>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub weeks: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct ButternutGitHubRequest {
    pub username: Option<String>,
    pub year: Option<i32>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub weeks: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct ButternutStreakRequest {
    pub path: Option<String>,
    pub username: Option<String>,
}
