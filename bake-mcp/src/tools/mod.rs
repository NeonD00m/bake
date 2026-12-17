pub mod butternut_tools;
pub mod palm_tools;
pub mod spaghetti_tools;
pub mod todo_tools;

/// Schema transform: converts `"type": ["T", "null"]` arrays into
/// `"anyOf": [{"type": "T"}, {"type": "null"}]` branches on each property.
///
/// Many MCP clients only accept `type` as a single string and will reject or
/// silently drop the constraint when it's an array. Using `anyOf` is the
/// portable way to express nullable types in JSON Schema 2020-12.
pub fn nullable_to_anyof(schema: &mut schemars::Schema) {
    if let Some(obj) = schema.as_object_mut()
        && let Some(props) = obj.get_mut("properties")
        && let Some(props_map) = props.as_object_mut()
    {
        for (_key, prop_schema) in props_map.iter_mut() {
            if let Some(prop_obj) = prop_schema.as_object_mut()
                && let Some(type_val) = prop_obj.remove("type")
            {
                if let Some(type_arr) = type_val.as_array() {
                    let mut branches: Vec<serde_json::Value> = Vec::new();
                    for t in type_arr {
                        if t.as_str() == Some("null") {
                            branches.push(serde_json::json!({"type": "null"}));
                        } else {
                            let mut branch = prop_obj.clone();
                            branch.insert("type".to_string(), t.clone());
                            branch.remove("anyOf");
                            branches.push(serde_json::Value::Object(branch));
                        }
                    }
                    prop_obj.remove("format");
                    prop_obj.remove("minimum");
                    prop_obj.remove("maximum");
                    prop_obj.insert("anyOf".to_string(), serde_json::Value::Array(branches));
                } else {
                    prop_obj.insert("type".to_string(), type_val);
                }
            }
        }
    }
}
