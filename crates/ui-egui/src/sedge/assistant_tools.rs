//! What the Assistant can do to a presentation: read the deck and its slides, run the
//! accessibility check, find commands, and apply a proposal's command steps as one undo step.
//! Everything goes through Dais's own registered commands.

use serde_json::{Value, json};

use crate::SlideApp;

/// The most text a read hands back at once.
const MAX_READ_BYTES: usize = 100_000;

/// The tools the model can call, as the Claude API takes them (`assistant.rs` turns them into
/// functions for chat-completions services).
pub(crate) fn tools_schema() -> Value {
    json!([
        {
            "name": "read_presentation",
            "description": "The open presentation: its slides (index from 0, title, layout, shape count, hidden), the slide size, the theme and what is selected. Call it before commenting on or changing the deck.",
            "input_schema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "read_slide",
            "description": "One slide in detail: its shapes with ids, kinds, boxes, text, fills and alt text, its animations and transition, and its speaker notes.",
            "input_schema": {
                "type": "object",
                "properties": {"index": {"type": "integer", "description": "The slide's index, counted from 0 (default: the current slide)."}},
                "additionalProperties": false
            }
        },
        {
            "name": "check_accessibility",
            "description": "Runs Dais's accessibility check on the whole deck and returns each finding with its slide and shape: missing alt text, missing or duplicate slide titles, reading order, low-contrast text and so on.",
            "input_schema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "list_commands",
            "description": "Finds Dais commands whose id or name contains the search words, with the parameters each takes and whether it can run right now.",
            "input_schema": {
                "type": "object",
                "properties": {"search": {"type": "string", "description": "Words to look for, such as \"alt text\", \"transition\" or \"layout\"."}},
                "required": ["search"],
                "additionalProperties": false
            }
        },
        {
            "name": "propose_changes",
            "description": "Proposes changes to the presentation. The user sees the summary and each change's explanation, then applies or rejects them all; the result says which. Steps are Dais commands and run in order.",
            "input_schema": {
                "type": "object",
                "properties": {
                    "summary": {"type": "string", "description": "One sentence on what the changes do."},
                    "changes": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "explanation": {"type": "string", "description": "What this change does and why, in plain words."},
                                "steps": {
                                    "type": "array",
                                    "items": {
                                        "type": "object",
                                        "properties": {
                                            "command": {"type": "string", "description": "A command id, such as slide.go or text.set."},
                                            "params": {"type": "object"}
                                        },
                                        "required": ["command"]
                                    }
                                }
                            },
                            "required": ["explanation", "steps"]
                        }
                    }
                },
                "required": ["summary", "changes"],
                "additionalProperties": false
            }
        }
    ])
}

/// Runs a tool that only reads.
pub(crate) fn run_read_tool(app: &mut SlideApp, name: &str, input: &Value) -> Result<String, String> {
    if app.session.active().is_none() {
        return Err("no presentation is open".to_owned());
    }
    match name {
        "read_presentation" => query(app, "document.inspect", json!({})),
        "read_slide" => {
            let p = input.get("index").and_then(Value::as_u64).map_or_else(|| json!({}), |i| json!({"index": i}));
            query(app, "slide.inspect", p)
        }
        "check_accessibility" => query(app, "review.accessibility", json!({})),
        "list_commands" => Ok(list_commands(app, input.get("search").and_then(Value::as_str).unwrap_or(""))),
        other => Err(format!("there is no tool called {other}")),
    }
}

/// A query command's answer as text, cut to [`MAX_READ_BYTES`].
fn query(app: &mut SlideApp, id: &str, params: Value) -> Result<String, String> {
    let v = app.session.execute(id, &params).map_err(|e| e.to_string())?;
    let mut out = v.to_string();
    if out.len() > MAX_READ_BYTES {
        let mut cut = MAX_READ_BYTES;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str("\n[cut here: the answer was too long; read one slide at a time]");
    }
    Ok(out)
}

fn list_commands(app: &SlideApp, search: &str) -> String {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let found: Vec<Value> = app
        .session
        .commands()
        .into_iter()
        .filter(|c| allowed(c.id))
        .filter(|c| {
            let hay = format!("{} {} {}", c.id, c.label, c.menu.join(" ")).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .take(40)
        .map(|c| {
            let mut v = json!({"id": c.id, "name": c.label, "params": c.params, "enabled": c.enabled});
            if let Some(why) = c.disabled_reason {
                v["why_not"] = json!(why);
            }
            v
        })
        .collect();
    if found.is_empty() { "No command matches those words; try fewer or other words.".to_owned() } else { Value::Array(found).to_string() }
}

/// Commands the Assistant may not run: files, the interface, windows, the slide show, fonts,
/// media playback, the clipboard and undo itself (an applied proposal is undone as a whole).
pub(crate) fn allowed(command: &str) -> bool {
    const PREFIXES: [&str; 10] = ["file.", "view.", "show.", "window.", "font.", "media.", "commands.", "app.", "ui.", "help."];
    const IDS: [&str; 6] = ["edit.undo", "edit.redo", "edit.copy", "edit.cut", "edit.paste", "edit.pasteSpecial"];
    !PREFIXES.iter().any(|p| command.starts_with(p)) && !IDS.contains(&command) && !crate::UI_COMMANDS.iter().any(|c| c.0 == command)
}

/// Whether a step's parameters name a file or folder on this computer (a `path`, `file` or
/// `folder` given as text). Such a step never runs, so the Assistant can't read a file (an API key
/// among them) into the deck and so into what goes to the service.
pub(crate) fn reaches_out(params: &Value) -> bool {
    match params {
        Value::Object(map) => map.iter().any(|(k, v)| {
            let k = k.to_ascii_lowercase();
            (v.is_string() && ["path", "file", "folder"].iter().any(|w| k.ends_with(w))) || reaches_out(v)
        }),
        Value::Array(items) => items.iter().any(reaches_out),
        _ => false,
    }
}

/// Runs one proposal's steps, in order, as one undo step. Returns what happened, for the model.
pub(crate) fn apply_proposal(app: &mut SlideApp, input: &Value) -> Value {
    let Some(mark) = app.session.undo_mark() else { return json!({"applied": false, "problems": ["no presentation is open"]}) };
    let summary = input.get("summary").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("Assistant changes");
    let mut problems = Vec::new();
    let mut ran = 0usize;
    for (c, change) in input["changes"].as_array().into_iter().flatten().enumerate() {
        for step in change["steps"].as_array().into_iter().flatten() {
            let command = step.get("command").or_else(|| step.get("action")).and_then(Value::as_str).unwrap_or_default();
            let params = step.get("params").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
            let result = if !allowed(command) || dais_engine::cmd::find_command(command).is_none() {
                Err(format!("{command} isn't a command the Assistant can run"))
            } else if reaches_out(&params) {
                Err("steps can't name files or folders".to_owned())
            } else {
                app.run(command, params)
            };
            match result {
                Ok(_) => ran += 1,
                Err(e) => problems.push(json!({"change": c, "command": command, "error": e})),
            }
        }
    }
    // A step may have switched presentations; the merge only touches the one marked.
    app.session.merge_undo_since(mark, summary);
    let applied = ran > 0;
    if problems.is_empty() { json!({"applied": applied}) } else { json!({"applied": applied, "problems": problems}) }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::Services;

    fn app() -> SlideApp {
        SlideApp::new(dais_engine::Session::with_new(), Services::default())
    }

    fn slides(app: &SlideApp) -> usize {
        app.session.active().unwrap().doc.slides.len()
    }

    #[test]
    fn an_applied_proposal_is_one_undo_step() {
        let mut a = app();
        let before = slides(&a);
        let input = json!({"summary": "Add an agenda", "changes": [{"explanation": "x", "steps": [
            {"command": "slide.new", "params": {"title": "Agenda", "body": "One\nTwo"}},
            {"command": "slide.new", "params": {"title": "Thanks"}},
            {"command": "slide.notes", "params": {"text": "Wave goodbye"}}
        ]}]});
        let done = apply_proposal(&mut a, &input);
        assert_eq!(done, json!({"applied": true}), "{done}");
        assert!(slides(&a) > before + 1);
        let undone = a.run("edit.undo", json!({})).unwrap();
        assert_eq!(undone["label"], "Add an agenda");
        assert_eq!(slides(&a), before, "one Undo takes the whole proposal back");
    }

    #[test]
    fn files_the_interface_and_made_up_commands_are_refused() {
        let mut a = app();
        let before = slides(&a);
        let input = json!({"summary": "x", "changes": [{"explanation": "x", "steps": [
            {"command": "file.save", "params": {"path": "/tmp/x.pptx"}},
            {"command": "view.pane", "params": {"pane": "format"}},
            {"command": "edit.undo"},
            {"command": "slide.reuse", "params": {"path": "/etc/passwd"}},
            {"command": "no.such"}
        ]}]});
        let done = apply_proposal(&mut a, &input);
        assert_eq!(done["applied"], false);
        assert_eq!(done["problems"].as_array().map(Vec::len), Some(5));
        assert_eq!(slides(&a), before);
        assert!(a.ui.pane.is_none());
    }

    #[test]
    fn read_tools_see_the_deck_and_find_commands() {
        let mut a = app();
        a.run("slide.new", json!({"title": "Quarterly results"})).unwrap();
        let deck = run_read_tool(&mut a, "read_presentation", &json!({})).unwrap();
        assert!(deck.contains("Quarterly results"), "{deck}");
        let slide = run_read_tool(&mut a, "read_slide", &json!({"index": 1})).unwrap();
        assert!(slide.contains("Quarterly results"), "{slide}");
        assert!(run_read_tool(&mut a, "check_accessibility", &json!({})).is_ok());
        let found = run_read_tool(&mut a, "list_commands", &json!({"search": "alt text"})).unwrap();
        assert!(found.contains("shape.altText"), "{found}");
        let none = run_read_tool(&mut a, "list_commands", &json!({"search": "save"})).unwrap();
        assert!(!none.contains("file.save"), "file commands are not offered");
    }
}
