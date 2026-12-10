//! Writing tasks used by BRUNO WRITER (and the CLI): each task becomes a
//! one-off, non-persisted chat turn with specific instructions.

use crate::agent::ChatInput;
use crate::router::Mode;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteTask {
    Proofread,
    Rewrite,
    Summarize,
    Expand,
    Continue,
    Outline,
    Chapter,
    Article,
    Translate,
    Title,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WriteInput {
    pub task: WriteTask,
    #[serde(default)]
    pub text: String,
    /// Free-form guidance: tone, audience, topic, target language…
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub model: Option<String>,
}

pub fn instructions(task: WriteTask) -> &'static str {
    match task {
        WriteTask::Proofread => "Correct spelling, grammar and punctuation of the text. Keep the author's voice and meaning. Output only the corrected text.",
        WriteTask::Rewrite => "Rewrite the text to be clearer and more fluent, following the user's guidance about tone. Output only the rewritten text.",
        WriteTask::Summarize => "Summarize the text faithfully. Use short paragraphs or bullet points. Do not add facts that are not in the text.",
        WriteTask::Expand => "Expand the text with more detail, examples and transitions, keeping its style. Output only the expanded text.",
        WriteTask::Continue => "Continue writing from where the text stops, in the same style and language. Output only the continuation.",
        WriteTask::Outline => "Create a detailed outline for a book or long document about the topic: title, chapters with one-paragraph synopses, and key points. Use Markdown headings.",
        WriteTask::Chapter => "Write a complete book chapter following the outline/synopsis given. Use Markdown, with a chapter heading.",
        WriteTask::Article => "Write a well-structured article in Markdown: title, introduction, sections with headings, conclusion.",
        WriteTask::Translate => "Translate the text into the language requested in the guidance (default: English if the text is Portuguese, otherwise Brazilian Portuguese). Output only the translation.",
        WriteTask::Title => "Suggest five good titles for the text, one per line, without numbering.",
    }
}

impl WriteInput {
    pub fn into_chat(self) -> ChatInput {
        let mut instr = instructions(self.task).to_string();
        if !self.instructions.trim().is_empty() {
            instr.push_str("\nUser guidance: ");
            instr.push_str(self.instructions.trim());
        }
        let message = if self.text.trim().is_empty() {
            self.instructions.clone()
        } else {
            format!("<text>\n{}\n</text>", self.text)
        };
        ChatInput {
            message,
            conversation_id: None,
            model: self.model,
            mode: self.mode,
            use_tools: false,
            use_documents: false,
            persist: false,
            instructions: Some(instr),
            temperature: Some(match self.task {
                WriteTask::Proofread | WriteTask::Translate | WriteTask::Summarize => 0.2,
                _ => 0.7,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ephemeral_chat() {
        let w: WriteInput =
            serde_json::from_str(r#"{"task":"proofread","text":"Eu vai","instructions":"formal"}"#)
                .unwrap();
        let c = w.into_chat();
        assert!(!c.persist && !c.use_tools);
        assert!(c.message.contains("Eu vai"));
        assert!(c.instructions.unwrap().contains("formal"));
        assert_eq!(c.temperature, Some(0.2));
    }
}
