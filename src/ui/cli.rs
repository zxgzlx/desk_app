use crate::core::config::{load_workflows, process_input};
use crate::services::llm::{Message, OllamaClient};
use crate::services::tools::{execute_tool, get_tools};
use colored::*;
use regex::Regex;

pub async fn run_command(
    client: OllamaClient,
    cmd: String,
) -> Result<(), Box<dyn std::error::Error>> {
    let tools = get_tools();
    let workflows = load_workflows();
    let processed_cmd = process_input(&cmd, &workflows);
    println!(
        "{}",
        format!("Executing command: {}", processed_cmd)
            .blue()
            .bold()
    );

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

    // Process single command lifecycle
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
                    if tool_calls.is_empty() {
                        break;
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
    Ok(())
}
