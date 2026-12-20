//! OpenAI-compatible chat completion client used to explain terms.

use crate::settings::Settings;
use crate::term::{normalize_term, split_identifier};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::time::Duration;

const SYSTEM_PROMPT: &str = r#"你是一名资深程序员兼英语词典编辑。用户会给你一个英文单词、短语，或来自代码里的标识符（可能是 camelCase、snake_case、缩写、领域复合词）。

请用简体中文解释，并严格按下面的 Markdown 结构输出，不要输出任何开场白或结束语：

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

请用简体中文输出，并严格按下面的 Markdown 结构，不要输出任何开场白或结束语：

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExplainMode {
    Term,
    Text,
}

/// Ask the configured model to explain `raw_term`; returns Markdown text.
pub fn explain(settings: &Settings, raw_term: &str) -> Result<String> {
    let term = normalize_term(raw_term);
    if term.is_empty() {
        bail!("没有可查询的词条");
    }
    if term.chars().count() > 200 {
        bail!("词条太长（上限 200 字符），请只选一个单词或标识符");
    }
    explain_request(settings, &term, ExplainMode::Term)
}

/// Translate a sentence or paragraph and explain the technical terms it contains.
pub fn explain_text(settings: &Settings, raw_text: &str) -> Result<String> {
    let text = raw_text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        bail!("没有可翻译的文本");
    }
    if text.chars().count() > 4000 {
        bail!("文本太长（上限 4000 字符），请缩短后重试");
    }
    explain_request(settings, &text, ExplainMode::Text)
}

fn explain_request(settings: &Settings, content: &str, mode: ExplainMode) -> Result<String> {
    validate(settings)?;

    let system = match mode {
        ExplainMode::Term => SYSTEM_PROMPT,
        ExplainMode::Text => SYSTEM_PROMPT_TEXT,
    };
    let user = match mode {
        ExplainMode::Term => build_user_prompt(content),
        ExplainMode::Text => build_text_prompt(content),
    };
    let messages = json!([
        { "role": "system", "content": system },
        { "role": "user", "content": user },
    ]);
    let value = request(settings, messages, settings.max_tokens)?;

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

    // 内容非空但被 max_tokens 截断时不报错，但要在末尾提醒一句，否则用户只会看到
    // 一段写到一半的解释。
    if value["choices"][0]["finish_reason"].as_str() == Some("length") {
        return Ok(format!(
            "{content}\n\n⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。"
        ));
    }

    Ok(content.to_string())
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

fn request(settings: &Settings, messages: Value, max_tokens: u32) -> Result<Value> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| anyhow!("无法创建 HTTP 客户端：{e}"))?;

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

fn post(
    client: &reqwest::blocking::Client,
    settings: &Settings,
    payload: &Value,
) -> Result<(reqwest::StatusCode, String)> {
    let response = client
        .post(settings.endpoint())
        .header(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {}", settings.api_key.trim()),
        )
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .json(payload)
        .send()
        .map_err(|e| {
            if e.is_timeout() {
                anyhow!("请求超时（120 秒），请检查网络或稍后重试")
            } else if e.is_connect() {
                anyhow!("无法连接到 {}：{e}", settings.endpoint())
            } else {
                anyhow!("请求失败：{e}")
            }
        })?;

    let status = response.status();
    let body = response.text().unwrap_or_default();
    Ok((status, body))
}

fn build_user_prompt(term: &str) -> String {
    let words = split_identifier(term);
    if words.len() > 1 {
        format!("词条：{term}\n标识符拆分推测：{}", words.join(" / "))
    } else {
        format!("词条：{term}")
    }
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
        let prompt = build_user_prompt("getUserById");
        assert!(prompt.contains("get / User / By / Id"), "prompt = {prompt}");
    }

    #[test]
    fn prompt_has_no_split_guess_for_simple_words() {
        let prompt = build_user_prompt("borrow");
        assert_eq!(prompt, "词条：borrow");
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
        let err = explain(&settings, "borrow").unwrap_err().to_string();
        assert!(err.contains("API Key"), "err = {err}");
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
}
