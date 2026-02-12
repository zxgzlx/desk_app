use fuzzy_matcher::FuzzyMatcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ToolDefinition {
    pub type_: String,
    pub function: FunctionDefinition,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FunctionDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

pub fn get_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            type_: "function".to_string(),
            function: FunctionDefinition {
                name: "execute_command".to_string(),
                description: "Execute a shell command on the local machine. Use with caution."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "command": {
                            "type": "string",
                            "description": "The command to execute (e.g., 'dir', 'type file.txt')."
                        }
                    },
                    "required": ["command"]
                }),
            },
        },
        ToolDefinition {
            type_: "function".to_string(),
            function: FunctionDefinition {
                name: "read_file".to_string(),
                description: "Read the contents of a file.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The path to the file to read."
                        }
                    },
                    "required": ["path"]
                }),
            },
        },
        ToolDefinition {
            type_: "function".to_string(),
            function: FunctionDefinition {
                name: "write_file".to_string(),
                description: "Write content to a file. Creates the file if it doesn't exist."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The path to the file to write."
                        },
                        "content": {
                            "type": "string",
                            "description": "The content to write to the file."
                        }
                    },
                    "required": ["path", "content"]
                }),
            },
        },
        ToolDefinition {
            type_: "function".to_string(),
            function: FunctionDefinition {
                name: "list_dir".to_string(),
                description:
                    "List files and directories. Supports glob patterns (e.g., 'src/**/*.rs')."
                        .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The directory path or glob pattern to list. Defaults to current directory if empty."
                        }
                    },
                    "required": ["path"]
                }),
            },
        },
        ToolDefinition {
            type_: "function".to_string(),
            function: FunctionDefinition {
                name: "remove_file".to_string(),
                description:
                    "Remove a file. Supports fuzzy matching if the exact file is not found."
                        .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The path to the file to remove. If not found, attempts fuzzy matching on the filename."
                        }
                    },
                    "required": ["path"]
                }),
            },
        },
        ToolDefinition {
            type_: "function".to_string(),
            function: FunctionDefinition {
                name: "generate_player_data".to_string(),
                description: "Generate player data JSON with the provided values.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "player_id": {
                            "type": "integer",
                            "description": "The unique ID of the player."
                        },
                        "name": {
                            "type": "string",
                            "description": "The name of the player."
                        },
                        "hp": {
                            "type": "integer",
                            "description": "The hit points (HP) of the player."
                        }
                    },
                    "required": ["player_id", "name", "hp"]
                }),
            },
        },
    ]
}

pub fn execute_tool(name: &str, args: &Value) -> Result<String, String> {
    let args = if let Some(args_str) = args.as_str() {
        if let Ok(parsed) = serde_json::from_str::<Value>(args_str) {
            parsed
        } else {
            // If it's a string but not JSON, maybe it's just a string value?
            // But for tool args which are objects, this is unlikely to be valid unless the tool expects a string.
            // We'll keep it as is if parsing fails, or return error?
            // Best to just try parsing, if fail, assume it's the value itself?
            // Actually, the original args is a Value::String.
            args.clone()
        }
    } else {
        args.clone()
    };

    match name {
        "execute_command" => {
            let cmd_str = args
                .get("command")
                .and_then(|v| v.as_str())
                .ok_or("Missing command argument")?;

            let output = if cfg!(target_os = "windows") {
                Command::new("powershell")
                    .args(["-Command", cmd_str])
                    .output()
            } else {
                Command::new("sh").arg("-c").arg(cmd_str).output()
            };

            match output {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout);
                    let stderr = String::from_utf8_lossy(&o.stderr);
                    Ok(format!("Stdout:\n{}\nStderr:\n{}", stdout, stderr))
                }
                Err(e) => Err(format!("Failed to execute command: {}", e)),
            }
        }
        "read_file" => {
            let path_str = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or("Missing path argument")?;
            fs::read_to_string(path_str).map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    format!("Permission denied reading file '{}'. Try running as Administrator or checking file permissions.", path_str)
                } else {
                    format!("Failed to read file: {}", e)
                }
            })
        }
        "write_file" => {
            let path_str = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or("Missing path argument")?;
            let content = args
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or("Missing content argument")?;
            fs::write(path_str, content)
                .map_err(|e| {
                    if e.kind() == std::io::ErrorKind::PermissionDenied {
                         format!("Permission denied writing file '{}'. Try running as Administrator or checking if the file is read-only or in a protected directory.", path_str)
                    } else {
                        format!("Failed to write file: {}", e)
                    }
                })
                .map(|_| "File written successfully".to_string())
        }
        "list_dir" => {
            let path_str = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");

            // Check if path contains glob pattern chars
            if path_str.contains('*') || path_str.contains('?') {
                let mut entries_str = String::new();
                match glob::glob(path_str) {
                    Ok(paths) => {
                        for entry in paths {
                            if let Ok(path) = entry {
                                let file_name_lossy =
                                    path.file_name().unwrap_or_default().to_string_lossy();
                                let type_str = if path.is_dir() { "DIR" } else { "FILE" };
                                entries_str
                                    .push_str(&format!("{} - {}\n", type_str, file_name_lossy));
                            }
                        }
                        if entries_str.is_empty() {
                            Ok("No matches found.".to_string())
                        } else {
                            Ok(entries_str)
                        }
                    }
                    Err(e) => Err(format!("Failed to read glob pattern: {}", e)),
                }
            } else {
                let path = Path::new(path_str);
                if !path.exists() {
                    return Err(format!("Path does not exist: {}", path_str));
                }

                let mut entries_str = String::new();
                if let Ok(entries) = fs::read_dir(path) {
                    for entry in entries {
                        if let Ok(entry) = entry {
                            let file_name = entry.file_name();
                            let file_name_lossy = file_name.to_string_lossy();
                            let file_type = entry.file_type().ok();
                            let type_str = if let Some(ft) = file_type {
                                if ft.is_dir() { "DIR" } else { "FILE" }
                            } else {
                                "UNKNOWN"
                            };
                            entries_str.push_str(&format!("{} - {}\n", type_str, file_name_lossy));
                        }
                    }
                    Ok(entries_str)
                } else {
                    Err(format!("Failed to read directory: {}", path_str))
                }
            }
        }
        "remove_file" => {
            let path_str = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or("Missing path argument")?;

            let path = Path::new(path_str);

            // 1. Try exact removal first
            // 1. Try exact removal first
            match fs::remove_file(path) {
                Ok(_) => return Ok("File removed successfully".to_string()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    // Start fuzzy matching logic below
                }
                Err(e) => return Err(format!("Failed to remove file: {}", e)),
            }

            // 2. Fuzzy matching if not found
            if let Some(parent) = path.parent() {
                let parent = if parent.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    parent
                };

                let query = path.file_name().unwrap_or_default().to_string_lossy();
                let matcher = fuzzy_matcher::skim::SkimMatcherV2::default();

                let mut candidates = Vec::new();
                if let Ok(entries) = fs::read_dir(parent) {
                    for entry in entries {
                        if let Ok(entry) = entry {
                            let p = entry.path();
                            if p.is_file() {
                                let name = p.file_name().unwrap().to_string_lossy();
                                if let Some(score) = matcher.fuzzy_match(&name, &query) {
                                    println!(
                                        "[DEBUG] Candidate: '{}', Score: {}, Query: '{}'",
                                        name, score, query
                                    );
                                    if score > 40 {
                                        // Threshold
                                        candidates.push((p, score));
                                    }
                                }
                            }
                        }
                    }
                }

                // Sort by score descending
                candidates.sort_by(|a, b| b.1.cmp(&a.1));

                if candidates.is_empty() {
                    return Err(format!(
                        "File '{}' not found, and no similar files were found in {:?}",
                        path_str, parent
                    ));
                } else if candidates.len() == 1
                    || candidates[0].1 > candidates.get(1).map(|c| c.1 + 20).unwrap_or(0)
                {
                    // Single clear winner
                    let target = &candidates[0].0;
                    return fs::remove_file(target)
                        .map(|_| {
                            format!(
                                "File removed successfully (fuzzy match: {:?})",
                                target.file_name().unwrap()
                            )
                        })
                        .map_err(|e| format!("Failed to remove file '{:?}': {}", target, e));
                } else {
                    // Ambiguous
                    let names: Vec<String> = candidates
                        .iter()
                        .take(5)
                        .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
                        .collect();
                    return Err(format!(
                        "Ambiguous file name '{}'. Did you mean one of these?: {:?}",
                        path_str, names
                    ));
                }
            }

            Err(format!("File '{}' not found.", path_str))
        }
        "generate_player_data" => {
            let player_id = args
                .get("player_id")
                .and_then(|v| v.as_i64())
                .ok_or("Missing player_id argument")?;
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or("Missing name argument")?;
            let hp = args
                .get("hp")
                .and_then(|v| v.as_i64())
                .ok_or("Missing hp argument")?;

            let json_output = serde_json::json!({
                "PlayerId": player_id,
                "Name": name,
                "Hp": hp
            });

            Ok(json_output.to_string())
        }
        _ => Err(format!("Unknown tool: {}", name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_generate_player_data() {
        let args = json!({
            "player_id": 123,
            "name": "Hero",
            "hp": 100
        });
        // We need to pass the arguments wrapped, similar to how execute_tool expects them
        // execute_tool takes &Value. If args is a JSON object, it's fine.
        let result = execute_tool("generate_player_data", &args).unwrap();
        // The result is a JSON string.
        let parsed: Value = serde_json::from_str(&result).unwrap();

        assert_eq!(parsed["PlayerId"], 123);
        assert_eq!(parsed["Name"], "Hero");
        assert_eq!(parsed["Hp"], 100);
    }
}
