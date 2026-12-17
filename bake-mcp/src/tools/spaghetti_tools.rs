use crate::tools::nullable_to_anyof;
use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct SpaghettiTreeRequest {
    /// Directory to scan. Defaults to the server's working directory.
    pub path: Option<String>,
    /// Include direct, resolved local imports as relative paths, plus import counts.
    pub dep: Option<bool>,
    /// Keep scan-relative paths and omit the redundant path field.
    pub short: Option<bool>,
    /// Include source line counts for each file.
    pub loc: Option<bool>,
    /// Include symbol names, kinds, and one-based source line numbers.
    pub symbols: Option<bool>,
    pub languages: Option<Vec<String>>,
    pub extensions: Option<Vec<String>>,
    pub include_extensions: Option<Vec<String>>,
    /// Limit directory depth. A value of 0 scans only files in the requested directory.
    pub max_depth: Option<u32>,
    pub no_ignore: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(transform = nullable_to_anyof)]
pub struct SpaghettiLocRequest {
    pub path: Option<String>,
    /// Use a single global ranking. Defaults to grouping by language.
    pub flat: Option<bool>,
    /// Limit files per language group, or across the global ranking when flat is true.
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
