//! The Assistant task pane (`view.pane {"pane": "assistant"}`): a chat with an AI model that can
//! read the open presentation, check its accessibility and propose changes as lists of Dais
//! commands.
//!
//! It talks to the Claude API, or to any chat-completions service (ChatGPT, Gemini, Kimi, or a
//! server on this computer such as Ollama), on a worker thread, with the user's own key kept
//! owner-only in the settings folder. The tools run on the interface thread between requests,
//! through [`super::assistant_tools`]. Proposed changes wait for Apply or Reject unless
//! "Apply changes without asking" is on; each applied proposal is one undo step.

use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::channel;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{CornerRadius, Margin, RichText, Stroke, Ui, vec2};
use serde_json::{Value, json};

use crate::SlideApp;
use crate::theme::{self, Tokens};

use super::assistant_tools;

const DEFAULT_CLAUDE_MODEL: &str = "claude-opus-5-5";
const MAX_STEPS: usize = 30;
const KEY_FILE: &str = "assistant-key";
const LOCAL_ADDRESS: &str = "http://localhost:11434/v1";

struct Preset {
    id: &'static str,
    name: &'static str,
    address: &'static str,
    model: &'static str,
    key_file: &'static str,
    company: &'static str,
    models: &'static [(&'static str, &'static str)],
}

const CLAUDE_MODELS: [(&str, &str); 4] = [
    ("claude-opus-5-5", "Claude Opus 5.5"),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
    ("claude-haiku-5-5", "Claude Haiku 5.5"),
    ("claude-fable-5-2", "Claude Fable 5.2"),
];

const PRESETS: [Preset; 5] = [
    Preset {
        id: "openai",
        name: "ChatGPT",
        address: "https://api.openai.com/v1",
        model: "gpt-5.5",
        key_file: "assistant-key-openai",
        company: "OpenAI",
        models: &[("gpt-5.5", "GPT-5.5"), ("gpt-6.2-sol", "GPT-6.2 Sol"), ("gpt-6.2-astra", "GPT-6.2 Astra")],
    },
    Preset {
        id: "gemini",
        name: "Gemini",
        address: "https://generativelanguage.googleapis.com/v1beta/openai",
        model: "gemini-3-flash-preview",
        key_file: "assistant-key-gemini",
        company: "Google",
        models: &[("gemini-3-flash-preview", "Gemini 3 Flash"), ("gemini-3.5-flash", "Gemini 3.5 Flash")],
    },
    Preset {
        id: "kimi",
        name: "Kimi",
        address: "https://api.moonshot.ai/v1",
        model: "kimi-k3",
        key_file: "assistant-key-kimi",
        company: "Moonshot AI",
        models: &[("kimi-k3", "Kimi K3"), ("kimi-k2.7-code", "Kimi K2.7 Code")],
    },
    Preset { id: "other", name: "Other", address: "", model: "", key_file: "assistant-key-other", company: "", models: &[] },
    // A model on this computer, run by Ollama (see `super::local_models`).
    Preset { id: "local", name: "Local model", address: LOCAL_ADDRESS, model: "", key_file: "assistant-key-local", company: "", models: &[] },
];

fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

fn claude_model(app: &SlideApp) -> &str {
    let m = app.ui.assistant_model.trim();
    if m.starts_with("claude-") { m } else { DEFAULT_CLAUDE_MODEL }
}

/// The service the Assistant talks to.
#[derive(Clone, Debug, Default, PartialEq)]
enum Service {
    #[default]
    Claude,
    /// A chat-completions service: a preset's, or one the user sets (`provider` "other").
    Other { provider: &'static str, address: String, model: String },
}

impl Service {
    fn of(app: &SlideApp) -> Self {
        match preset(&app.ui.assistant_provider) {
            Some(p) => Self::Other {
                provider: p.id,
                address: if p.address.is_empty() { app.ui.assistant_address.trim().trim_end_matches('/').to_owned() } else { p.address.to_owned() },
                model: app.ui.assistant_model.trim().to_owned(),
            },
            None => Self::Claude,
        }
    }

    fn key_file(&self) -> &'static str {
        match self {
            Self::Claude => KEY_FILE,
            Self::Other { provider, .. } => preset(provider).map_or("assistant-key-other", |p| p.key_file),
        }
    }

    fn name(&self) -> String {
        match self {
            Self::Claude => "Claude".to_owned(),
            Self::Other { provider: "other", .. } => "the AI service".to_owned(),
            Self::Other { provider: "local", .. } => "the model on this computer".to_owned(),
            Self::Other { provider, .. } => preset(provider).map_or("", |p| p.name).to_owned(),
        }
    }

    fn custom(&self) -> bool {
        matches!(self, Self::Other { provider: "other", .. })
    }

    /// The Local model choice: a model on this computer, picked from Ollama's own list.
    fn local_model(&self) -> bool {
        matches!(self, Self::Other { provider: "local", .. })
    }

    /// The service runs on this computer: nothing leaves it, and it costs nothing.
    fn local(&self) -> bool {
        match self {
            Self::Claude => false,
            Self::Other { address, .. } => {
                let rest = address.split("://").nth(1).unwrap_or(address);
                let host = if rest.starts_with('[') {
                    rest.split(']').next().map_or("", |h| h.trim_start_matches('['))
                } else {
                    rest.split(['/', ':']).next().unwrap_or("")
                };
                matches!(host, "localhost" | "127.0.0.1" | "::1")
            }
        }
    }
}

/// What the Assistant is told about Dais and how to work. Kept stable, so it is cached between requests.
const SYSTEM: &str = "You are the Assistant inside Dais, a presentation app. You help the user plan, write, design, review and change the slide deck that is open.

How to work:
- Call read_presentation to see the deck before you comment on it or change it, and read_slide for a slide's shapes, text and notes. Tools and commands number slides from 0, but people count from 1: when the user says slide 3, use index 2, and call it slide 3 when you talk to them.
- To change the deck, call propose_changes. Each change has a plain-language explanation of what it will do and why, and the steps that do it. The user sees the explanations first and applies or rejects the changes, so write them for someone who is not technical.
- Steps are Dais commands that act on the current slide. Start with slide.go {\"index\": n} to work on slide n. slide.new {\"title\": ..., \"body\": ..., \"layout\": ...} adds a slide after the current one; text.set {\"id\": shape id, \"text\": ...} replaces a shape's text; slide.notes {\"text\": ...} sets the speaker notes; shape.altText {\"ids\": [shape id], \"text\": ...} sets alt text; slide.layout, design.theme and transition commands change the look. Call list_commands to find other commands (shapes, tables, charts, animations, transitions, designs) and their parameters.
- Every applied proposal is one undo step. After the user rejects changes, ask what they would like instead; do not propose the same changes again.
- For accessibility, call check_accessibility, explain the findings in plain words, and when asked to fix them, propose the fixes. You cannot see pictures: write alt text from the slide's own words (its title, captions, notes) and say when you are guessing.
- Keep replies short and friendly. Use plain text without Markdown headings.";

/// What a model on this computer is told as well: it has far less room than a hosted one, and small models tend to
/// answer in the chat instead of changing the deck.
const LOCAL_NOTE: &str = "You run on the user's own computer with limited room for each reply.

Most important: when the user asks you to write, add, make, create, fix or change anything, do it IN THE DECK with propose_changes. Never write the new slides or text in your reply instead. Your reply only says in one sentence what you proposed.

Add a slide with slide.new {\"title\": ..., \"body\": ...}; change a shape's text with text.set {\"id\": shape id, \"text\": ...} after slide.go {\"index\": n}. Example of one change that adds two slides: steps [{\"command\": \"slide.new\", \"params\": {\"title\": \"Our goals\", \"body\": \"Grow the club\\nMeet every week\"}}, {\"command\": \"slide.new\", \"params\": {\"title\": \"Next steps\", \"body\": \"Pick a date\"}}].

Call tools through the tool interface; never write a tool call out as text. Keep replies short, read the deck once, and work in small parts: propose one part at a time with a few steps, and after it is applied carry straight on with the next part without asking. When the whole request is done, sum up what you did in one or two sentences.";

/// Text for the local models module. Dais's interface is in English only.
pub(crate) fn local_tr(s: &'static str) -> String {
    s.to_owned()
}

/// One entry in the conversation the pane shows.
#[derive(Clone)]
enum Entry {
    User(String),
    Reply(String),
    /// Changes the model proposed: the summary, each change's explanation, and where they stand.
    Proposal {
        summary: String,
        explanations: Vec<String>,
        state: ProposalState,
    },
    /// Something from Dais: an error, a stop.
    Note(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProposalState {
    Waiting,
    Applied,
    Rejected,
}

/// A proposal waiting for Apply or Reject, with the other tool results of its turn.
struct Approval {
    tool_use_id: String,
    input: Value,
    entry: usize,
    results: Vec<(String, Result<String, String>)>,
}

#[derive(Default)]
struct State {
    messages: Vec<Value>,
    log: Vec<Entry>,
    pending: Option<Receiver<Result<Value, String>>>,
    approval: Option<Approval>,
    draft: String,
    steps: usize,
    key_draft: String,
    service: Service,
    key: Option<String>,
    claude_model: String,
    models: Vec<String>,
    models_of: Option<Service>,
    models_pending: Option<Receiver<Result<Vec<String>, String>>>,
    conversation_usage: Usage,
    session_usage: Usage,
}

/// Tokens and estimated spend, for one chat or the whole session.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Usage {
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    estimated_usd: f64,
    /// Tokens from a service whose prices Dais doesn't know.
    unpriced_tokens: u64,
    requests: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct TurnUsage {
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    reported_usd: Option<f64>,
}

impl Usage {
    fn record(&mut self, service: &Service, model: &str, turn: TurnUsage) {
        self.input_tokens = self.input_tokens.saturating_add(turn.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(turn.output_tokens);
        self.cache_read_tokens = self.cache_read_tokens.saturating_add(turn.cache_read_tokens);
        self.cache_write_tokens = self.cache_write_tokens.saturating_add(turn.cache_write_tokens);
        self.requests = self.requests.saturating_add(1);
        match estimate_cost(service, model, &turn) {
            Some(usd) => self.estimated_usd += usd,
            None => {
                self.unpriced_tokens =
                    self.unpriced_tokens.saturating_add(turn.input_tokens.saturating_add(turn.output_tokens).saturating_add(turn.cache_read_tokens));
            }
        }
    }

    fn total_input(self) -> u64 {
        self.input_tokens.saturating_add(self.cache_read_tokens).saturating_add(self.cache_write_tokens)
    }
}

fn read_turn_usage(service: &Service, response: &Value) -> Option<TurnUsage> {
    let usage = response.get("usage").filter(|u| u.is_object())?;
    let u = |k: &str| usage.get(k).and_then(Value::as_u64).unwrap_or(0);
    let reported_usd = usage.get("cost").or_else(|| usage.get("total_cost")).and_then(Value::as_f64).filter(|c| c.is_finite() && *c >= 0.0);
    match service {
        Service::Claude => Some(TurnUsage {
            input_tokens: u("input_tokens"),
            output_tokens: u("output_tokens"),
            cache_read_tokens: u("cache_read_input_tokens"),
            cache_write_tokens: u("cache_creation_input_tokens"),
            reported_usd,
        }),
        Service::Other { .. } => {
            let input_tokens = usage.get("prompt_tokens").or_else(|| usage.get("input_tokens")).and_then(Value::as_u64).unwrap_or(0);
            let output_tokens = usage.get("completion_tokens").or_else(|| usage.get("output_tokens")).and_then(Value::as_u64).unwrap_or(0);
            let cached = usage.get("prompt_tokens_details").and_then(|d| d.get("cached_tokens")).or_else(|| usage.get("cached_tokens"));
            let cache_read_tokens = cached.and_then(Value::as_u64).unwrap_or(0);
            // Chat-completions services count cached tokens inside the prompt tokens.
            let input_tokens = input_tokens.saturating_sub(cache_read_tokens);
            Some(TurnUsage { input_tokens, output_tokens, cache_read_tokens, cache_write_tokens: 0, reported_usd })
        }
    }
}

/// Estimated USD for one turn at list API rates; `None` for a service whose prices Dais doesn't know.
fn estimate_cost(service: &Service, model: &str, u: &TurnUsage) -> Option<f64> {
    if let Some(reported) = u.reported_usd {
        return Some(reported);
    }
    if service.local() {
        return Some(0.0);
    }
    let m = model.to_ascii_lowercase();
    // Per million tokens: input, output, cache read, cache write.
    let rates: (f64, f64, f64, f64) = match service {
        Service::Claude => {
            if m.contains("opus") {
                (15.0, 75.0, 1.5, 18.75)
            } else if m.contains("haiku") {
                (0.8, 4.0, 0.08, 1.0)
            } else {
                (3.0, 15.0, 0.3, 3.75)
            }
        }
        Service::Other { provider: "openai", .. } => {
            if m.contains("mini") || m.contains("nano") {
                (0.15, 0.6, 0.075, 0.0)
            } else {
                (2.5, 10.0, 1.25, 0.0)
            }
        }
        Service::Other { provider: "gemini", .. } => {
            if m.contains("pro") {
                (1.25, 5.0, 0.3125, 0.0)
            } else {
                (0.15, 0.6, 0.0375, 0.0)
            }
        }
        Service::Other { provider: "kimi", .. } => (0.6, 2.5, 0.15, 0.0),
        Service::Other { .. } => return None,
    };
    let usd = (u.input_tokens as f64 * rates.0
        + u.output_tokens as f64 * rates.1
        + u.cache_read_tokens as f64 * rates.2
        + u.cache_write_tokens as f64 * rates.3)
        / 1_000_000.0;
    Some(usd)
}

fn format_usd(usd: f64) -> String {
    if usd < 0.000_05 {
        "$0.00".to_owned()
    } else if usd < 0.01 {
        format!("${usd:.4}")
    } else {
        format!("${usd:.2}")
    }
}

fn format_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn shared(ctx: &egui::Context) -> Arc<Mutex<State>> {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::unique("sedge.assistant"), || Arc::new(Mutex::new(State::default()))).clone())
}

/// The per-user settings folder (`~/.config/dais` on Linux), where the keys are kept.
pub fn settings_dir() -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        None
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/Dais"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Dais"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|c| c.join("dais"))
    }
}

fn key(app: &SlideApp, service: &Service) -> Option<String> {
    if *service == Service::Claude
        && !cfg!(test)
        && let Some(k) = std::env::var("ANTHROPIC_API_KEY").ok().filter(|k| !k.trim().is_empty())
    {
        return Some(k.trim().to_owned());
    }
    read_key_in(app.sedge.settings_dir.as_deref()?, service)
}

fn read_key_in(dir: &Path, service: &Service) -> Option<String> {
    std::fs::read_to_string(dir.join(service.key_file())).ok().map(|k| k.trim().to_owned()).filter(|k| !k.is_empty())
}

/// Keeps `secret` in `dir`, readable and writable by its owner only.
fn save_key_in(dir: &Path, service: &Service, secret: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(service.key_file());
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&path).map_err(|e| e.to_string())?;
        // A file that was already there keeps its old mode through `open`: narrow it too.
        f.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        f.write_all(secret.trim().as_bytes()).map_err(|e| e.to_string())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&path, secret.trim()).map_err(|e| e.to_string())
    }
}

fn save_key(app: &SlideApp, service: &Service, secret: &str) -> Result<(), String> {
    if cfg!(target_arch = "wasm32") {
        return Err("The Assistant is only available in the desktop app.".to_owned());
    }
    let dir = app.sedge.settings_dir.as_deref().ok_or_else(|| "There is no settings folder to keep the key in.".to_owned())?;
    save_key_in(dir, service, secret)
}

fn forget_key(app: &SlideApp, service: &Service) {
    if let Some(dir) = &app.sedge.settings_dir {
        let _ = std::fs::remove_file(dir.join(service.key_file()));
    }
}

/// The Assistant has what it needs to send a question.
pub(crate) fn ready(app: &SlideApp) -> bool {
    match Service::of(app) {
        Service::Claude => key(app, &Service::Claude).is_some(),
        Service::Other { address, model, .. } => !address.is_empty() && !model.is_empty() && !cfg!(test),
    }
}

/// Starts a request with the conversation so far.
fn send(st: &mut State) {
    st.steps += 1;
    let service = st.service.clone();
    let api_key = st.key.clone();
    let tools = assistant_tools::tools_schema();
    let body = match &service {
        Service::Claude => json!({
            "model": if st.claude_model.is_empty() { DEFAULT_CLAUDE_MODEL } else { st.claude_model.as_str() },
            "max_tokens": 16000,
            "thinking": {"type": "adaptive"},
            "output_config": {"effort": "medium"},
            "fallbacks": "default",
            "cache_control": {"type": "ephemeral"},
            "system": SYSTEM,
            "tools": tools,
            "messages": st.messages,
        }),
        Service::Other { model, .. } => {
            let functions: Vec<Value> = tools
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| json!({"type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["input_schema"]}}))
                .collect();
            let system = if service.local_model() { format!("{SYSTEM}\n\n{LOCAL_NOTE}") } else { SYSTEM.to_owned() };
            let mut messages = vec![json!({"role": "system", "content": system})];
            messages.extend(st.messages.iter().cloned());
            json!({"model": model, "messages": messages, "tools": functions})
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = channel();
        st.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(request(&service, api_key.as_deref(), &body));
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (api_key, body);
        st.log.push(Entry::Note("The Assistant is only available in the desktop app.".to_owned()));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn agent(service: &Service, timeout: Duration) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(!service.local())
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .user_agent("Dais")
        .build()
        .new_agent()
}

#[cfg(not(target_arch = "wasm32"))]
fn request(service: &Service, api_key: Option<&str>, body: &Value) -> Result<Value, String> {
    // A model on this computer goes through Ollama's own chat, which takes the room to use.
    if service.local_model() {
        return super::local_models::chat(body);
    }
    let agent = agent(service, Duration::from_secs(600));
    let name = service.name();
    let sent = match service {
        Service::Claude => agent
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key.unwrap_or_default())
            .header("anthropic-version", "2026-10-21")
            .header("anthropic-beta", "server-side-fallback-2026-07-01")
            .header("content-type", "application/json")
            .send(body.to_string()),
        Service::Other { address, .. } => {
            let mut req = agent.post(format!("{address}/chat/completions")).header("content-type", "application/json");
            if let Some(k) = api_key {
                req = req.header("authorization", format!("Bearer {k}"));
            }
            req.send(body.to_string())
        }
    };
    let mut response = sent.map_err(|e| format!("Couldn't reach {name}: {e}"))?;
    let status = response.status().as_u16();
    let text = response.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|_| format!("{name} sent an answer Dais couldn't read (status {status})."))?;
    match status {
        200 => Ok(value),
        401 | 403 => Err("The API key wasn't accepted. Check it, or remove it below and paste a new one.".to_owned()),
        404 => Err("The service didn't recognize the address or the model. Check both below.".to_owned()),
        429 => Err("Too many requests right now. Wait a moment and try again.".to_owned()),
        500..=599 => Err(format!("{name} is busy or unavailable. Try again in a moment.")),
        _ => Err(value["error"]["message"].as_str().map_or_else(|| format!("The request failed: {status}"), str::to_owned)),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Stop {
    Done,
    Tools,
    Refusal,
    TooLong,
    Pause,
}

/// One answer from the service, read the same way for either kind.
struct Turn {
    message: Value,
    texts: Vec<String>,
    calls: Vec<(String, String, Result<Value, String>)>,
    stop: Stop,
    usage: Option<TurnUsage>,
}

fn read_turn(service: &Service, response: &Value) -> Turn {
    let usage = read_turn_usage(service, response);
    match service {
        Service::Claude => {
            let content = response["content"].clone();
            let blocks = content.as_array().cloned().unwrap_or_default();
            let texts = blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str().map(str::to_owned)).collect();
            let calls = blocks
                .iter()
                .filter(|b| b["type"] == "tool_use")
                .map(|b| (b["id"].as_str().unwrap_or_default().to_owned(), b["name"].as_str().unwrap_or_default().to_owned(), Ok(b["input"].clone())))
                .collect();
            let stop = match response["stop_reason"].as_str() {
                Some("refusal") => Stop::Refusal,
                Some("max_tokens") => Stop::TooLong,
                Some("pause_turn") => Stop::Pause,
                Some("tool_use") => Stop::Tools,
                _ => Stop::Done,
            };
            Turn { message: json!({"role": "assistant", "content": content}), texts, calls, stop, usage }
        }
        Service::Other { .. } => {
            let choice = &response["choices"][0];
            let mut message = choice["message"].clone();
            if !message.is_object() {
                message = json!({"role": "assistant", "content": ""});
            }
            message["role"] = json!("assistant");
            let texts = message["content"].as_str().map(str::to_owned).into_iter().collect();
            let calls: Vec<_> = message["tool_calls"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    let id = c["id"].as_str().unwrap_or_default().to_owned();
                    let name = c["function"]["name"].as_str().unwrap_or_default().to_owned();
                    let input = match &c["function"]["arguments"] {
                        Value::String(t) => serde_json::from_str(t).map_err(|e| format!("the arguments weren't valid JSON: {e}")),
                        other => Ok(other.clone()),
                    };
                    (id, name, input)
                })
                .collect();
            let (texts, calls) = match (calls.is_empty(), message["content"].as_str().and_then(text_call)) {
                (true, Some((name, input))) => {
                    // A small local model that types its tool call as text: run it as a real call,
                    // and record it in the history the way the service would have.
                    let id = "text-call-1".to_owned();
                    message["content"] = json!("");
                    message["tool_calls"] = json!([{"id": id, "type": "function", "function": {"name": name, "arguments": input.to_string()}}]);
                    (Vec::new(), vec![(id, name, Ok(input))])
                }
                _ => (texts, calls),
            };
            let stop = match choice["finish_reason"].as_str() {
                _ if !calls.is_empty() => Stop::Tools,
                Some("length") => Stop::TooLong,
                Some("content_filter") => Stop::Refusal,
                _ => Stop::Done,
            };
            Turn { message, texts, calls, stop, usage }
        }
    }
}

/// Sends the user's question.
pub(crate) fn ask(app: &SlideApp, ctx: &egui::Context, text: String) {
    if !ready(app) {
        return;
    }
    let service = Service::of(app);
    let shared = shared(ctx);
    let Ok(mut st) = shared.lock() else { return };
    if st.pending.is_some() || st.approval.is_some() {
        return;
    }
    // Another service can't read this conversation's tool calls: it starts afresh.
    if st.service != service {
        st.messages.clear();
        st.conversation_usage = Usage::default();
        st.service = service.clone();
    }
    st.key = key(app, &service);
    st.claude_model = claude_model(app).to_owned();
    st.log.push(Entry::User(text.clone()));
    st.messages.push(json!({"role": "user", "content": text}));
    st.steps = 0;
    send(&mut st);
    ctx.request_repaint();
}

/// Reads a finished answer, runs the tools it asks for and sends their results, between frames.
pub(crate) fn tick(app: &mut SlideApp, ctx: &egui::Context) {
    let shared = shared(ctx);
    let Ok(mut st) = shared.lock() else { return };
    let Some(rx) = st.pending.as_ref() else { return };
    let answer = match rx.try_recv() {
        Ok(a) => a,
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }
        Err(TryRecvError::Disconnected) => Err("The request stopped unexpectedly.".to_owned()),
    };
    st.pending = None;
    ctx.request_repaint();
    let response = match answer {
        Ok(r) => r,
        Err(e) => {
            st.log.push(Entry::Note(e));
            if st.messages.last().is_some_and(|m| m["role"] == "user" && m["content"].is_string()) {
                st.messages.pop();
            }
            return;
        }
    };
    let turn = read_turn(&st.service, &response);
    if let Some(usage) = turn.usage {
        let model = match &st.service {
            Service::Claude => st.claude_model.clone(),
            Service::Other { model, .. } => model.clone(),
        };
        let service = st.service.clone();
        st.conversation_usage.record(&service, &model, usage);
        st.session_usage.record(&service, &model, usage);
    }
    st.messages.push(turn.message);
    for reply in turn.texts.iter().filter(|t| !t.trim().is_empty()) {
        st.log.push(Entry::Reply(reply.trim().to_owned()));
    }
    match turn.stop {
        Stop::Refusal => st.log.push(Entry::Note("The model declined this request.".to_owned())),
        Stop::TooLong => {
            let note = if st.service.local_model() {
                "The answer was too long for this model and was cut off. Ask for less at a time, or choose a bigger model."
            } else {
                "The answer was too long and was cut off."
            };
            st.log.push(Entry::Note(note.to_owned()));
        }
        Stop::Pause => send(&mut st),
        Stop::Done => {}
        Stop::Tools => dispatch_turn_tools(app, &mut st, turn.calls),
    }
}

/// A tool call written out as the reply's text (`{"name": ..., "arguments": {...}}`, maybe inside a
/// code fence), as small local models often do. A Dais command named directly becomes a
/// one-step proposal, so it still waits for Apply. Anything else is ordinary text.
fn text_call(content: &str) -> Option<(String, Value)> {
    let t = content.trim();
    let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).map_or(t, |r| r.trim_end().trim_end_matches("```")).trim();
    let v: Value = serde_json::from_str(t).ok()?;
    let name = v["name"].as_str()?.trim().to_owned();
    let args = match v.get("arguments").or_else(|| v.get("parameters")) {
        Some(Value::String(s)) => serde_json::from_str(s).ok()?,
        Some(a @ Value::Object(_)) => a.clone(),
        None => json!({}),
        Some(_) => return None,
    };
    if super::assistant_tools::tools_schema().as_array()?.iter().any(|d| d["name"] == name.as_str()) {
        return Some((name, args));
    }
    let label = dais_engine::cmd::find_command(&name)?.label.to_owned();
    // Show what the step will write, so the user can judge it before applying.
    let words = ["text", "title", "name"].iter().find_map(|k| args[*k].as_str()).map(str::trim).filter(|t| !t.is_empty());
    let explanation = words.map_or_else(|| format!("{label} ({name})"), |t| format!("{label}: \u{201c}{t}\u{201d}"));
    Some((
        "propose_changes".to_owned(),
        json!({"summary": label, "changes": [{"explanation": explanation, "steps": [{"command": name, "params": args}]}]}),
    ))
}

fn dispatch_turn_tools(app: &mut SlideApp, st: &mut State, calls: Vec<(String, String, Result<Value, String>)>) {
    let mut results = Vec::new();
    let mut held = None;
    for (id, name, input) in calls {
        let input = match input {
            Ok(v) => v,
            Err(e) => {
                results.push((id, Err(e)));
                continue;
            }
        };
        if name == "propose_changes" {
            match handle_proposal_call(app, st, &id, &input, held.is_some()) {
                Ok(Some(hold)) => held = Some(hold),
                Ok(None) => results.push((id, Ok(assistant_tools::apply_proposal(app, &input).to_string()))),
                Err(err) => results.push((id, Err(err))),
            }
        } else {
            results.push((id, assistant_tools::run_read_tool(app, &name, &input)));
        }
    }
    if let Some((tool_use_id, input, entry)) = held {
        st.approval = Some(Approval { tool_use_id, input, entry, results });
    } else {
        answer_tools(st, results);
    }
}

/// Logs a proposal. `Ok(Some(..))` holds it for the user; `Ok(None)` means apply it now.
fn handle_proposal_call(
    app: &SlideApp,
    st: &mut State,
    id: &str,
    input: &Value,
    already_holding: bool,
) -> Result<Option<(String, Value, usize)>, String> {
    let valid = input["summary"].is_string()
        && input["changes"].as_array().is_some_and(|c| c.iter().all(|c| c["explanation"].is_string() && c["steps"].is_array()));
    if !valid {
        return Err("`summary` and `changes` (each with `explanation` and `steps`) are required".to_owned());
    }
    let auto = app.ui.assistant_auto;
    if !auto && already_holding {
        return Err("Propose one set of changes at a time; wait for the user to apply or reject the one before.".to_owned());
    }
    let explanations = input["changes"].as_array().into_iter().flatten().filter_map(|c| c["explanation"].as_str().map(str::to_owned)).collect();
    let state = if auto { ProposalState::Applied } else { ProposalState::Waiting };
    st.log.push(Entry::Proposal { summary: input["summary"].as_str().unwrap_or_default().to_owned(), explanations, state });
    let entry = st.log.len() - 1;
    Ok(if auto { None } else { Some((id.to_owned(), input.clone(), entry)) })
}

/// Hands the tool results back to the model and asks for its next step.
fn answer_tools(st: &mut State, results: Vec<(String, Result<String, String>)>) {
    match st.service {
        Service::Claude => {
            let blocks: Vec<Value> = results
                .into_iter()
                .map(|(id, r)| match r {
                    Ok(text) => json!({"type": "tool_result", "tool_use_id": id, "content": text}),
                    Err(e) => json!({"type": "tool_result", "tool_use_id": id, "content": e, "is_error": true}),
                })
                .collect();
            st.messages.push(json!({"role": "user", "content": blocks}));
        }
        Service::Other { .. } => {
            for (id, r) in results {
                let content = r.unwrap_or_else(|e| format!("Error: {e}"));
                st.messages.push(json!({"role": "tool", "tool_call_id": id, "content": content}));
            }
        }
    }
    if st.steps >= MAX_STEPS {
        st.log.push(Entry::Note("The Assistant stopped after many steps. Ask again to carry on.".to_owned()));
        return;
    }
    send(st);
}

/// The user applied or rejected the waiting proposal.
fn decide(app: &mut SlideApp, st: &mut State, apply_them: bool) {
    let Some(a) = st.approval.take() else { return };
    let text = if apply_them {
        assistant_tools::apply_proposal(app, &a.input).to_string()
    } else {
        "The user rejected these changes; nothing was changed.".to_owned()
    };
    if let Some(Entry::Proposal { state, .. }) = st.log.get_mut(a.entry) {
        *state = if apply_them { ProposalState::Applied } else { ProposalState::Rejected };
    }
    let mut results = a.results;
    results.push((a.tool_use_id, Ok(text)));
    answer_tools(st, results);
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_models(service: &Service, api_key: Option<&str>) -> Result<Vec<String>, String> {
    let Service::Other { address, .. } = service else { return Ok(vec![DEFAULT_CLAUDE_MODEL.to_owned()]) };
    let mut req = agent(service, Duration::from_secs(30)).get(format!("{address}/models"));
    if let Some(k) = api_key {
        req = req.header("authorization", format!("Bearer {k}"));
    }
    let mut response = req.call().map_err(|e| format!("Couldn't reach {}: {e}", service.name()))?;
    let status = response.status().as_u16();
    let text = response.body_mut().with_config().limit(8 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())?;
    match status {
        200 => {}
        401 | 403 => return Err("The API key wasn't accepted. Check it, or remove it and paste a new one.".to_owned()),
        _ => return Err(format!("The service didn't list its models (status {status}).")),
    }
    let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let mut ids: Vec<String> = value["data"]
        .as_array()
        .or_else(|| value["models"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()))
        .map(|id| id.trim_start_matches("models/").to_owned())
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// A filled button for the main action, or a plain one.
fn action_button(ui: &mut Ui, t: &Tokens, label: &str, primary: bool) -> egui::Response {
    let b = if primary {
        egui::Button::new(RichText::new(label).font(theme::medium(12.5)).color(t.accent_text)).fill(t.accent)
    } else {
        egui::Button::new(RichText::new(label).font(theme::medium(12.5)).color(t.text))
    };
    ui.add(b.corner_radius(CornerRadius::same(12)).min_size(vec2(0.0, 26.0)))
}

fn muted(ui: &mut Ui, t: &Tokens, text: &str, size: f32) {
    ui.add(egui::Label::new(RichText::new(text).font(theme::font(size)).color(t.text_dim)).wrap());
}

/// The pane's content under its title: the byline, the conversation (scrolling) and the spend
/// footer pinned to the bottom.
pub fn pane(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let service = Service::of(app);
    let ink = local_ink(&t);
    if service.local_model() && !app.ui.assistant_model.trim().is_empty() {
        let name = super::local_models::display_name(&app.ui.assistant_model);
        super::local_models::marked_label(ui, ink, &format!("Using {name} on this computer"), 11.5, t.text_dim);
    } else {
        muted(ui, &t, &service_byline(app, &service), 11.5);
    }
    ui.add_space(6.0);
    let footer = 52.0;
    let body_h = (ui.available_height() - footer).max(140.0);
    egui::ScrollArea::vertical().id_salt("sedge.assistant.scroll").max_height(body_h).min_scrolled_height(body_h).auto_shrink([false, false]).show(
        ui,
        |ui| {
            ui.set_width((ui.available_width() - 6.0).max(180.0));
            body(app, ui, &t);
        },
    );
    ui.add_space(4.0);
    spending_bar(app, ui, &t);
    super::local_models::show(ui.ctx(), ink, &mut app.ui.assistant_model);
}

/// The theme's colours for the local models list and window.
fn local_ink(t: &Tokens) -> super::local_models::Ink {
    super::local_models::Ink { text: t.text, muted: t.text_dim, accent: t.accent, on_accent: t.accent_text, soft: t.selected, hover: t.hover }
}

fn service_byline(app: &SlideApp, service: &Service) -> String {
    match service {
        Service::Claude => {
            let id = claude_model(app);
            let label = CLAUDE_MODELS.iter().find(|(i, _)| *i == id).map_or(id, |(_, n)| *n);
            format!("Using {label}")
        }
        Service::Other { model, provider, .. } if !model.is_empty() => {
            let label = preset(provider).and_then(|p| p.models.iter().find(|(i, _)| i == model)).map_or(model.as_str(), |(_, n)| *n);
            format!("Using {label}")
        }
        s if s.custom() => "Another AI service".to_owned(),
        s => format!("Works with {}", s.name()),
    }
}

fn body(app: &mut SlideApp, ui: &mut Ui, t: &Tokens) {
    let service = Service::of(app);
    let shared = shared(ui.ctx());
    let Ok(mut st) = shared.lock() else { return };
    let open_key = egui::Id::unique("sedge.assistant.settings");
    let mut show_settings = ui.data(|d| d.get_temp::<bool>(open_key)).unwrap_or(false);

    if !ready(app) {
        muted(
            ui,
            t,
            "Ask for an outline, speaker notes, tighter wording, a design pass or an accessibility check, with your own AI key or a model on this computer.",
            12.0,
        );
        ui.add_space(8.0);
        settings(app, ui, t, &mut st);
        return;
    }

    ui.checkbox(&mut app.ui.assistant_auto, "Apply changes without asking");
    ui.add_space(4.0);
    if st.log.is_empty() {
        muted(
            ui,
            t,
            "Try: \"Write speaker notes for every slide\", \"Add an agenda slide after the title\", or \"Check this deck for accessibility issues\".",
            12.0,
        );
    }

    if let Some(yes) = draw_log(ui, t, &st.log) {
        decide(app, &mut st, yes);
    }

    let busy = st.pending.is_some();
    if busy {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(14.0).color(t.accent));
            ui.add_space(6.0);
            muted(ui, t, "Working…", 12.0);
        });
    }

    ui.add_space(10.0);
    let question = draw_composer(ui, t, &mut st, busy);
    drop(st);
    if let Some(q) = question {
        ask(app, ui.ctx(), q);
    }

    ui.add_space(12.0);
    let chevron = if show_settings { crate::icons::Icon::ChevronDown } else { crate::icons::Icon::ChevronRight };
    let toggle = ui
        .horizontal(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::click());
            crate::icons::paint(ui.painter(), r, chevron, t.text_dim, false);
            let text = ui.add(egui::Button::new(RichText::new("AI service and key").font(theme::medium(12.5)).color(t.text)).frame(false));
            resp.clicked() || text.clicked()
        })
        .inner;
    if toggle {
        show_settings = !show_settings;
        ui.data_mut(|d| d.insert_temp(open_key, show_settings));
    }
    if show_settings {
        if let Ok(mut st) = shared.lock() {
            settings(app, ui, t, &mut st);
        }
    } else {
        privacy(ui, t, &service);
    }
}

/// Draws the conversation; returns the user's answer to a waiting proposal.
fn draw_log(ui: &mut Ui, t: &Tokens, log: &[Entry]) -> Option<bool> {
    let mut decision = None;
    for entry in log {
        ui.add_space(6.0);
        match entry {
            Entry::User(text) => {
                egui::Frame::new().fill(t.selected).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(text).font(theme::font(12.5)).color(t.text)).wrap());
                });
            }
            Entry::Reply(text) => {
                ui.add(egui::Label::new(RichText::new(text).font(theme::font(12.5)).color(t.text)).wrap());
            }
            Entry::Note(text) => {
                ui.add(egui::Label::new(RichText::new(text).font(theme::font(12.0)).color(t.text_dim).italics()).wrap());
            }
            Entry::Proposal { summary, explanations, state } => {
                let border = if *state == ProposalState::Waiting { t.accent } else { t.border };
                egui::Frame::new()
                    .fill(t.text_field)
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        muted(ui, t, "Proposed changes", 11.0);
                        ui.add(egui::Label::new(RichText::new(summary).font(theme::medium(12.5)).color(t.text)).wrap());
                        for (n, e) in explanations.iter().enumerate() {
                            ui.add(egui::Label::new(RichText::new(format!("{}. {e}", n + 1)).font(theme::font(12.0)).color(t.text)).wrap());
                        }
                        ui.add_space(6.0);
                        match state {
                            ProposalState::Waiting => {
                                ui.horizontal(|ui| {
                                    if action_button(ui, t, "Apply", true).clicked() {
                                        decision = Some(true);
                                    }
                                    ui.add_space(8.0);
                                    if action_button(ui, t, "Reject", false).clicked() {
                                        decision = Some(false);
                                    }
                                });
                            }
                            ProposalState::Applied => muted(ui, t, "Applied. One Undo takes them all back.", 11.5),
                            ProposalState::Rejected => muted(ui, t, "Rejected.", 11.5),
                        }
                    });
            }
        }
    }
    decision
}

fn draw_composer(ui: &mut Ui, t: &Tokens, st: &mut State, busy: bool) -> Option<String> {
    let can_type = !busy && st.approval.is_none();
    ui.add_enabled_ui(can_type, |ui| {
        egui::Frame::new()
            .fill(t.text_field)
            .stroke(Stroke::new(1.0, t.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                // Grows with the text to about 12 lines, then scrolls.
                egui::ScrollArea::vertical().id_salt("sedge.assistant.promptScroll").max_height(230.0).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut st.draft)
                            .id(egui::Id::unique("sedge.assistant.prompt"))
                            .hint_text("Ask the Assistant…")
                            .desired_rows(3)
                            .desired_width(ui.available_width())
                            .frame(egui::Frame::NONE),
                    )
                    .on_hover_text("Ask the Assistant");
                });
            });
    });
    if st.approval.is_some() {
        muted(ui, t, "Apply or reject the proposed changes to carry on.", 11.5);
    }
    ui.add_space(6.0);
    let mut question = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let can_send = can_type && !st.draft.trim().is_empty();
        if ui.add_enabled_ui(can_send, |ui| action_button(ui, t, "Send", true)).inner.clicked() {
            question = Some(st.draft.trim().to_owned());
            st.draft.clear();
        }
        if busy && action_button(ui, t, "Stop", false).clicked() {
            st.pending = None;
            st.log.push(Entry::Note("Stopped.".to_owned()));
        }
        if !busy && !st.log.is_empty() && action_button(ui, t, "New conversation", false).clicked() {
            let session_usage = st.session_usage;
            *st = State { session_usage, ..State::default() };
        }
    });
    question
}

fn settings(app: &mut SlideApp, ui: &mut Ui, t: &Tokens, st: &mut State) {
    let names: Vec<(&str, &str)> = std::iter::once(("claude", "Claude")).chain(PRESETS.iter().map(|p| (p.id, p.name))).collect();
    let current = if preset(&app.ui.assistant_provider).is_some() { app.ui.assistant_provider.as_str() } else { "claude" };
    let shown = names.iter().find(|(id, _)| *id == current).map_or("", |(_, n)| *n);

    let label = ui.label(RichText::new("AI service").font(theme::font(12.0)).color(t.text_dim));
    let mut picked: Option<&'static str> = None;
    craft_ui::ComboBox::from_id_salt("sedge.assistant.service")
        .selected_text(shown)
        .width(200.0)
        .show_ui(ui, |ui| {
            for (id, name) in &names {
                if ui.selectable_label(*id == current, *name).clicked() {
                    picked = Some(id);
                    ui.close();
                }
            }
        })
        .response
        .labelled_by(label.id);
    if let Some(id) = picked
        && id != current
    {
        app.ui.assistant_model = preset(id).map_or_else(|| DEFAULT_CLAUDE_MODEL.to_owned(), |p| p.model.to_owned());
        app.ui.assistant_provider = if id == "claude" { String::new() } else { id.to_owned() };
    }

    let service = Service::of(app);
    ui.add_space(6.0);
    if service.local_model() {
        // No address, key or price: the models on this computer, and a way to download more.
        super::local_models::picker(ui, local_ink(t), &mut app.ui.assistant_model);
        ui.add_space(8.0);
        privacy(ui, t, &service);
        return;
    }
    if service.custom() {
        muted(ui, t, "Any service, or a server on this computer, that offers a chat-completions API.", 11.5);
        let label = ui.label(RichText::new("Address").font(theme::font(12.0)).color(t.text_dim));
        ui.add(egui::TextEdit::singleline(&mut app.ui.assistant_address).desired_width(ui.available_width()).hint_text("https://…/v1"))
            .labelled_by(label.id);
        if ui.button("Use a model on this computer").clicked() {
            app.ui.assistant_address = LOCAL_ADDRESS.to_owned();
        }
        ui.add_space(4.0);
    }

    model_picker(app, ui, t, st, &service);
    fetch_models_controls(app, ui, t, st, &service);
    api_key_controls(app, ui, t, st, &service);
    ui.add_space(8.0);
    privacy(ui, t, &service);
}

fn model_picker(app: &mut SlideApp, ui: &mut Ui, t: &Tokens, st: &State, service: &Service) {
    let mut known: Vec<(String, String)> = match service {
        Service::Claude => CLAUDE_MODELS.iter().map(|(i, n)| ((*i).to_owned(), (*n).to_owned())).collect(),
        Service::Other { provider, .. } => {
            preset(provider).map(|p| p.models.iter().map(|(i, n)| ((*i).to_owned(), (*n).to_owned())).collect()).unwrap_or_default()
        }
    };
    if st.models_of.as_ref().is_some_and(|s| s.key_file() == service.key_file()) {
        for m in &st.models {
            if !known.iter().any(|(i, _)| i == m) {
                known.push((m.clone(), m.clone()));
            }
        }
    }
    let other = "Another model…".to_owned();
    let typed_key = egui::Id::unique("sedge.assistant.typedModel");
    let current = if *service == Service::Claude { claude_model(app).to_owned() } else { app.ui.assistant_model.trim().to_owned() };
    let mut typing =
        ui.data(|d| d.get_temp::<bool>(typed_key)).unwrap_or(false) || (!current.is_empty() && !known.iter().any(|(i, _)| *i == current));
    let shown = if typing { other.clone() } else { known.iter().find(|(i, _)| *i == current).map(|(_, n)| n.clone()).unwrap_or_default() };

    let label = ui.label(RichText::new("Model").font(theme::font(12.0)).color(t.text_dim));
    let mut picked: Option<String> = None;
    craft_ui::ComboBox::from_id_salt("sedge.assistant.model")
        .selected_text(shown)
        .width(ui.available_width().min(220.0))
        .show_ui(ui, |ui| {
            for (id, name) in &known {
                if ui.selectable_label(*id == current && !typing, name).clicked() {
                    picked = Some(id.clone());
                    ui.close();
                }
            }
            if ui.selectable_label(typing, &other).clicked() {
                picked = Some(other.clone());
                ui.close();
            }
        })
        .response
        .labelled_by(label.id);
    if let Some(choice) = picked {
        typing = choice == other;
        if !typing {
            app.ui.assistant_model = choice;
        }
        ui.data_mut(|d| d.insert_temp(typed_key, typing));
    }
    if typing {
        let label = ui.label(RichText::new("Model name").font(theme::font(12.0)).color(t.text_dim));
        ui.add(egui::TextEdit::singleline(&mut app.ui.assistant_model).desired_width(ui.available_width()).hint_text("Model name"))
            .labelled_by(label.id);
    }
}

fn fetch_models_controls(app: &SlideApp, ui: &mut Ui, t: &Tokens, st: &mut State, service: &Service) {
    let Service::Other { address, .. } = service else { return };
    if let Some(rx) = &st.models_pending
        && let Ok(result) = rx.try_recv()
    {
        st.models_pending = None;
        match result {
            Ok(list) if list.is_empty() => st.log.push(Entry::Note("The service didn't list any models.".to_owned())),
            Ok(list) => {
                st.models = list;
                st.models_of = Some(service.clone());
            }
            Err(e) => st.log.push(Entry::Note(e)),
        }
    }
    let has_key = key(app, service).is_some();
    if st.models_pending.is_some() {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
        muted(ui, t, "Asking the service for its models…", 11.5);
    } else if !st.models_of.as_ref().is_some_and(|s| s.key_file() == service.key_file())
        && (has_key || service.local())
        && !address.is_empty()
        && ui.button("Choose from the service's models").clicked()
    {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = channel();
            st.models_pending = Some(rx);
            let (svc, k) = (service.clone(), key(app, service));
            std::thread::spawn(move || {
                let _ = tx.send(fetch_models(&svc, k.as_deref()));
            });
        }
    }
}

fn api_key_controls(app: &SlideApp, ui: &mut Ui, t: &Tokens, st: &mut State, service: &Service) {
    ui.add_space(6.0);
    if key(app, service).is_some() {
        muted(ui, t, "Your key is saved.", 12.0);
        if ui.button("Remove my API key").clicked() {
            forget_key(app, service);
        }
        return;
    }
    let title = if service.custom() { "API key (if the service asks for one)" } else { "API key" };
    let label = ui.label(RichText::new(title).font(theme::font(12.0)).color(t.text_dim));
    ui.add(egui::TextEdit::singleline(&mut st.key_draft).password(true).desired_width(ui.available_width()).hint_text("Paste your API key"))
        .labelled_by(label.id);
    if !st.key_draft.trim().is_empty() {
        ui.add_space(4.0);
        if action_button(ui, t, "Save key", true).clicked() {
            match save_key(app, service, &st.key_draft) {
                Ok(()) => st.key_draft.clear(),
                Err(e) => st.log.push(Entry::Note(e)),
            }
        }
    }
}

fn privacy(ui: &mut Ui, t: &Tokens, service: &Service) {
    let text = match service {
        Service::Claude => "Your questions and the deck's text go to Anthropic to answer them, under your API account. Claude is a trademark of Anthropic, PBC. Dais is an independent app, not made or endorsed by Anthropic.".to_owned(),
        s if s.local() => "Your questions and the deck's text go to the model on this computer; nothing leaves it.".to_owned(),
        Service::Other { provider, .. } if let Some(p) = preset(provider).filter(|p| !p.company.is_empty()) => format!(
            "Your questions and the deck's text go to {company} to answer them, under your account there. {name} is a trademark of {company}. Dais is an independent app, not made or endorsed by {company}.",
            company = p.company,
            name = p.name
        ),
        Service::Other { address, .. } if address.is_empty() => {
            "Your questions and the deck's text go to the service you set here, under your account there. Dais doesn't control how that service handles them.".to_owned()
        }
        Service::Other { address, .. } => format!(
            "Your questions and the deck's text go to the service at {address} to answer them, under your account there. Dais doesn't control how that service handles them."
        ),
    };
    muted(ui, t, &text, 11.0);
}

/// The footer pinned under the conversation: this session's estimated spend and tokens, with
/// this chat's and the session's details on hover.
fn spending_bar(app: &SlideApp, ui: &mut Ui, t: &Tokens) {
    let service = Service::of(app);
    let (chat, sess) = shared(ui.ctx()).lock().map_or((Usage::default(), Usage::default()), |st| (st.conversation_usage, st.session_usage));
    let amount = if sess.requests == 0 {
        format_usd(0.0)
    } else if service.local() && sess.estimated_usd == 0.0 && sess.unpriced_tokens == 0 {
        format!("{} (local)", format_usd(0.0))
    } else if sess.unpriced_tokens > 0 && sess.estimated_usd == 0.0 {
        "—".to_owned()
    } else if sess.unpriced_tokens > 0 {
        format!("~{}+", format_usd(sess.estimated_usd))
    } else {
        format!("~{}", format_usd(sess.estimated_usd))
    };
    let tokens = if sess.requests == 0 {
        "No usage yet".to_owned()
    } else {
        format!(
            "{} in · {} out · {} cached",
            format_tokens(sess.total_input()),
            format_tokens(sess.output_tokens),
            format_tokens(sess.cache_read_tokens)
        )
    };
    let tip = format!(
        "This chat: {} ({} in · {} out · {} cached)\nSession: {} across {} replies\nDollar amounts are estimates at list API prices.",
        format_usd(chat.estimated_usd),
        format_tokens(chat.total_input()),
        format_tokens(chat.output_tokens),
        format_tokens(chat.cache_read_tokens),
        format_usd(sess.estimated_usd),
        sess.requests
    );
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, t.separator));
    let frame = egui::Frame::NONE.inner_margin(Margin::symmetric(2, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Estimated spend").font(theme::font(11.5)).color(t.text_dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(amount).font(theme::medium(12.0)).color(t.text));
            });
        });
        ui.label(RichText::new(tokens).font(theme::font(10.5)).color(t.text_dim));
    });
    frame.response.on_hover_text(tip);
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

    fn answer(shared: &Arc<Mutex<State>>, reply: Value) {
        let (tx, rx) = channel();
        tx.send(Ok(reply)).unwrap();
        shared.lock().unwrap().pending = Some(rx);
    }

    #[test]
    fn a_proposal_waits_and_applying_it_is_one_undo_step() {
        for apply_them in [false, true] {
            let mut a = app();
            let ctx = egui::Context::default();
            let shared = shared(&ctx);
            let before = slides(&a);
            answer(
                &shared,
                json!({
                    "stop_reason": "tool_use",
                    "content": [
                        {"type": "text", "text": "I'll add two slides."},
                        {"type": "tool_use", "id": "t1", "name": "propose_changes", "input": {
                            "summary": "Add an agenda and a closing slide",
                            "changes": [{"explanation": "Two new slides", "steps": [
                                {"command": "slide.new", "params": {"title": "Agenda"}},
                                {"command": "slide.new", "params": {"title": "Thank you"}}
                            ]}]
                        }}
                    ]
                }),
            );
            tick(&mut a, &ctx);
            assert_eq!(slides(&a), before, "nothing changes before the user decides");
            let mut st = shared.lock().unwrap();
            assert!(st.approval.is_some());
            decide(&mut a, &mut st, apply_them);
            assert!(st.approval.is_none());
            assert_eq!(st.messages.last().unwrap()["content"][0]["tool_use_id"], "t1");
            drop(st);
            if apply_them {
                assert!(slides(&a) > before + 1);
                a.run("edit.undo", json!({})).unwrap();
                assert_eq!(slides(&a), before, "one Undo takes the whole proposal back");
            } else {
                assert_eq!(slides(&a), before);
            }
        }
    }

    #[test]
    fn a_chat_completions_turn_holds_the_first_proposal_and_refuses_the_second() {
        let mut a = app();
        let ctx = egui::Context::default();
        let shared = shared(&ctx);
        let args =
            json!({"summary": "New slide", "changes": [{"explanation": "x", "steps": [{"command": "slide.new", "params": {"title": "Next"}}]}]})
                .to_string();
        {
            let mut st = shared.lock().unwrap();
            st.service = Service::Other { provider: "other", address: LOCAL_ADDRESS.into(), model: "llama".into() };
        }
        answer(
            &shared,
            json!({"choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant", "content": null, "tool_calls": [
                {"id": "c1", "type": "function", "function": {"name": "propose_changes", "arguments": args}},
                {"id": "c2", "type": "function", "function": {"name": "propose_changes", "arguments": args}},
                {"id": "c3", "type": "function", "function": {"name": "read_slide", "arguments": "{"}}
            ]}}]}),
        );
        tick(&mut a, &ctx);
        let before = slides(&a);
        let mut st = shared.lock().unwrap();
        assert_eq!(st.approval.as_ref().map(|x| x.tool_use_id.as_str()), Some("c1"));
        decide(&mut a, &mut st, true);
        assert!(slides(&a) > before);
        let tools: Vec<&Value> = st.messages.iter().filter(|m| m["role"] == "tool").collect();
        assert_eq!(tools.len(), 3);
        for id in ["c2", "c3"] {
            assert!(tools.iter().any(|m| m["tool_call_id"] == id && m["content"].as_str().is_some_and(|c| c.starts_with("Error"))), "{id}");
        }
    }

    #[test]
    fn a_command_typed_as_text_waits_for_apply_like_a_real_call() {
        // Small local models often write the call as the reply's text.
        let mut a = app();
        let ctx = egui::Context::default();
        let shared = shared(&ctx);
        shared.lock().unwrap().service = Service::Other { provider: "other", address: LOCAL_ADDRESS.into(), model: "qwen".into() };
        let text = "```json\n{\"name\": \"slide.new\", \"arguments\": {\"title\": \"Next\"}}\n```";
        answer(&shared, json!({"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": text}}]}));
        tick(&mut a, &ctx);
        let before = slides(&a);
        let mut st = shared.lock().unwrap();
        assert!(st.approval.is_some(), "the typed call became a proposal");
        decide(&mut a, &mut st, true);
        assert!(slides(&a) > before);
        assert!(text_call("Here is {\"name\": \"slide.new\"} in a sentence").is_none());
        assert!(text_call("{\"name\": \"file.save\", \"arguments\": {}}").is_some_and(|(n, _)| n == "propose_changes"));
    }

    #[test]
    fn spending_counts_tokens_and_a_local_model_costs_nothing() {
        let mut a = app();
        let ctx = egui::Context::default();
        let shared = shared(&ctx);
        shared.lock().unwrap().claude_model = "claude-sonnet-5-5".into();
        answer(
            &shared,
            json!({"stop_reason": "end_turn", "content": [{"type": "text", "text": "Done"}],
                   "usage": {"input_tokens": 2000, "output_tokens": 500, "cache_read_input_tokens": 1000}}),
        );
        tick(&mut a, &ctx);
        let (spent, input) = {
            let st = shared.lock().unwrap();
            assert_eq!(st.session_usage.requests, 1);
            (st.session_usage.estimated_usd, st.session_usage.total_input())
        };
        assert!(spent > 0.0);
        shared.lock().unwrap().service = Service::Other { provider: "other", address: LOCAL_ADDRESS.into(), model: "llama".into() };
        answer(
            &shared,
            json!({"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": "Hi"}}],
                   "usage": {"prompt_tokens": 1500, "completion_tokens": 250}}),
        );
        tick(&mut a, &ctx);
        let st = shared.lock().unwrap();
        assert_eq!(st.session_usage.requests, 2);
        assert!(st.session_usage.total_input() > input);
        assert!((st.session_usage.estimated_usd - spent).abs() < 1e-12, "a model on this computer adds nothing");
        assert_eq!(format_usd(0.0), "$0.00");
    }

    #[test]
    fn only_this_computer_counts_as_local() {
        let svc = |address: &str| Service::Other { provider: "other", address: address.into(), model: "m".into() };
        assert!(svc(LOCAL_ADDRESS).local());
        assert!(svc("http://127.0.0.1:8080/v1").local());
        assert!(svc("http://[::1]:8080/v1").local());
        assert!(!svc("http://localhost.example.com/v1").local());
        assert!(!svc("https://api.example.com/v1").local());
        assert!(!Service::Claude.local());
    }

    #[cfg(unix)]
    #[test]
    fn keys_are_kept_owner_only() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("dais-assistant-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A key file left readable by others is narrowed when the key is saved again.
        std::fs::write(dir.join(KEY_FILE), "old").unwrap();
        std::fs::set_permissions(dir.join(KEY_FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
        save_key_in(&dir, &Service::Claude, "  sk-test-key \n").unwrap();
        let mode = std::fs::metadata(dir.join(KEY_FILE)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode & 0o077, 0, "no one else can read or write the key (mode {mode:o})");
        assert_eq!(read_key_in(&dir, &Service::Claude).as_deref(), Some("sk-test-key"));
        let kimi = Service::Other { provider: "kimi", address: String::new(), model: String::new() };
        assert_eq!(read_key_in(&dir, &kimi), None, "each service keeps its own key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_pane_opens_from_the_rail_with_its_spend_footer() {
        use egui_kittest::kittest::Queryable;
        let mut app = app();
        app.sedge.shell = true;
        app.ui.setup_done = true;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui_state(
            |ui, app: &mut SlideApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        h.get_by_label("Assistant").click();
        h.run_steps(3);
        assert_eq!(h.state().ui.pane.as_deref(), Some("assistant"));
        h.get_by_label("Estimated spend");
    }
}
