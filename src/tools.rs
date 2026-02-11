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
                description: "List files and directories in a given path.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The directory path to list. Defaults to current directory if empty."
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
                description: "Remove a file from the filesystem.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "The path to the file to remove."
                        }
                    },
                    "required": ["path"]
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
        "remove_file" => {
            let path_str = args
                .get("path")
                .and_then(|v| v.as_str())
                .ok_or("Missing path argument")?;

            let path = Path::new(path_str);

            if let Err(e) = fs::remove_file(path) {
                if e.kind() == std::io::ErrorKind::NotFound {
                    // Try to find file with extension if exact path not found
                    if let Some(parent) = path.parent() {
                        // If parent is empty (relative path), use current dir
                        let parent = if parent.as_os_str().is_empty() {
                            Path::new(".")
                        } else {
                            parent
                        };

                        if let Some(stem) = path.file_stem() {
                            let mut candidates = Vec::new();
                            if let Ok(entries) = fs::read_dir(parent) {
                                for entry in entries {
                                    if let Ok(entry) = entry {
                                        let p = entry.path();
                                        if p.is_file() && p.file_stem() == Some(stem) {
                                            candidates.push(p);
                                        }
                                    }
                                }
                            }

                            if candidates.len() == 1 {
                                let target = &candidates[0];
                                return fs::remove_file(target)
                                    .map(|_| format!("File removed successfully: {:?}", target))
                                    .map_err(|e| {
                                        format!("Failed to remove file '{:?}': {}", target, e)
                                    });
                            } else if candidates.len() > 1 {
                                let names: Vec<String> = candidates
                                    .iter()
                                    .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                                    .collect();
                                return Err(format!(
                                    "Ambiguous file name '{}'. Found multiple matches: {:?}",
                                    path_str, names
                                ));
                            }
                        }
                    }
                }

                // Return original error if lookup failed or other error occurred
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    Err(format!("Permission denied removing file '{}'.", path_str))
                } else {
                    Err(format!("Failed to remove file: {}", e))
                }
            } else {
                Ok("File removed successfully".to_string())
            }
        }
        _ => Err(format!("Unknown tool: {}", name)),
    }
}
