//! Puts one question with pictures to the AI that the user has chosen. Claude goes through its own library, Gemini and
//! OpenAI through the protocol that they share, and a local model through Ollama.

use crate::ai::{AiError, Quality};
use anthropic::types::messages::{
    Base64ImageSourceMediaType, CacheControl, ContentBlockParam, EffortLevel, ImageBlockParam, MessageCreateParams, MessageParam,
    OutputConfig, StopReason, TextBlockParam, Usage,
};
use anthropic::{ApiErrorKind, CallError, Client};
use base64::{Engine, prelude::BASE64_STANDARD};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Maker {
    Claude,
    Gemini,
    OpenAi,
    /// A model that runs on this computer.
    Local,
}

impl Maker {
    fn model(self, quality: Quality) -> &'static str {
        match (self, quality) {
            (Maker::Claude, Quality::Fast) => "claude-haiku-5-5",
            (Maker::Claude, Quality::Precise) => "claude-sonnet-5-6",
            (Maker::Gemini, Quality::Fast) => "gemini-3.5-flash-lite",
            (Maker::Gemini, Quality::Precise) => "gemini-4-hydrogen",
            (Maker::OpenAi, Quality::Fast) => "gpt-6-luna",
            (Maker::OpenAi, Quality::Precise) => "gpt-6.1-terra",
            // The user chooses it by name.
            (Maker::Local, _) => "",
        }
    }

    /// Dollars per million tokens, prices from December 2026: input, output, and input that the API
    /// puts aside for the next requests or already has from an earlier one.
    fn price(self, quality: Quality) -> [f64; 4] {
        match (self, quality) {
            (Maker::Claude, Quality::Fast) => [0.10, 0.50, 0.125, 0.01],
            (Maker::Claude, Quality::Precise) => [2.0, 10.0, 2.50, 0.10],
            (Maker::Gemini, Quality::Fast) => [0.30, 2.50, 0.30, 0.03],
            (Maker::Gemini, Quality::Precise) => [1.50, 7.50, 1.875, 0.075],
            (Maker::OpenAi, Quality::Fast) => [0.10, 0.50, 0.125, 0.01],
            (Maker::OpenAi, Quality::Precise) => [1.0, 5.0, 1.25, 0.05],
            (Maker::Local, _) => [0.0; 4],
        }
    }

    /// Where the user looks after the key and the credit.
    fn console(self) -> &'static str {
        match self {
            Maker::Claude => "the Claude Console",
            Maker::Gemini => "Google AI Studio",
            Maker::OpenAi => "the OpenAI Platform",
            Maker::Local => "Ollama",
        }
    }
}

/// What one request used, in tokens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tokens {
    input: f64,
    output: f64,
    stored: f64,
    known: f64,
}

impl Tokens {
    fn cost(self, maker: Maker, quality: Quality) -> f64 {
        let [input, output, stored, known] = maker.price(quality);
        (self.input * input + self.output * output + self.stored * stored + self.known * known) / 1e6
    }

    fn of_claude(usage: &Usage) -> Self {
        let count = |tokens: Option<i64>| tokens.unwrap_or(0) as f64;
        Self {
            input: usage.input_tokens as f64,
            output: usage.output_tokens as f64,
            stored: count(usage.cache_creation_input_tokens),
            known: count(usage.cache_read_input_tokens),
        }
    }

    /// Here the input counts all tokens, also the stored and the known ones.
    fn of_chat(usage: &Value) -> Self {
        let count = |path: &str| usage.pointer(path).and_then(Value::as_f64).unwrap_or(0.0);
        let input = count("/prompt_tokens");
        let known = count("/prompt_tokens_details/cached_tokens");
        let stored = count("/prompt_tokens_details/cache_write_tokens");
        // Gemini leaves its thinking out of the answer's tokens, but charges for it and counts it in the total.
        let output = count("/completion_tokens").max(count("/total_tokens") - input);
        Self { input: (input - known - stored).max(0.0), output, stored, known }
    }
}

pub(crate) enum Part {
    Text(String),
    Jpeg(Vec<u8>),
}

#[derive(Default)]
pub(crate) struct Question {
    /// Instructions. The first part is the same for many files.
    pub system: Vec<String>,
    /// More files follow at once, so the first part of the instructions is worth keeping for them.
    pub many: bool,
    pub parts: Vec<Part>,
}

/// Room for the answer together with the thinking before it.
const MAX_TOKENS: u32 = 8000;

/// An AI that is ready to be asked.
pub enum Ai {
    Claude(Client),
    Chat(Chat),
    Local(Local),
}

impl Ai {
    /// `model` is the name of a local model, the others follow from the quality.
    pub fn new(maker: Maker, key: &str, model: &str) -> Result<Self, AiError> {
        let key = key.trim();
        // A big folder can run into the limit of requests per minute, which passes after a short wait.
        match maker {
            Maker::Claude => Client::builder().api_key(key).max_retries(RETRIES).build().map(Ai::Claude).map_err(|_| bad_format()),
            Maker::Gemini => Chat::new(maker, key, "https://generativelanguage.googleapis.com/v1beta/openai").map(Ai::Chat),
            Maker::OpenAi => Chat::new(maker, key, "https://api.openai.com/v1").map(Ai::Chat),
            Maker::Local if model.is_empty() => Err(stop("Choose a local model first.")),
            Maker::Local => Ok(Ai::Local(Local { address: OLLAMA.into(), model: model.into() })),
        }
    }

    /// The smallest possible request: checks the key and the account balance.
    pub async fn check(&self) -> Result<(), AiError> {
        match self {
            Ai::Claude(client) => {
                let params = MessageCreateParams::new(Maker::Claude.model(Quality::Fast), [MessageParam::user("Reply with: ok")], 256);
                client.messages().create(params).await.map(|_| ()).map_err(explain)
            }
            Ai::Chat(chat) => {
                let body = json!({
                    "model": chat.maker.model(Quality::Fast),
                    "messages": [{"role": "user", "content": "Reply with: ok"}],
                    "reasoning_effort": "low",
                    // OpenAI refuses the whole request when the thinking does not fit. Only what is used costs money.
                    "max_completion_tokens": 2000,
                });
                chat.send(&body).await.map(|_| ())
            }
            Ai::Local(local) => local.check().await,
        }
    }

    /// The answer and its price in dollars.
    pub(crate) async fn ask<T: DeserializeOwned + JsonSchema + Send + 'static>(
        &self,
        quality: Quality,
        question: Question,
    ) -> Result<(T, f64), AiError> {
        match self {
            Ai::Claude(client) => {
                let reply = client.messages().parse::<T>(claude_request(quality, question)).await.map_err(explain)?;
                let cost = Tokens::of_claude(&reply.message.usage).cost(Maker::Claude, quality);
                let answer = match reply.message.stop_reason {
                    Some(StopReason::EndTurn) => reply.parsed_output.map_err(|_| skip(WRONG_FORMAT)),
                    Some(StopReason::Refusal) => Err(skip(DECLINED)),
                    _ => Err(skip(CUT_OFF)),
                };
                paid(answer, cost)
            }
            Ai::Chat(chat) => {
                let reply = chat.send(&chat_request(chat.maker, quality, question, schema::<T>())).await?;
                let choice = &reply["choices"][0];
                let refused = choice["message"]["refusal"].as_str().is_some_and(|why| !why.is_empty());
                let answer = match choice["finish_reason"].as_str() {
                    Some("content_filter") => Err(skip(DECLINED)),
                    _ if refused => Err(skip(DECLINED)),
                    Some("stop") => read(&choice["message"]["content"]),
                    _ => Err(skip(CUT_OFF)),
                };
                paid(answer, Tokens::of_chat(&reply["usage"]).cost(chat.maker, quality))
            }
            Ai::Local(local) => Ok((local.ask(question).await?, 0.0)),
        }
    }
}

const DECLINED: &str = "The AI declined to look at this file. Skip it or process it separately.";
const CUT_OFF: &str = "The AI answer was cut off. Try again.";
const WRONG_FORMAT: &str = "The AI answered in the wrong format. Try again.";
const BUSY: &str = "The AI service is busy. Try again in a few minutes.";
const TOO_SLOW: &str = "The AI did not answer in time. Try again.";
const OFFLINE: &str = "Cannot reach the AI service. Check your internet connection.";
const BAD_KEY: &str = "The API key is invalid or has been deleted.";
const RETRIES: u32 = 5;

/// An error of one file.
pub(crate) fn skip(message: &str) -> AiError {
    AiError { message: message.into(), ..Default::default() }
}

/// An error that the next files would run into too.
fn stop(message: impl Into<String>) -> AiError {
    AiError { message: message.into(), fatal: true, ..Default::default() }
}

fn bad_format() -> AiError {
    stop("The API key has an invalid format.")
}

fn no_funds(maker: Maker) -> AiError {
    stop(format!("Your API account is out of credit. Add credit in {}.", maker.console()))
}

fn spending_limit(maker: Maker) -> AiError {
    stop(format!("This API key has reached its spending limit. You can change the limit in {}.", maker.console()))
}

/// An answer that cannot be used costs as much as a good one.
fn paid<T>(answer: Result<T, AiError>, cost: f64) -> Result<(T, f64), AiError> {
    answer.map(|answer| (answer, cost)).map_err(|error| AiError { cost, ..error })
}

fn read<T: DeserializeOwned>(content: &Value) -> Result<T, AiError> {
    serde_json::from_str(content.as_str().unwrap_or_default()).map_err(|_| skip(WRONG_FORMAT))
}

pub(crate) fn claude_request(quality: Quality, question: Question) -> MessageCreateParams {
    let content: Vec<ContentBlockParam> = question
        .parts
        .into_iter()
        .map(|part| match part {
            Part::Text(text) => ContentBlockParam::text(text),
            Part::Jpeg(bytes) => ImageBlockParam::from_bytes(bytes, Base64ImageSourceMediaType::Jpeg).into(),
        })
        .collect();
    let mut system: Vec<TextBlockParam> = question.system.into_iter().map(TextBlockParam::new).collect();
    if question.many && !system.is_empty() {
        let first = system.remove(0).cache_control(CacheControl::ephemeral());
        system.insert(0, first);
    }
    let params = MessageCreateParams::new(Maker::Claude.model(quality), [MessageParam::user(content)], i64::from(MAX_TOKENS))
        .output_config(OutputConfig::new().effort(EffortLevel::Low));
    if system.is_empty() { params } else { params.system(system) }
}

fn chat_request(maker: Maker, quality: Quality, question: Question, schema: Value) -> Value {
    let parts: Vec<Value> = question
        .parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => json!({"type": "text", "text": text}),
            Part::Jpeg(bytes) => {
                let url = format!("data:image/jpeg;base64,{}", BASE64_STANDARD.encode(bytes));
                json!({"type": "image_url", "image_url": {"url": url, "detail": "high"}})
            }
        })
        .collect();
    let mut messages = Vec::new();
    if !question.system.is_empty() {
        messages.push(json!({"role": "system", "content": question.system.join("\n\n")}));
    }
    messages.push(json!({"role": "user", "content": parts}));
    let mut body = json!({
        "model": maker.model(quality),
        "messages": messages,
        "response_format": {"type": "json_schema", "json_schema": {"name": "answer", "strict": true, "schema": schema}},
        "reasoning_effort": "low",
        "max_completion_tokens": MAX_TOKENS,
    });
    if maker == Maker::OpenAi {
        // Otherwise OpenAI keeps the pictures and the answers in the user's account.
        body["store"] = json!(false);
    }
    body
}

/// The shape of the answer, without the details that not every maker takes.
fn schema<T: JsonSchema>() -> Value {
    let settings = schemars::generate::SchemaSettings::draft2020_12().with(|settings| settings.inline_subschemas = true);
    let mut schema = settings.into_generator().into_root_schema_for::<T>().to_value();
    simplify(&mut schema);
    schema
}

fn simplify(schema: &mut Value) {
    let Some(schema) = schema.as_object_mut() else { return };
    schema.retain(|name, _| ["type", "description", "properties", "items", "required"].contains(&name.as_str()));
    if let Some(items) = schema.get_mut("items") {
        simplify(items);
    }
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.values_mut().for_each(simplify);
        schema.insert("additionalProperties".into(), json!(false));
    }
}

/// The protocol of OpenAI, which Gemini understands too.
pub struct Chat {
    maker: Maker,
    address: String,
    http: reqwest::Client,
}

impl Chat {
    /// `address` can also lead to another server with the same protocol, for tests.
    pub fn new(maker: Maker, key: &str, address: &str) -> Result<Self, AiError> {
        let mut secret = reqwest::header::HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| bad_format())?;
        secret.set_sensitive(true);
        let headers = [(reqwest::header::AUTHORIZATION, secret)].into_iter().collect();
        let http = http(Duration::from_secs(600)).default_headers(headers).build().map_err(|e| stop(format!("AI connection error: {e}")))?;
        Ok(Self { maker, address: address.into(), http })
    }

    async fn send(&self, body: &Value) -> Result<Value, AiError> {
        let mut tries = 0;
        loop {
            let reply = self.http.post(format!("{}/chat/completions", self.address)).json(body).send().await.map_err(offline)?;
            let status = reply.status().as_u16();
            let wait = reply.headers().get("retry-after").and_then(|value| value.to_str().ok()?.parse().ok());
            let text = reply.text().await.map_err(offline)?;
            if status == 200 {
                return serde_json::from_str(&text).map_err(|_| skip(WRONG_FORMAT));
            }
            let error = self.explain(status, &text);
            if error.fatal || tries == RETRIES || !matches!(status, 429 | 500 | 502 | 503) {
                return Err(error);
            }
            tokio::time::sleep(Duration::from_secs(wait.unwrap_or(1 << tries).min(60))).await;
            tries += 1;
        }
    }

    fn explain(&self, status: u16, text: &str) -> AiError {
        let body: Value = serde_json::from_str(text).unwrap_or_default();
        // Gemini puts the error in a list.
        let error = body.get(0).unwrap_or(&body).get("error").cloned().unwrap_or_default();
        let field = |name: &str| error[name].as_str().unwrap_or_default();
        let (code, message) = (field("code"), field("message"));
        match status {
            _ if code.ends_with("spend_limit_exceeded") || code.ends_with("usage_limit_exceeded") => spending_limit(self.maker),
            402 => no_funds(self.maker),
            _ if code == "credit_balance_exhausted" || field("type") == "insufficient_quota" || code == "insufficient_quota" => no_funds(self.maker),
            401 => stop(BAD_KEY),
            400 if message.to_lowercase().contains("valid api key") => stop(BAD_KEY),
            400 if field("status") == "FAILED_PRECONDITION" => {
                stop(format!("Free use is not available in your country. Set up billing in {}.", self.maker.console()))
            }
            403 => stop(format!("This API key has no access to the selected model. {message}").trim()),
            404 => stop("The selected model is no longer available. Look for a newer version of Kadrigo."),
            429 => skip("Your API account does not allow more requests right now. Wait a minute and try again."),
            500.. => skip(BUSY),
            _ => skip(&format!("The AI service reported an error: {}", if message.is_empty() { status.to_string() } else { message.into() })),
        }
    }
}

fn http(timeout: Duration) -> reqwest::ClientBuilder {
    reqwest::Client::builder().timeout(timeout).connect_timeout(Duration::from_secs(20))
}

fn offline(error: reqwest::Error) -> AiError {
    if error.is_timeout() && !error.is_connect() { skip(TOO_SLOW) } else { stop(OFFLINE) }
}

const OLLAMA: &str = "http://127.0.0.1:11434";
const NOT_RUNNING: &str = "Ollama is not running on this computer. Start it and try again.";

/// A model in Ollama, on the user's own graphics card.
pub struct Local {
    address: String,
    model: String,
}

impl Local {
    async fn send(address: &str, path: &str, body: Option<&Value>) -> Result<Value, AiError> {
        // Without a good graphics card one answer can take minutes. A proxy has nothing to do with this computer.
        let http = http(Duration::from_secs(1800)).no_proxy().build().map_err(|_| stop(NOT_RUNNING))?;
        let url = format!("{address}{path}");
        let request = match body {
            Some(body) => http.post(url).json(body),
            None => http.get(url),
        };
        let failed = |error: reqwest::Error| if error.is_connect() { stop(NOT_RUNNING) } else { skip(TOO_SLOW) };
        let reply = request.send().await.map_err(failed)?;
        let status = reply.status().as_u16();
        let value: Value = serde_json::from_str(&reply.text().await.map_err(failed)?).unwrap_or_default();
        match status {
            200 => Ok(value),
            404 => Err(stop("Ollama does not have this model any more. Choose another one.")),
            _ => Err(skip(&format!("Ollama reported an error: {}", value["error"].as_str().unwrap_or("unknown")))),
        }
    }

    async fn check(&self) -> Result<(), AiError> {
        Self::send(&self.address, "/api/show", Some(&json!({"model": self.model}))).await.map(|_| ())
    }

    async fn ask<T: DeserializeOwned + JsonSchema>(&self, question: Question) -> Result<T, AiError> {
        let mut text = Vec::new();
        let mut pictures = Vec::new();
        for part in question.parts {
            match part {
                Part::Text(line) => text.push(line),
                Part::Jpeg(bytes) => pictures.push(BASE64_STANDARD.encode(bytes)),
            }
        }
        let schema = schema::<T>();
        // Ollama only holds the model to the schema, without showing it, so the model would not know what each part means.
        text.push(format!("\nAnswer with JSON that follows this schema:\n{schema}"));
        let mut messages = Vec::new();
        if !question.system.is_empty() {
            messages.push(json!({"role": "system", "content": question.system.join("\n\n")}));
        }
        messages.push(json!({"role": "user", "content": text.join("\n"), "images": pictures}));
        let body = json!({
            "model": self.model,
            "messages": messages,
            "format": schema,
            "stream": false,
            "think": false,
            // The usual 4096 tokens are not enough for the instructions, six frames and the answer.
            "options": {"num_ctx": 12288, "num_predict": 2500, "temperature": 0.2},
        });
        let reply = Self::send(&self.address, "/api/chat", Some(&body)).await?;
        if reply["done_reason"] != "stop" {
            return Err(skip(CUT_OFF));
        }
        read(&reply["message"]["content"])
    }
}

/// Names of the models in Ollama that can see pictures and run on this computer.
pub async fn local_models() -> Result<Vec<String>, AiError> {
    models_at(OLLAMA).await
}

async fn models_at(address: &str) -> Result<Vec<String>, AiError> {
    let list = Local::send(address, "/api/tags", None).await?;
    let mut names = Vec::new();
    for model in list["models"].as_array().into_iter().flatten() {
        let name = model["name"].as_str().unwrap_or_default();
        // Ollama also lists models that run on somebody else's servers.
        if name.is_empty() || name.ends_with("cloud") || model["remote_host"].as_str().is_some_and(|host| !host.is_empty()) {
            continue;
        }
        let Ok(about) = Local::send(address, "/api/show", Some(&json!({"model": name}))).await else { continue };
        if about["capabilities"].as_array().is_some_and(|can| can.contains(&json!("vision"))) {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

fn explain(error: CallError) -> AiError {
    match &error {
        CallError::Api(api) => match api.kind() {
            ApiErrorKind::Authentication => stop(BAD_KEY),
            ApiErrorKind::PaymentRequired => no_funds(Maker::Claude),
            ApiErrorKind::PermissionDenied => stop("This API key has no access to the selected model."),
            // A spending limit comes as a bad request or, for the limit of the whole account, as too many requests.
            ApiErrorKind::BadRequest | ApiErrorKind::RateLimit if api.to_string().contains("API usage limits") => spending_limit(Maker::Claude),
            ApiErrorKind::RateLimit => skip("Too many requests at once. Wait a minute and try again."),
            // The API also reports missing credit as an ordinary bad request.
            ApiErrorKind::BadRequest if api.to_string().contains("credit balance") => no_funds(Maker::Claude),
            ApiErrorKind::Overloaded | ApiErrorKind::ServiceUnavailable => skip(BUSY),
            _ => skip(&format!("The AI service reported an error: {api}")),
        },
        CallError::Timeout(_) => skip(TOO_SLOW),
        CallError::Connection(_) => stop(OFFLINE),
        other => skip(&format!("AI connection error: {other}")),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use anthropic::transport::mock::MockHttpClient;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    #[derive(Debug, Deserialize, JsonSchema, PartialEq)]
    struct Answer {
        /// What it is called.
        title: String,
        marks: Vec<Mark>,
    }

    #[derive(Debug, Deserialize, JsonSchema, PartialEq)]
    struct Mark {
        pictures: Vec<usize>,
    }

    /// A server that gives these answers in turn, and passes on what it was asked.
    pub fn server(answers: Vec<(u16, Value)>) -> (String, mpsc::Receiver<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (asked, questions) = mpsc::channel();
        std::thread::spawn(move || {
            for (status, answer) in answers {
                let mut stream = BufReader::new(listener.accept().unwrap().0);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") {
                    stream.read_line(&mut head).unwrap();
                }
                let length = head.to_lowercase().split("content-length: ").nth(1).map_or(0, |rest| rest.lines().next().unwrap().parse().unwrap());
                let mut body = vec![0; length];
                stream.read_exact(&mut body).unwrap();
                asked.send((head, serde_json::from_slice(&body).unwrap_or_default())).unwrap();
                let answer = answer.to_string();
                let head = format!("HTTP/1.1 {status} X\r\nretry-after: 0\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", answer.len());
                stream.get_mut().write_all((head + &answer).as_bytes()).unwrap();
            }
        });
        (address, questions)
    }

    fn question() -> Question {
        Question { system: vec!["Rules".into(), "License".into()], many: false, parts: vec![Part::Jpeg(vec![0xff, 0xd8]), Part::Text("Look".into())] }
    }

    fn chat(maker: Maker, address: &str) -> Ai {
        Ai::Chat(Chat::new(maker, "secret", address).unwrap())
    }

    fn answer(finish: &str, content: &str) -> Value {
        json!({
            "choices": [{"finish_reason": finish, "message": {"role": "assistant", "content": content}}],
            "usage": {"prompt_tokens": 3000, "completion_tokens": 400, "total_tokens": 3600, "prompt_tokens_details": {"cached_tokens": 1000}},
        })
    }

    #[tokio::test]
    async fn asks_openai_and_counts_the_price() {
        let (address, questions) = server(vec![(200, answer("stop", r#"{"title":"Sea","marks":[{"pictures":[1]}]}"#))]);
        let (got, cost) = chat(Maker::OpenAi, &address).ask::<Answer>(Quality::Precise, question()).await.unwrap();
        assert_eq!(got, Answer { title: "Sea".into(), marks: vec![Mark { pictures: vec![1] }] });
        // 2000 new tokens, 1000 known ones, 400 of the answer and 200 of thinking.
        assert!((cost - (2000.0 * 1.0 + 1000.0 * 0.05 + 600.0 * 5.0) / 1e6).abs() < 1e-9, "{cost}");

        let (head, body) = questions.recv().unwrap();
        assert!(head.starts_with("POST /chat/completions") && head.to_lowercase().contains("authorization: bearer secret"), "{head}");
        assert_eq!((&body["model"], &body["store"], &body["reasoning_effort"]), (&json!("gpt-6.1-terra"), &json!(false), &json!("low")));
        assert_eq!(body["messages"][0], json!({"role": "system", "content": "Rules\n\nLicense"}));
        assert_eq!(body["messages"][1]["content"][0]["image_url"]["url"], "data:image/jpeg;base64,/9g=");
        assert_eq!(
            body["response_format"]["json_schema"]["schema"],
            json!({
                "type": "object", "additionalProperties": false, "required": ["title", "marks"],
                "properties": {
                    "title": {"type": "string", "description": "What it is called."},
                    "marks": {"type": "array", "items": {
                        "type": "object", "additionalProperties": false, "required": ["pictures"],
                        "properties": {"pictures": {"type": "array", "items": {"type": "integer"}}},
                    }},
                },
            })
        );
    }

    #[tokio::test]
    async fn waits_when_there_are_too_many_requests() {
        let busy = json!([{"error": {"code": 429, "message": "Resource has been exhausted (e.g. check quota).", "status": "RESOURCE_EXHAUSTED"}}]);
        let (address, questions) = server(vec![(429, busy), (200, answer("stop", r#"{"title":"Sea","marks":[]}"#))]);
        let (got, _) = chat(Maker::Gemini, &address).ask::<Answer>(Quality::Fast, question()).await.unwrap();
        assert_eq!(got.title, "Sea");
        let (_, body) = questions.recv().unwrap();
        assert_eq!((&body["model"], body.get("store")), (&json!("gemini-3.5-flash-lite"), None));
    }

    #[tokio::test]
    async fn broken_answers_are_errors_of_one_file() {
        for (finish, content, message) in [("length", "{\"ti", CUT_OFF), ("content_filter", "", DECLINED), ("stop", "Sure!", WRONG_FORMAT)] {
            let (address, _questions) = server(vec![(200, answer(finish, content))]);
            let error = chat(Maker::OpenAi, &address).ask::<Answer>(Quality::Fast, question()).await.unwrap_err();
            assert!(!error.fatal && error.message == message && error.cost > 0.0, "{error:?}");
        }
    }

    #[test]
    fn errors_of_other_makers_are_explained() {
        let explain = |maker, status, body: Value| Chat::new(maker, "x", "").unwrap().explain(status, &body.to_string());
        let gemini = |code: u16, status: &str, message: &str| json!([{"error": {"code": code, "status": status, "message": message}}]);
        let openai = |kind: &str, code: &str| json!({"error": {"message": "No.", "type": kind, "code": code}});
        for (maker, status, body, fatal, part) in [
            // The real answer from December 2026.
            (Maker::Gemini, 400, gemini(400, "INVALID_ARGUMENT", "Please pass a valid API key"), true, "invalid or has been deleted"),
            (Maker::Gemini, 400, gemini(400, "FAILED_PRECONDITION", "User location is not supported"), true, "billing in Google AI Studio"),
            (Maker::Gemini, 402, gemini(402, "RESOURCE_EXHAUSTED", "Depleted"), true, "out of credit"),
            (Maker::Gemini, 503, gemini(503, "UNAVAILABLE", "Overloaded"), false, "busy"),
            (Maker::OpenAi, 401, openai("invalid_request_error", "invalid_api_key"), true, "invalid or has been deleted"),
            (Maker::OpenAi, 429, openai("insufficient_quota", "credit_balance_exhausted"), true, "credit in the OpenAI Platform"),
            (Maker::OpenAi, 429, openai("insufficient_quota", "project_spend_limit_exceeded"), true, "spending limit"),
            (Maker::OpenAi, 429, openai("requests", "rate_limit_exceeded"), false, "Wait a minute"),
            (Maker::OpenAi, 404, openai("invalid_request_error", "model_not_found"), true, "newer version"),
            (Maker::OpenAi, 400, openai("invalid_request_error", "other"), false, "No."),
        ] {
            let error = explain(maker, status, body);
            assert!(error.fatal == fatal && error.message.contains(part), "{status}: {}", error.message);
        }
    }

    #[tokio::test]
    async fn asks_a_local_model_for_free() {
        let reply = json!({"message": {"role": "assistant", "content": r#"{"title":"Sea","marks":[]}"#}, "done_reason": "stop"});
        let (address, questions) = server(vec![(200, reply)]);
        let ai = Ai::Local(Local { address, model: "qwen3-vl:4b".into() });
        let (got, cost) = ai.ask::<Answer>(Quality::Fast, question()).await.unwrap();
        assert_eq!((got.title.as_str(), cost), ("Sea", 0.0));
        let (head, body) = questions.recv().unwrap();
        assert!(head.starts_with("POST /api/chat"));
        let message = &body["messages"][1];
        assert_eq!(message["images"], json!(["/9g="]));
        assert!(message["content"].as_str().is_some_and(|text| text.starts_with("Look\n") && text.contains("What it is called.")), "{message}");
        assert_eq!((&body["model"], &body["format"]["type"]), (&json!("qwen3-vl:4b"), &json!("object")));
    }

    #[tokio::test]
    async fn lists_local_models_that_can_see() {
        let models = json!({"models": [{"name": "qwen3-vl:4b"}, {"name": "llama3:8b"}, {"name": "qwen3-vl:235b-cloud"}]});
        let (address, _questions) =
            server(vec![(200, models), (200, json!({"capabilities": ["completion", "vision"]})), (200, json!({"capabilities": ["completion"]}))]);
        assert_eq!(models_at(&address).await.unwrap(), ["qwen3-vl:4b"]);

        let error = models_at("http://127.0.0.1:9").await.unwrap_err();
        assert!(error.fatal && error.message == NOT_RUNNING);
    }

    #[tokio::test]
    async fn a_reached_spending_limit_stops_the_work() {
        let limits = [
            (400, "invalid_request_error", "You have reached your specified workspace API usage limits. You will regain access on 2027-01-01 at 00:00 UTC."),
            (429, "rate_limit_error", "You have reached your API usage limits: your organization has crossed its monthly API usage threshold."),
        ];
        for (status, kind, message) in limits {
            let api = MockHttpClient::new();
            // The answer to a rate limit is repeated for every retry.
            for _ in 0..3 {
                api.push_json(status, json!({"type": "error", "error": {"type": kind, "message": message}}));
            }
            let error = Ai::Claude(api.client()).check().await.unwrap_err();
            assert!(error.fatal && error.message.contains("reached its spending limit"), "{}", error.message);
        }
    }

    /// Connects to the real services, so it runs only on request (`--ignored`). A wrong key costs nothing.
    #[tokio::test]
    #[ignore]
    async fn bad_keys_are_explained() {
        for (maker, key) in [(Maker::Claude, "sk-ant-not-real"), (Maker::Gemini, "not-real"), (Maker::OpenAi, "sk-not-real")] {
            let error = Ai::new(maker, key, "").unwrap().check().await.unwrap_err();
            assert!(error.fatal && error.message == BAD_KEY, "{maker:?}: {}", error.message);
        }
    }
}
