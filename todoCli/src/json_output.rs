use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct TaskJson {
    pub id: usize,
    pub text: String,
    pub completed: bool,
    pub tags: Vec<String>,
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct MutationJson {
    pub action: String,
    pub count: usize,
    pub tasks: Vec<TaskJson>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DiscoverJson {
    pub path: String,
    pub display_name: String,
    pub is_personal: bool,
    pub total_tasks: usize,
    pub incomplete_tasks: usize,
    pub completed_tasks: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct ScanJson {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub comment: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportJson {
    pub file: String,
    pub text: String,
    pub completed: bool,
}

pub fn print_json<T: Serialize + ?Sized>(value: &T) {
    match serde_json::to_string_pretty(value) {
        Ok(s) => println!("{}", s),
        Err(e) => eprintln!("Error serializing JSON output: {}", e),
    }
}
