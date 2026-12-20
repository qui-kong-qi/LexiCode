//! OpenAI-compatible chat completion client used to explain terms.

use crate::settings::{AnswerStyle, Settings};
use crate::term::{normalize_term, split_identifier};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::time::Duration;

/// 提示词/缓存格式版本：改了系统提示词、输出结构或缓存 key 组成时递增，
/// 让旧的查询缓存自然失效（C-续6 的 `lookup_cache.prompt_version`）。
pub const PROMPT_VERSION: &str = "v3-2026-12-20";

const SYSTEM_PROMPT_COMPACT: &str = r#"你是一名资深程序员兼英语词典编辑。用户会给你一个英文单词、短语，或来自代码里的标识符（可能是 camelCase、snake_case、缩写、领域复合词）。

请严格按下面的 Markdown 结构输出，不要输出任何开场白或结束语：

### 词义
<用 1 到 2 句话说明它是什么、常见含义是什么>

### 拆分
- 若输入是编程标识符：逐个列出拆分出的词根并给出含义，例如 `get`（获取）+ `User`（用户）+ `By`（按）+ `Id`（标识符）
- 若输入是普通单词：给出词根 / 词缀与构词方式
- 若确实无法拆分：写「无需拆分」

### 编程语境
<在编程或工程里它指什么、通常出现在哪里，1 到 2 句>

要求：
- 全文控制在 150 到 250 字，信息密度高，不写空话。
- 不要写「易混与示例」、不要贴代码块、不要客套或重复用户输入。
- 输入是代码标识符时，必须把拆分出来的每一段都解释清楚。
- 输入是中文时，给出对应的英文表达和用法。
- 不确定的冷门缩写要明确说「不确定」，不要编造。"#;

const SYSTEM_PROMPT_DETAILED: &str = r#"你是一名资深程序员兼英语词典编辑。用户会给你一个英文单词、短语，或来自代码里的标识符（可能是 camelCase、snake_case、缩写、领域复合词）。

请严格按下面的 Markdown 结构输出，不要输出任何开场白或结束语：

### 一句话
<一句话说清楚它是什么，不超过 30 字>

### 词义
- <常见含义 1>
- <常见含义 2（如果没有就省略）>

### 拆分
- 若输入是编程标识符：逐个列出拆分出的词根并给出中文意思，例如 `get`（获取）+ `User`（用户）+ `By`（按）+ `Id`（标识符）
- 若输入是普通单词：给出词根 / 词缀与构词方式
- 若确实无法拆分：写「无需拆分」

### 编程语境
<在编程或工程里它指什么、通常出现在哪里，2 到 3 句>

### 作用与场景
- <它解决什么问题、什么场景下使用>

### 易混与示例
- <容易混淆的词或常见误用>
- <一个简短的代码片段或例句>

要求：
- 全文控制在 200 到 400 字，信息密度高，不写空话。
- 输入是代码标识符时，必须把拆分出来的每一段都解释清楚。
- 输入是中文时，给出对应的英文表达和用法。
- 不确定的冷门缩写要明确说「不确定」，不要编造。"#;

const SYSTEM_PROMPT_TEXT: &str = r#"你是一名专业的翻译兼技术编辑。用户会给你一段中文或英文文本（通常来自技术文档、代码注释、界面文案或聊天记录）。

请严格按下面的 Markdown 结构输出，不要输出任何开场白或结束语：

### 翻译
<若输入是英文或其它外语：给出通顺、准确、保留技术术语原文的简体中文翻译；若输入本身就是中文：给出对应的英文翻译>

### 要点
- <2 到 4 条：这段话在说什么，以及关键术语/缩写的含义>

### 术语
- <对文本中出现的编程/技术术语逐个简要解释；没有就写「无」>

要求：
- 翻译要自然，不要逐词硬译；代码、命令、专有名词和产品名保留原文。
- 全文控制在 300 到 600 字，信息密度高，不写空话。
- 不确定的地方明确说明，不要编造。"#;

/// 一次成功请求的 token 用量（OpenAI 兼容 `usage` 字段；DeepSeek 额外返回缓存命中数）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    /// DeepSeek：命中上下文缓存的输入 token 数（¥0.02/M 那部分），其它网关通常为 0。
    pub prompt_cache_hit_tokens: u32,
    /// DeepSeek：未命中缓存的输入 token 数。
    pub prompt_cache_miss_tokens: u32,
}

/// 一次解释/翻译的结果：Markdown + 结束原因 + token 用量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    pub markdown: String,
    pub finish_reason: String,
    pub usage: Option<Usage>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExplainMode {
    Term,
    Text,
}

/// 解释一个单词/标识符；`style` 决定用简洁还是详解提示词与 `max_tokens` 上限。
pub fn explain(settings: &Settings, raw_term: &str, style: AnswerStyle) -> Result<Explanation> {
    let term = normalize_term(raw_term);
    if term.is_empty() {
        bail!("没有可查询的词条");
    }
    if term.chars().count() > 200 {
        bail!("词条太长（上限 200 字符），请只选一个单词或标识符");
    }
    explain_request(settings, &term, ExplainMode::Term, style)
}

/// Translate a sentence or paragraph and explain the technical terms it contains.
pub fn explain_text(settings: &Settings, raw_text: &str) -> Result<Explanation> {
    let text = raw_text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        bail!("没有可翻译的文本");
    }
    if text.chars().count() > 4000 {
        bail!("文本太长（上限 4000 字符），请缩短后重试");
    }
    explain_request(settings, &text, ExplainMode::Text, settings.answer_style)
}

/// 流式解释一个单词/标识符（SSE）：模型每返回一段增量就调用一次 `on_delta`。
///
/// 返回的 [`Explanation::markdown`] 是拼接后的完整结果，与 [`explain`] 结构一致；
/// 中途失败时返回错误，调用方可用已收到的增量保留部分内容。
pub fn explain_stream<F: FnMut(&str) + Send>(
    settings: &Settings,
    raw_term: &str,
    style: AnswerStyle,
    on_delta: F,
) -> Result<Explanation> {
    let term = normalize_term(raw_term);
    if term.is_empty() {
        bail!("没有可查询的词条");
    }
    if term.chars().count() > 200 {
        bail!("词条太长（上限 200 字符），请只选一个单词或标识符");
    }
    explain_request_stream(settings, &term, ExplainMode::Term, style, on_delta)
}

/// 流式翻译/解释整句文本（SSE，见 [`explain_text`]）。
pub fn explain_text_stream<F: FnMut(&str) + Send>(
    settings: &Settings,
    raw_text: &str,
    on_delta: F,
) -> Result<Explanation> {
    let text = raw_text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        bail!("没有可翻译的文本");
    }
    if text.chars().count() > 4000 {
        bail!("文本太长（上限 4000 字符），请缩短后重试");
    }
    explain_request_stream(
        settings,
        &text,
        ExplainMode::Text,
        settings.answer_style,
        on_delta,
    )
}

/// 实际发给接口的 `max_tokens`：简洁档最多 600；文本翻译与详解档用设置值。
fn effective_max_tokens(settings: &Settings, mode: ExplainMode, style: AnswerStyle) -> u32 {
    match (mode, style) {
        (ExplainMode::Term, AnswerStyle::Compact) => settings.max_tokens.clamp(1, 600),
        _ => settings.max_tokens.max(1),
    }
}

/// 语言代码 → 人类可读语言名（如 `en-US` → `English`）。
pub fn explain_language_name(code: &str) -> &'static str {
    crate::settings::EXPLAIN_LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, name)| *name)
        .unwrap_or("简体中文")
}

fn language_instruction(code: &str) -> String {
    let name = explain_language_name(code);
    format!(
        "输出语言：{name}（{code}）。请用该语言输出全部解释；词条、标识符拆分与代码片段保持原文。"
    )
}

fn explain_request(
    settings: &Settings,
    content: &str,
    mode: ExplainMode,
    style: AnswerStyle,
) -> Result<Explanation> {
    validate(settings)?;

    let (messages, max_tokens) = build_messages(settings, content, mode, style);
    let value = request(settings, messages, max_tokens)?;

    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .unwrap_or_default();

    if content.is_empty() {
        if let Some(reason) = value["choices"][0]["finish_reason"].as_str() {
            bail!("模型没有返回解释（finish_reason = {reason}），可以尝试调大 max_tokens");
        }
        bail!("模型返回了空内容，请稍后重试");
    }

    let finish_reason = value["choices"][0]["finish_reason"]
        .as_str()
        .unwrap_or("stop")
        .to_string();
    let usage = parse_usage(&value);

    Ok(finish_explanation(content, finish_reason, usage))
}

/// 组装 `messages` 与 `max_tokens`（非流式与流式共用）。
fn build_messages(
    settings: &Settings,
    content: &str,
    mode: ExplainMode,
    style: AnswerStyle,
) -> (Value, u32) {
    let system_base = match (mode, style) {
        (ExplainMode::Term, AnswerStyle::Compact) => SYSTEM_PROMPT_COMPACT,
        (ExplainMode::Term, AnswerStyle::Detailed) => SYSTEM_PROMPT_DETAILED,
        (ExplainMode::Text, _) => SYSTEM_PROMPT_TEXT,
    };
    let system = format!(
        "{system_base}\n\n{}",
        language_instruction(&settings.explain_language)
    );
    let user = match mode {
        ExplainMode::Term => build_user_prompt(content, style, &settings.explain_language),
        ExplainMode::Text => build_text_prompt(content),
    };
    let messages = json!([
        { "role": "system", "content": system },
        { "role": "user", "content": user },
    ]);
    let max_tokens = effective_max_tokens(settings, mode, style);
    (messages, max_tokens)
}

/// 统一收尾：被 `max_tokens` 截断时在末尾追加提醒，避免用户只看到半截解释。
fn finish_explanation(content: &str, finish_reason: String, usage: Option<Usage>) -> Explanation {
    let markdown = if finish_reason == "length" {
        format!(
            "{content}\n\n⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」，或切换到「详解」。"
        )
    } else {
        content.to_string()
    };
    Explanation {
        markdown,
        finish_reason,
        usage,
    }
}

/// 一条 SSE 数据解析后的增量；`content` 可能为空（例如只带 `usage` 的收尾块）。
#[derive(Debug, Default, PartialEq, Eq)]
struct StreamChunk {
    content: Option<String>,
    finish_reason: Option<String>,
    usage: Option<Usage>,
    error: Option<String>,
    done: bool,
}

/// 解析一行 SSE 文本；非 `data:` 行、空行或非法 JSON 返回 `None`（容忍注释行/保活行）。
fn parse_sse_line(line: &str) -> Option<StreamChunk> {
    let line = line.trim_end_matches(['\r', '\n']);
    let data = line.strip_prefix("data:")?.trim();
    if data.is_empty() {
        return None;
    }
    if data == "[DONE]" {
        return Some(StreamChunk {
            done: true,
            ..StreamChunk::default()
        });
    }
    let value: Value = serde_json::from_str(data).ok()?;
    let mut chunk = StreamChunk {
        usage: parse_usage(&value),
        ..StreamChunk::default()
    };
    if let Some(error) = value["error"]["message"]
        .as_str()
        .or_else(|| value["error"].as_str())
    {
        chunk.error = Some(error.to_string());
        return Some(chunk);
    }
    let choice = &value["choices"][0];
    let content = choice["delta"]["content"]
        .as_str()
        .or_else(|| choice["message"]["content"].as_str());
    if let Some(content) = content {
        if !content.is_empty() {
            chunk.content = Some(content.to_string());
        }
    }
    if let Some(reason) = choice["finish_reason"].as_str() {
        if !reason.is_empty() {
            chunk.finish_reason = Some(reason.to_string());
        }
    }
    Some(chunk)
}

/// 流式请求：逐行读取 SSE，累积增量并回调 `on_delta`。
fn explain_request_stream<F: FnMut(&str) + Send>(
    settings: &Settings,
    content: &str,
    mode: ExplainMode,
    style: AnswerStyle,
    mut on_delta: F,
) -> Result<Explanation> {
    validate(settings)?;
    let (messages, max_tokens) = build_messages(settings, content, mode, style);
    let client = build_client()?;
    let mut payload = build_stream_payload(settings, &messages, max_tokens);
    let response = stream_request(&client, settings, &mut payload)?;

    let mut markdown = String::new();
    let mut finish_reason = String::new();
    let mut usage: Option<Usage> = None;
    let reader = BufReader::new(response);
    for line in reader.lines() {
        let line = line.map_err(|e| anyhow!("读取流式响应失败：{e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // 个别兼容网关会忽略 stream 标志、直接返回完整 JSON，这里也兼容。
        if trimmed.starts_with('{') {
            if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
                if let Some(message) = value["error"]["message"]
                    .as_str()
                    .or_else(|| value["error"].as_str())
                {
                    bail!("模型返回错误：{}", truncate(message, 300));
                }
                let text = value["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or_default();
                if !text.is_empty() {
                    markdown.push_str(text);
                    on_delta(text);
                }
                if let Some(reason) = value["choices"][0]["finish_reason"].as_str() {
                    finish_reason = reason.to_string();
                }
                if let Some(parsed) = parse_usage(&value) {
                    usage = Some(parsed);
                }
                continue;
            }
        }
        let Some(chunk) = parse_sse_line(&line) else {
            continue;
        };
        if let Some(error) = chunk.error {
            bail!("模型返回错误：{}", truncate(&error, 300));
        }
        if chunk.done {
            break;
        }
        if let Some(delta) = chunk.content {
            markdown.push_str(&delta);
            on_delta(&delta);
        }
        if let Some(reason) = chunk.finish_reason {
            finish_reason = reason;
        }
        if let Some(parsed) = chunk.usage {
            usage = Some(parsed);
        }
    }

    let content = markdown.trim();
    if content.is_empty() {
        if !finish_reason.is_empty() {
            bail!("模型没有返回解释（finish_reason = {finish_reason}），可以尝试调大 max_tokens");
        }
        bail!("模型返回了空内容，请稍后重试");
    }
    if finish_reason.is_empty() {
        finish_reason = "stop".to_string();
    }
    Ok(finish_explanation(content, finish_reason, usage))
}

/// 解析响应里的 `usage`；老网关/缺字段时返回 `None`（不把成功响应当失败）。
fn parse_usage(value: &Value) -> Option<Usage> {
    let usage = value.get("usage")?;
    if !usage.is_object() {
        return None;
    }
    let read = |key: &str| usage[key].as_u64().unwrap_or(0) as u32;
    let prompt_tokens = read("prompt_tokens");
    let completion_tokens = read("completion_tokens");
    let total_tokens = {
        let total = read("total_tokens");
        if total == 0 {
            prompt_tokens.saturating_add(completion_tokens)
        } else {
            total
        }
    };
    Some(Usage {
        prompt_tokens,
        completion_tokens,
        total_tokens,
        prompt_cache_hit_tokens: read("prompt_cache_hit_tokens"),
        prompt_cache_miss_tokens: read("prompt_cache_miss_tokens"),
    })
}

/// Send a 1-token request to check whether the Key / Base URL / model combination works.
pub fn ping(settings: &Settings) -> Result<()> {
    validate(settings)?;
    let messages = json!([{ "role": "user", "content": "ping" }]);
    request(settings, messages, 1)?;
    Ok(())
}

fn validate(settings: &Settings) -> Result<()> {
    if !settings.has_api_key() {
        bail!("尚未配置 API Key：请到「设置」里填入 DeepSeek（或任意 OpenAI 兼容接口）的 Key");
    }
    if settings.model.trim().is_empty() {
        bail!("尚未配置模型名：请到「设置」里填写，例如 deepseek-flash");
    }
    Ok(())
}

/// DeepSeek 官方的 `thinking` 字段不属于 OpenAI 规范，其它兼容端点可能会因为未知字段直接返回 400，
/// 所以只在官方接口上才发送它。
fn sends_thinking_flag(settings: &Settings) -> bool {
    let base = settings.base_url.trim().to_ascii_lowercase();
    base.contains("://api.deepseek.com") || base.starts_with("api.deepseek.com")
}

fn build_payload(settings: &Settings, messages: &Value, max_tokens: u32) -> Value {
    let mut payload = json!({
        "model": settings.model.trim(),
        "messages": messages,
        "temperature": settings.temperature,
        "max_tokens": max_tokens,
        "stream": false,
    });
    if sends_thinking_flag(settings) {
        let mode = if settings.thinking {
            "enabled"
        } else {
            "disabled"
        };
        payload["thinking"] = json!({ "type": mode });
    }
    payload
}

/// 流式请求的 payload：在普通 payload 上加 `stream: true` 并要求返回 usage。
fn build_stream_payload(settings: &Settings, messages: &Value, max_tokens: u32) -> Value {
    let mut payload = build_payload(settings, messages, max_tokens);
    payload["stream"] = json!(true);
    payload["stream_options"] = json!({ "include_usage": true });
    payload
}

fn request(settings: &Settings, messages: Value, max_tokens: u32) -> Result<Value> {
    let client = build_client()?;

    let payload = build_payload(settings, &messages, max_tokens);
    let (status, body) = post(&client, settings, &payload)?;

    // 一些兼容网关不认 `thinking` 字段：遇到 400/422 且报错提到它时，去掉该字段重试一次。
    let (status, body) = if !status.is_success()
        && matches!(status.as_u16(), 400 | 422)
        && body.to_ascii_lowercase().contains("thinking")
        && payload.get("thinking").is_some()
    {
        let mut plain = payload.clone();
        if let Some(object) = plain.as_object_mut() {
            object.remove("thinking");
        }
        post(&client, settings, &plain)?
    } else {
        (status, body)
    };

    if !status.is_success() {
        bail!(
            "接口返回 {status}：{}",
            extract_error_message(&body).unwrap_or_else(|| truncate(&body, 300))
        );
    }

    serde_json::from_str(&body).map_err(|e| anyhow!("接口返回的不是合法 JSON：{e}"))
}

fn build_client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| anyhow!("无法创建 HTTP 客户端：{e}"))
}

fn map_send_error(e: reqwest::Error, settings: &Settings) -> anyhow::Error {
    if e.is_timeout() {
        anyhow!("请求超时（120 秒），请检查网络或稍后重试")
    } else if e.is_connect() {
        anyhow!("无法连接到 {}：{e}", settings.endpoint())
    } else {
        anyhow!("请求失败：{e}")
    }
}

/// 发一次 POST 并返回原始响应（流式/非流式共用）。
fn send_post(
    client: &reqwest::blocking::Client,
    settings: &Settings,
    payload: &Value,
) -> Result<reqwest::blocking::Response> {
    client
        .post(settings.endpoint())
        .header(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {}", settings.api_key.trim()),
        )
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .json(payload)
        .send()
        .map_err(|e| map_send_error(e, settings))
}

fn post(
    client: &reqwest::blocking::Client,
    settings: &Settings,
    payload: &Value,
) -> Result<(reqwest::StatusCode, String)> {
    let response = send_post(client, settings, payload)?;

    let status = response.status();
    let body = response.text().unwrap_or_default();
    Ok((status, body))
}

/// 发起流式请求；对不认 `thinking` / `stream_options` 的兼容网关自动去掉字段重试一次。
fn stream_request(
    client: &reqwest::blocking::Client,
    settings: &Settings,
    payload: &mut Value,
) -> Result<reqwest::blocking::Response> {
    for attempt in 0..4 {
        let response = send_post(client, settings, payload)?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let body = response.text().unwrap_or_default();
        let lower = body.to_ascii_lowercase();
        let mut changed = false;
        if matches!(status.as_u16(), 400 | 422) {
            if lower.contains("thinking") && payload.get("thinking").is_some() {
                if let Some(object) = payload.as_object_mut() {
                    object.remove("thinking");
                }
                changed = true;
            }
            if !changed
                && (lower.contains("stream_options") || lower.contains("stream options"))
                && payload.get("stream_options").is_some()
            {
                if let Some(object) = payload.as_object_mut() {
                    object.remove("stream_options");
                }
                changed = true;
            }
        }
        if changed && attempt < 3 {
            continue;
        }
        bail!(
            "接口返回 {status}：{}",
            extract_error_message(&body).unwrap_or_else(|| truncate(&body, 300))
        );
    }
    unreachable!("stream_request loop always returns or bails")
}

fn build_user_prompt(term: &str, style: AnswerStyle, language: &str) -> String {
    let words = split_identifier(term);
    let mut prompt = if words.len() > 1 {
        format!("词条：{term}\n标识符拆分推测：{}", words.join(" / "))
    } else {
        format!("词条：{term}")
    };
    let name = explain_language_name(language);
    match style {
        AnswerStyle::Compact => prompt.push_str(&format!(
            "\n输出语言：{name}（{language}）。请按「简洁」结构回答（150–250 字）：词义 1–2 句、拆分、编程语境 1–2 句；不要易混示例、不要代码块、不要客套。"
        )),
        AnswerStyle::Detailed => prompt.push_str(&format!(
            "\n输出语言：{name}（{language}）。请按「详解」结构完整回答（200–400 字）。"
        )),
    }
    prompt
}

fn build_text_prompt(text: &str) -> String {
    format!("待翻译文本：\n{text}")
}

fn extract_error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let message = value["error"]["message"]
        .as_str()
        .or_else(|| value["message"].as_str())
        .or_else(|| value["error"].as_str())?;
    Some(truncate(message, 300))
}

fn truncate(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let mut out: String = trimmed.chars().take(max_chars).collect();
    if trimmed.chars().count() > max_chars {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_mentions_split_guess_for_identifiers() {
        let prompt = build_user_prompt("getUserById", AnswerStyle::Detailed, "zh-CN");
        assert!(prompt.contains("get / User / By / Id"), "prompt = {prompt}");
        assert!(prompt.contains("详解"), "prompt = {prompt}");
    }

    #[test]
    fn prompt_has_no_split_guess_for_simple_words() {
        let prompt = build_user_prompt("borrow", AnswerStyle::Compact, "zh-CN");
        assert!(prompt.starts_with("词条：borrow"), "prompt = {prompt}");
        assert!(prompt.contains("简洁"), "prompt = {prompt}");
        assert!(!prompt.contains("标识符拆分推测"), "prompt = {prompt}");
    }

    #[test]
    fn prompt_mentions_selected_explain_language() {
        let prompt = build_user_prompt("borrow", AnswerStyle::Detailed, "en-US");
        assert!(prompt.contains("English"), "prompt = {prompt}");
        assert!(prompt.contains("en-US"), "prompt = {prompt}");
    }

    #[test]
    fn compact_style_caps_max_tokens_and_detailed_uses_setting() {
        let settings = Settings {
            max_tokens: 1200,
            ..Settings::default()
        };
        assert_eq!(
            effective_max_tokens(&settings, ExplainMode::Term, AnswerStyle::Compact),
            600
        );
        assert_eq!(
            effective_max_tokens(&settings, ExplainMode::Term, AnswerStyle::Detailed),
            1200
        );
        assert_eq!(
            effective_max_tokens(&settings, ExplainMode::Text, AnswerStyle::Compact),
            1200
        );

        // 设置值本身小于 600 时不放大。
        let small = Settings {
            max_tokens: 300,
            ..Settings::default()
        };
        assert_eq!(
            effective_max_tokens(&small, ExplainMode::Term, AnswerStyle::Compact),
            300
        );
    }

    #[test]
    fn parses_usage_with_deepseek_cache_fields() {
        let value = json!({
            "usage": {
                "prompt_tokens": 420,
                "completion_tokens": 210,
                "total_tokens": 630,
                "prompt_cache_hit_tokens": 320,
                "prompt_cache_miss_tokens": 100
            }
        });
        let usage = parse_usage(&value).unwrap();
        assert_eq!(usage.prompt_tokens, 420);
        assert_eq!(usage.completion_tokens, 210);
        assert_eq!(usage.total_tokens, 630);
        assert_eq!(usage.prompt_cache_hit_tokens, 320);
        assert_eq!(usage.prompt_cache_miss_tokens, 100);

        // 没有 usage 字段：返回 None，不影响成功结果。
        assert!(parse_usage(&json!({"choices": []})).is_none());

        // 只有 OpenAI 三件套：缓存字段为 0，total 缺省时由前两项相加。
        let usage =
            parse_usage(&json!({"usage": {"prompt_tokens": 10, "completion_tokens": 5}})).unwrap();
        assert_eq!(usage.total_tokens, 15);
        assert_eq!(usage.prompt_cache_hit_tokens, 0);
    }

    #[test]
    fn parses_openai_error_body() {
        let body = r#"{"error":{"message":"Authentication Fails (invalid api key)","type":"authentication_error"}}"#;
        assert_eq!(
            extract_error_message(body).as_deref(),
            Some("Authentication Fails (invalid api key)")
        );
    }

    #[test]
    fn official_deepseek_payload_disables_thinking_by_default() {
        let settings = Settings::default();
        let payload = build_payload(&settings, &json!([]), 128);
        assert_eq!(
            payload["thinking"]["type"], "disabled",
            "payload = {payload}"
        );
    }

    #[test]
    fn official_deepseek_payload_can_enable_thinking() {
        let settings = Settings {
            thinking: true,
            ..Settings::default()
        };
        let payload = build_payload(&settings, &json!([]), 128);
        assert_eq!(
            payload["thinking"]["type"], "enabled",
            "payload = {payload}"
        );
    }

    #[test]
    fn non_deepseek_endpoints_never_get_the_thinking_field() {
        let settings = Settings {
            base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1".to_string(),
            thinking: true,
            ..Settings::default()
        };
        let payload = build_payload(&settings, &json!([]), 128);
        assert!(payload.get("thinking").is_none(), "payload = {payload}");
    }

    #[test]
    fn missing_key_is_reported_without_network_call() {
        let settings = Settings::default();
        let err = explain(&settings, "borrow", AnswerStyle::Compact)
            .unwrap_err()
            .to_string();
        assert!(err.contains("API Key"), "err = {err}");
        let err = explain_text(&settings, "hello world")
            .unwrap_err()
            .to_string();
        assert!(err.contains("API Key"), "err = {err}");
    }

    #[test]
    fn prompt_version_is_pinned() {
        assert!(PROMPT_VERSION.starts_with('v'));
    }

    #[test]
    fn text_prompt_keeps_the_whole_sentence() {
        let prompt = build_text_prompt("We develop and open-source frontier LLMs.");
        assert!(prompt.contains("We develop and open-source frontier LLMs."));
    }

    #[test]
    fn empty_text_is_rejected_without_network_call() {
        let settings = Settings::default();
        let err = explain_text(&settings, "   ").unwrap_err().to_string();
        assert!(err.contains("没有可翻译的文本"), "err = {err}");
    }

    #[test]
    fn parse_sse_line_handles_content_finish_usage_and_done() {
        let chunk = parse_sse_line("data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}")
            .expect("content chunk");
        assert_eq!(chunk.content.as_deref(), Some("你好"));
        assert!(!chunk.done);

        let chunk =
            parse_sse_line("data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}")
                .expect("finish chunk");
        assert_eq!(chunk.finish_reason.as_deref(), Some("stop"));
        assert!(chunk.content.is_none());

        let chunk = parse_sse_line(
            "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5}}",
        )
        .expect("usage chunk");
        assert_eq!(chunk.usage.unwrap().total_tokens, 15);

        assert!(parse_sse_line("data: [DONE]").unwrap().done);
        assert!(parse_sse_line(": keep-alive").is_none());
        assert!(parse_sse_line("event: message").is_none());
        assert!(parse_sse_line("data: not-json").is_none());
    }

    #[test]
    fn parse_sse_line_surfaces_gateway_errors() {
        let chunk = parse_sse_line("data: {\"error\":{\"message\":\"rate limited\"}}")
            .expect("error chunk");
        assert_eq!(chunk.error.as_deref(), Some("rate limited"));
    }

    #[test]
    fn stream_payload_requests_sse_with_usage() {
        let settings = Settings::default();
        let (messages, max_tokens) =
            build_messages(&settings, "borrow", ExplainMode::Term, AnswerStyle::Compact);
        let payload = build_stream_payload(&settings, &messages, max_tokens);
        assert_eq!(payload["stream"], true);
        assert_eq!(payload["stream_options"]["include_usage"], true);
        assert_eq!(payload["max_tokens"], 600);
    }

    #[test]
    fn streaming_helpers_report_missing_key_without_network_call() {
        let settings = Settings::default();
        let err = explain_stream(&settings, "borrow", AnswerStyle::Compact, |_| {})
            .unwrap_err()
            .to_string();
        assert!(err.contains("API Key"), "err = {err}");
        let err = explain_text_stream(&settings, "hello world", |_| {})
            .unwrap_err()
            .to_string();
        assert!(err.contains("API Key"), "err = {err}");
    }
}
