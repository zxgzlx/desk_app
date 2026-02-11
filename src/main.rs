mod ollama;
mod tools;

use crate::ollama::{Message, OllamaClient};
use crate::tools::{execute_tool, get_tools};
use colored::*;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

use regex::Regex;
use time::macros::offset;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::time::OffsetTime;
use clap::Parser;
use std::collections::HashMap;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Name of the model to use
    #[arg(short, long, default_value = "qwen3:1.7b")]
    model: String,

    /// Ollama host URL
    #[arg(short = 'H', long, default_value = "http://localhost:11434")]
    host: String,

    /// Command to execute (non-interactive mode)
    #[arg(short, long)]
    command: Option<String>,
}

fn load_workflows() -> HashMap<String, String> {
    if let Ok(content) = std::fs::read_to_string("workflows.json") {
        if let Ok(workflows) = serde_json::from_str::<HashMap<String, String>>(&content) {
            return workflows;
        }
    }
    HashMap::new()
}

fn process_input(input: &str, workflows: &HashMap<String, String>) -> String {
    let parts: Vec<&str> = input.trim().splitn(2, char::is_whitespace).collect();
    if let Some(workflow_name) = parts.get(0) {
        if let Some(template) = workflows.get(*workflow_name) {
            let args = parts.get(1).unwrap_or(&"");
            return template.replace("{{args}}", args);
        }
    }
    input.to_string()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file_appender = RollingFileAppender::new(Rotation::NEVER, ".", "desk_app.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    let timer = OffsetTime::new(
        offset!(+8),
        time::format_description::parse("[year]-[month]-[day] [hour]:[minute]:[second]")?,
    );

    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false)
                .with_timer(timer),
        )
        .init();

    let cli = Cli::parse();

    let client = OllamaClient::new(
        cli.host,
        cli.model,
    );
    let tools = get_tools();
    let workflows = load_workflows();

    // Non-interactive mode
    if let Some(cmd) = cli.command {
        let processed_cmd = process_input(&cmd, &workflows);
        println!("{}", format!("Executing command: {}", processed_cmd).blue().bold());
        
        let mut messages = vec![
            Message {
                role: "system".to_string(),
                content: Some("You are a helpful local desktop assistant. You have access to tools to execute commands and manipulate files. Use them when necessary.".to_string()),
                tool_calls: None,
            },
            Message {
                role: "user".to_string(),
                content: Some(processed_cmd),
                tool_calls: None,
            }
        ];

        // Process single command lifecycle (similar to REPL inner loop but once)
         loop {
            match client.chat(messages.clone(), tools.clone()).await {
                Ok(response_msg) => {
                    if let Some(content) = &response_msg.content {
                        let re = Regex::new(r"(?s)<think>.*?</think>").unwrap();
                        let clean_content = re.replace_all(content, "").trim().to_string();
                        if !clean_content.is_empty() {
                            println!("{}", clean_content);
                        }
                    }
                    messages.push(response_msg.clone());

                    if let Some(tool_calls) = &response_msg.tool_calls {
                        if tool_calls.is_empty() { break; }
                        for tool_call in tool_calls {
                            let function_name = &tool_call.function.name;
                            let args = &tool_call.function.arguments;
                            println!("{}", format!("[executing tool: {}]", function_name).yellow());
                            let output = match execute_tool(function_name, args) {
                                Ok(result) => result,
                                Err(err) => format!("Error executing tool: {}", err),
                            };
                            messages.push(Message {
                                role: "tool".to_string(),
                                content: Some(output),
                                tool_calls: None,
                            });
                        }
                    } else {
                        break;
                    }
                }
                Err(e) => {
                    println!("{}", format!("Error: {}", e).red());
                    break;
                }
            }
        }
        return Ok(());
    }

    let mut rl = DefaultEditor::new()?;
    if let Err(_) = rl.load_history("history.txt") {
        println!("No previous history.");
    }

    let mut messages: Vec<Message> = Vec::new();

    // Try to load existing chat context
    if let Ok(context_file) = std::fs::read_to_string("chat_context.json") {
        if let Ok(loaded_messages) = serde_json::from_str(&context_file) {
            messages = loaded_messages;
            println!("Loaded previous chat context.");
        }
    }

    if messages.is_empty() {
        messages.push(Message {
            role: "system".to_string(),
            content: Some("You are a helpful local desktop assistant. You have access to tools to execute commands and manipulate files. Use them when necessary.".to_string()),
            tool_calls: None,
            
        });
    }

    println!(
        "{}",
        "Welcome to Local Desktop Assistant (powered by Qwen 3)!"
        .green()
        .bold()
    );
     if !workflows.is_empty() {
        println!("Loaded custom workflows: {:?}", workflows.keys());
    }
    println!("Type 'exit' or 'quit' to stop.");
    println!("Type 'clear' to reset conversation context.");

    loop {
        let readline = rl.readline(">> ");

        match readline {
            Ok(line) => {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if line.eq_ignore_ascii_case("exit") || line.eq_ignore_ascii_case("quit") {
                    break;
                }

                if line.eq_ignore_ascii_case("clear") {
                    messages.clear();
                    messages.push(Message {
                        role: "system".to_string(),
                        content: Some("You are a helpful local desktop assistant. You have access to tools to execute commands and manipulate files. Use them when necessary.".to_string()),
                        tool_calls: None,
                    });
                    // Save cleared context
                    let _ = std::fs::write(
                        "chat_context.json",
                        serde_json::to_string_pretty(&messages).unwrap_or_default(),
                    );
                    println!("Conversation context cleared.");
                    continue;
                }

                rl.add_history_entry(line)?;

                
                // Process workflows
                let processed_line = process_input(line, &workflows);
                if processed_line != line {
                    println!("{}", format!("(Workflow applied: {})", processed_line).dimmed());
                }

                messages.push(Message {
                    role: "user".to_string(),
                    content: Some(processed_line),
                    tool_calls: None,
                });

                print!("{}", "Assistant: ".blue().bold());

                // Main chat loop (handle tool calls recursively)
                loop {
                    match client.chat(messages.clone(), tools.clone()).await {
                        Ok(response_msg) => {
                            // Display content if any
                            if let Some(content) = &response_msg.content {
                                let re = Regex::new(r"(?s)<think>.*?</think>").unwrap();
                                let clean_content = re.replace_all(content, "").trim().to_string();
                                if !clean_content.is_empty() {
                                    println!("{}", clean_content);
                                }
                            }

                            // Store assistant response
                            messages.push(response_msg.clone());

                            // Handle tools
                            if let Some(tool_calls) = &response_msg.tool_calls {
                                if tool_calls.is_empty() {
                                    break; // No tools called
                                }

                                for tool_call in tool_calls {
                                    let function_name = &tool_call.function.name;
                                    let args = &tool_call.function.arguments;

                                    println!(
                                        "{}",
                                        format!("[executing tool: {}]", function_name).yellow()
                                    );

                                    let output = match execute_tool(function_name, args) {
                                        Ok(result) => result,
                                        Err(err) => format!("Error executing tool: {}", err),
                                    };

                                    // Add tool result to conversation
                                    // Note: Ollama/Qwen typically expects the tool result as a "tool" role message
                                    // We'll mimic the standard format.
                                    messages.push(Message {
                                        role: "tool".to_string(),
                                        content: Some(output),
                                        tool_calls: None,
                                    });
                                }
                                // Loop correctly continues to send the tool outputs back to the model
                            } else {
                                break; // No tool calls, we are done
                            }
                        }
                        Err(e) => {
                            println!("{}", format!("Error: {}", e).red());
                            break;
                        }
                    }
                }

                // Save context after turn
                if let Ok(json) = serde_json::to_string_pretty(&messages) {
                    let _ = std::fs::write("chat_context.json", json);
                }
            }
            Err(ReadlineError::Interrupted) => {
                println!("CTRL-C");
                break;
            }
            Err(ReadlineError::Eof) => {
                println!("CTRL-D");
                break;
            }
            Err(err) => {
                println!("Error: {:?}", err);
                break;
            }
        }
    }

    rl.save_history("history.txt")?;
    Ok(())
}
