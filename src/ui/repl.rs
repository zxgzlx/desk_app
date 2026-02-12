use crate::core::config::load_workflows;
use crate::core::config::process_input;
use crate::core::session::{load_history, save_history};
use crate::services::llm::{Message, OllamaClient};
use crate::services::tools::{execute_tool, get_tools};
use colored::*;
use regex::Regex;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

pub async fn run(client: OllamaClient) -> Result<(), Box<dyn std::error::Error>> {
    let tools = get_tools();
    let workflows = load_workflows();

    let mut rl = DefaultEditor::new()?;
    if let Err(_) = rl.load_history("history.txt") {
        println!("No previous history.");
    }

    let mut messages: Vec<Message> = load_history(); // Load chat context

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
                    save_history(&messages);
                    println!("Conversation context cleared.");
                    continue;
                }

                rl.add_history_entry(line)?;

                // Process workflows
                let processed_line = process_input(line, &workflows);
                if processed_line != line {
                    println!(
                        "{}",
                        format!("(Workflow applied: {})", processed_line).dimmed()
                    );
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
                                        Ok(result) => {
                                            if function_name == "generate_player_data" {
                                                if let Ok(json_val) =
                                                    serde_json::from_str::<serde_json::Value>(
                                                        &result,
                                                    )
                                                {
                                                    // It's valid JSON, save it
                                                    match std::fs::write(
                                                        "player_data.json",
                                                        serde_json::to_string_pretty(&json_val)
                                                            .unwrap(),
                                                    ) {
                                                        Ok(_) => format!(
                                                            "Player data generated and saved to player_data.json:\n{}",
                                                            result
                                                        ),
                                                        Err(e) => format!(
                                                            "Player data generated but failed to save: {}",
                                                            e
                                                        ),
                                                    }
                                                } else {
                                                    // Invalid JSON
                                                    format!(
                                                        "Error: generated data is not valid JSON. Content: {}",
                                                        result
                                                    )
                                                }
                                            } else {
                                                result
                                            }
                                        }
                                        Err(err) => format!("Error executing tool: {}", err),
                                    };

                                    // Add tool result to conversation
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

                save_history(&messages);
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
