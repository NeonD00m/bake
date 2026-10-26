use crate::tools::nullable_to_anyof;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct SpaghettiTreeRequest {
    pub path: Option<String>,
    pub dep: Option<bool>,
    pub short: Option<bool>,
    pub loc: Option<bool>,
    pub symbols: Option<bool>,
    pub languages: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
    pub include_extensions: Option<Vec<String>>,
    pub max_depth: Option<u32>,
    pub no_ignore: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct SpaghettiLocRequest {
    pub path: Option<String>,
    pub flat: Option<bool>,
    pub limit: Option<usize>,
    pub languages: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
    pub include_extensions: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct SpaghettiDiagRequest {
    pub path: Option<String>,
    pub wall: Option<bool>,
    pub warn_orphan: Option<bool>,
    pub warn_cycle: Option<bool>,
    pub warn_god: Option<bool>,
    pub god_loc_threshold: Option<usize>,
    pub warn_doc: Option<bool>,
    pub doc_ratio_threshold: Option<f32>,
}
