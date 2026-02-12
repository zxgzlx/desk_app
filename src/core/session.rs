use crate::services::llm::Message;

pub fn load_history() -> Vec<Message> {
    if let Ok(context_file) = std::fs::read_to_string("chat_context.json") {
        if let Ok(loaded_messages) = serde_json::from_str(&context_file) {
            return loaded_messages;
        }
    }
    Vec::new()
}

pub fn save_history(messages: &Vec<Message>) {
    if let Ok(json) = serde_json::to_string_pretty(messages) {
        let _ = std::fs::write("chat_context.json", json);
    }
}
