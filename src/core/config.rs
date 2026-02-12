use clap::Parser;
use std::collections::HashMap;

#[derive(Parser, Debug, Clone)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// Name of the model to use
    #[arg(short, long, default_value = "qwen3:1.7b")]
    pub model: String,

    /// Ollama host URL
    #[arg(short = 'H', long, default_value = "http://localhost:11434")]
    pub host: String,

    /// Command to execute (non-interactive mode)
    #[arg(short, long)]
    pub command: Option<String>,
}

pub fn load_workflows() -> HashMap<String, String> {
    if let Ok(content) = std::fs::read_to_string("workflows.json") {
        if let Ok(workflows) = serde_json::from_str::<HashMap<String, String>>(&content) {
            return workflows;
        }
    }
    HashMap::new()
}

pub fn process_input(input: &str, workflows: &HashMap<String, String>) -> String {
    let parts: Vec<&str> = input.trim().splitn(2, char::is_whitespace).collect();
    if let Some(workflow_name) = parts.get(0) {
        if let Some(template) = workflows.get(*workflow_name) {
            let args = parts.get(1).unwrap_or(&"");
            return template.replace("{{args}}", args);
        }
    }
    input.to_string()
}
