# LexiCode 提示词与输出结构（v0.3，PROMPT_VERSION `v3-2026-12-20`）

> 文档性质：解释 `src/llm.rs` 中实际发送给模型的提示词、用户消息构造、请求参数与“改提示词”的注意事项。
>
> 代码基线：2026-12-20 13:5x 的 `src/llm.rs`（`PROMPT_VERSION = "v3-2026-12-20"`，L13）与 `src/app.rs` 中的调用/渲染（UI 已改用流式入口）。
>
> 验证背景：`cargo test` 172 passed = 132 单元（Windows）+ 40 集成（lead 13:5x 实测），其中 `llm.rs` 17 个单测；v0.3.0 已发布（`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功、Release 2026-12-20 14:15；资产见 `docs/ARCHITECTURE.md` §9.1）；arch-docs 未运行 `cargo`/`git`，行号与测试名按 13:5x 源码静态核对。
>
> 关联文档：`docs/ARCHITECTURE.md`（数据流/缓存/流式/限制）、`docs/roadmap-v0.2.md`（C-续5/D-续2 设计）、`docs/uia-research.md`（取词）。

---

## 1. 总览

v0.2 不再使用单一系统提示词，而是按场景/档位固定三套，并在 `system` 消息末尾追加“输出语言”指令：

| 场景 | 系统提示词常量 | 行号 | 输出结构 | 字数目标 | `max_tokens` 预算 |
| --- | --- | --- | --- | --- | --- |
| 查词，简洁档 | `SYSTEM_PROMPT_COMPACT` | 15–35 | `### 词义 / ### 拆分 / ### 编程语境` | 150–250 字 | `min(设置值, 600)`（effective） |
| 查词，详解档 | `SYSTEM_PROMPT_DETAILED` | 37–67 | `### 一句话 / ### 词义 / ### 拆分 / ### 编程语境 / ### 作用与场景 / ### 易混与示例` | 200–400 字 | 设置值（默认 800） |
| 整句/段落 | `SYSTEM_PROMPT_TEXT` | 69–85 | `### 翻译 / ### 要点 / ### 术语` | 300–600 字 | 设置值（默认 800） |

- 三套提示词都是 `src/llm.rs` 里的 `const &str`，**没有** `settings.json` 字段、环境变量或 UI 入口可自定义提示词/系统角色/输出模板；想改只能改源码并重新构建。
- `PROMPT_VERSION`（L13）参与查询缓存键；改系统提示词、输出结构或缓存 key 组成时应递增（见 §5）。
- 请求仍是 OpenAI 兼容 `/chat/completions`；**v0.3 起 UI 使用 SSE 流式**（`stream: true` + `stream_options: { include_usage: true }`，`explain_stream`/`explain_text_stream`），`explain`/`explain_text` 保留为非流式公开 API；`ping` 仍非流式。未使用 `response_format`、工具调用、多轮历史或 few-shot 示例。
- 语言指令：`language_instruction()`（L197–202）生成 `输出语言：{name}（{code}）。请用该语言输出全部解释；词条、标识符拆分与代码片段保持原文。`，在 `build_messages` 中拼到所选系统提示词后（`system_base + "\n\n" + instruction`，L237–262）。解释语言来自 `Settings.explain_language`（`zh-CN` 默认，8 种，见 `settings::EXPLAIN_LANGUAGES`）；查词与整句模式都会追加。
- **流式不改变提示词与 `PROMPT_VERSION`**：`v3-2026-12-20` 的三套系统提示词、`build_user_prompt` 结构、`build_text_prompt` 均与 v0.2 相同；v0.3 只改变传输方式（SSE `delta.content` 逐段回调）与请求字段（`stream`/`stream_options`）。

---

## 2. 系统提示词（原文与设计目的）

### 2.1 简洁档（`SYSTEM_PROMPT_COMPACT`，`llm.rs:15–35`）

原文：

```text
你是一名资深程序员兼英语词典编辑。用户会给你一个英文单词、短语，或来自代码里的标识符（可能是 camelCase、snake_case、缩写、领域复合词）。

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
- 不确定的冷门缩写要明确说「不确定」，不要编造。
```

设计目的：

- **角色**：资深程序员 + 英语词典编辑，同时覆盖“英语词义”和“代码标识符词根”两种需求；开头声明输入可能是 camelCase / snake_case / 缩写 / 领域复合词，引导模型按标识符语义解释而不是只查普通词典。
- **结构**：三节，舍弃“一句话”和“易混与示例/示例代码”，把 token 留给词义、拆分、编程语境；明确“不要开场白/结束语”以免渲染器混入客套话。
- **拆分**：对编程标识符逐段解释词根（`get`/`User`/`By`/`Id` 只是示例，不要求照抄格式）；普通单词给词根/词缀；无法拆就写“无需拆分”，避免硬编词源。
- **字数/密度**：150–250 字，明确不写空话、不贴代码块、不写易混示例/客套、不重复用户输入——这是“简洁档省 token”的核心约束。
- **中文输入**：输入是中文时给出对应英文表达和用法（与语言指令“用所选语言输出全部解释”并存：前者给英文对应，后者定解释语言）。
- **不确定性**：冷门缩写要明说“不确定”，不编造；这是所有三套提示词共同的要求。
- 代码内 `<...>` 占位符只是给模型的填写提示，不是要求原样输出。

### 2.2 详解档（`SYSTEM_PROMPT_DETAILED`，`llm.rs:37–67`）

原文：

```text
你是一名资深程序员兼英语词典编辑。用户会给你一个英文单词、短语，或来自代码里的标识符（可能是 camelCase、snake_case、缩写、领域复合词）。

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
- 不确定的冷门缩写要明确说「不确定」，不要编造。
```

设计目的：

- **完整词典条目**：六段结构覆盖“是什么（一句话/词义）→ 怎么构成（拆分）→ 在代码里是什么（编程语境）→ 解决什么问题（作用与场景）→ 容易混什么（易混与示例）”，适合想真正学会一个术语而不只是快速扫一眼。
- **一句话**：不超过 30 字，先给可记忆的定位；词义给 1–2 条（第二条可省），避免堆砌。
- **拆分**：与简洁档相同的规则（标识符逐段、普通单词词根/词缀、无法拆写“无需拆分”）。
- **作用与场景**：从“定义”推进到“用法/场景”；**易混与示例**要求一个简短代码片段或例句，帮助区分近义词/误用。
- **字数**：200–400 字；不写空话；同样要求逐段解释标识符、中文输入给英文表达、不确定缩写明说“不确定”。注意详解档并未禁止代码块/客套（与简洁档不同），但“不要输出开场白或结束语”仍然生效。
- **与简洁档的关系**：同一套语言指令与 `build_user_prompt` 的“标识符拆分推测”提示；只有系统提示词与 `max_tokens` 预算不同（详解不按 600 封顶）。

### 2.3 整句/段落（`SYSTEM_PROMPT_TEXT`，`llm.rs:69–85`）

原文：

```text
你是一名专业的翻译兼技术编辑。用户会给你一段中文或英文文本（通常来自技术文档、代码注释、界面文案或聊天记录）。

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
- 不确定的地方明确说明，不要编造。
```

设计目的：

- **角色与场景**：专业翻译 + 技术编辑；输入通常是技术文档、代码注释、界面文案或聊天记录，不是单词。
- **翻译方向**：英文或其它外语 → 简体中文；输入本身是中文 → 英文。翻译要通顺、保留技术术语原文，不逐词硬译；代码、命令、专有名词、产品名保留原文。
- **要点**：2–4 条概括“这段话在说什么 + 关键术语/缩写含义”，是整句翻译的增值信息。
- **术语**：逐个简要解释文中出现的编程/技术术语；没有就写“无”，避免空章节。
- **字数**：300–600 字；不确定处说明、不编造。
- **语言指令**：`build_messages`（流式/非流式共用）会把 `language_instruction` 追加到系统提示词后；整句模式的翻译方向仍由本提示词决定，`explain_language` 主要约束“要点/术语”等解释文字的输出语言（若用户选了非中文解释语言，翻译方向与解释语言可能不同，属于当前设计的取舍；`en-US` 已由 lead 12:14 E2E 通过，叠加体验仍列为后续观察项）。

---

## 3. 用户消息构造

### 3.1 词条模式：`build_user_prompt(term, style, language)`（`llm.rs:615–632`）

```text
词条：{term}
[标识符拆分推测：w1 / w2 / w3]   ← 仅当 split_identifier(term).len() > 1 时追加
输出语言：{name}（{code}）。{档位指令}
```

- `term` 是 `explain()` 规范化后的词条（`term::normalize_term`，最多 200 字符）；`split_identifier`（`term.rs:92`）按 camelCase / snake_case / 缩写边界拆分（`getUserById` → `get / User / By / Id`，`XMLHttpRequest` → `XML / Http / Request`，`snake_case_name` → `snake / case / name`）。只有拆分出 **多于 1 段** 时才写“标识符拆分推测”，普通单词（如 `borrow`）只有“词条：borrow”。
- 档位指令（原文）：
  - 简洁：`请按「简洁」结构回答（150–250 字）：词义 1–2 句、拆分、编程语境 1–2 句；不要易混示例、不要代码块、不要客套。`
  - 详解：`请按「详解」结构完整回答（200–400 字）。`
- 示例（`getUserById`，详解档，`zh-CN`）：

```text
词条：getUserById
标识符拆分推测：get / User / By / Id
输出语言：简体中文（zh-CN）。请按「详解」结构完整回答（200–400 字）。
```

  简洁档示例输出的第三行为：

```text
输出语言：简体中文（zh-CN）。请按「简洁」结构回答（150–250 字）：词义 1–2 句、拆分、编程语境 1–2 句；不要易混示例、不要代码块、不要客套。
```

  普通单词 `borrow`（简洁档）：

```text
词条：borrow
输出语言：简体中文（zh-CN）。请按「简洁」结构回答（150–250 字）：词义 1–2 句、拆分、编程语境 1–2 句；不要易混示例、不要代码块、不要客套。
```

- “标识符拆分推测”只是 hints：即使模型已有自己的拆分，也以此提示对齐词根；失败/错误拆分并不阻止请求；最终解释由 `### 拆分` 呈现。

### 3.2 整句模式：`build_text_prompt(text)`（`llm.rs:634–636`）

```text
待翻译文本：
{text}
```

- `text` 来自 `explain_text()`/`explain_text_stream()`：先 `split_whitespace().join(" ")` 折叠空白；非空、`chars().count() <= 4000`；不再追加“拆分推测”或档位指令。
- app 层 `start_lookup` 另有 2000 字符上限校验；热键/剪贴板入口还受 `clean_captured`（首行 + 200 字符）限制（见 `docs/ARCHITECTURE.md` §2.3、§9.3）。

---

## 4. 请求参数与预算

| 项 | 值/行为 | 源码位置 |
| --- | --- | --- |
| 接口 | `POST {base_url}/chat/completions`（`settings::endpoint()` 拼接；`base_url` 默认 `https://api.deepseek.com`；末尾已含 `/chat/completions` 时不重复拼） | `settings.rs:233`、`llm.rs:543–558` |
| 模型 | `Settings.model`，默认 `deepseek-flash` | `settings.rs:8` |
| 消息 | `[{"role":"system","content": system}, {"role":"user","content": user}]`；`system` = 所选系统提示词 + `\n\n` + 语言指令；`user` 见 §3 | `llm.rs:237–262` |
| `temperature` | `Settings.temperature`，默认 `0.2`（设置页滑杆 0.0–1.5）；低温度用于解释/翻译的稳定性与一致性 | `llm.rs:466–483` |
| `max_tokens` | `Settings.max_tokens`，默认 `800`（设置页 200–4000）；词条简洁档 `clamp(1, 600)`；词条详解与整句用设置值 | `llm.rs:181–186` |
| `stream` | UI 入口（`explain_stream`/`explain_text_stream`）恒 `true`，并附 `stream_options: { include_usage: true }`（`build_stream_payload`）；`explain`/`explain_text` 保留 `false`（非流式公开 API）；`ping` 非流式 | `llm.rs:486–491`、`llm.rs:466–473` |
| `thinking` | 仅当 `sends_thinking_flag` 为真（`base_url` 小写后包含 `://api.deepseek.com` 或以 `api.deepseek.com` 开头）时附加 `thinking: {type: "enabled"|"disabled"}`（由 `Settings.thinking` 决定）；非流式 400/422 且响应体含 `thinking` 时去掉该字段重试一次；流式 400/422 时按错误体依次去掉 `thinking`、`stream_options` 重试（最多 4 次尝试） | `llm.rs:461–483`、`llm.rs:573–613` |
| 超时 | 请求总超时 120s（覆盖整个流式读取），连接超时 15s | `llm.rs:524–530` |
| 错误 | 非 2xx：`接口返回 {status}：{提取 error.message / message / error，截断 300 字符，或 body 截断 300}`；非 JSON：`接口返回的不是合法 JSON：{e}`；超时：`请求超时（120 秒），请检查网络或稍后重试`；连接失败：`无法连接到 {endpoint}：{e}`；其它：`请求失败：{e}`；流式额外：`读取流式响应失败：{e}`、`模型返回错误：{提取 error.message/error，截断 300}`（SSE error 块或兼容 JSON 块）；缺少 Key/模型有专门中文提示 | `llm.rs:514–522`、`llm.rs:532–540`、`llm.rs:350–399`、`llm.rs:449–457` |
| 空内容 | 非流式：`choices[0].message.content` trim 后为空；流式：累积内容 trim 后为空；有 `finish_reason` 时报“模型没有返回解释（finish_reason = {reason}），可以尝试调大 max_tokens”，否则“模型返回了空内容，请稍后重试” | `llm.rs:220–225`、`llm.rs:402–408` |
| 截断 | `finish_reason == "length"` 时在返回的 Markdown 末尾追加 `\n\n⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」，或切换到「详解」。`；内容仍返回/展示；流式缺少 `finish_reason` 时按 `"stop"` 处理 | `llm.rs:265–278`、`llm.rs:409–411` |
| 用量 | 解析 `usage`：`prompt_tokens`、`completion_tokens`、`total_tokens`、`prompt_cache_hit_tokens`、`prompt_cache_miss_tokens`；`total_tokens` 为 0 时用 prompt+completion 补齐；无 usage 时 `None`；流式可从末尾 usage 块/兼容完整 JSON 取得（依赖 `include_usage` 或网关返回） | `llm.rs:416–439` |
| `ping` | 测试连接：非流式最小请求（`max_tokens=1`），不走解释结构；成功/失败决定“连接成功/连接失败” | `llm.rs:442–447` |

预算说明：

- 默认 800 给详解档（目标 200–400 字）和整句（目标 300–600 字）留出余量；简洁档目标 150–250 字，因此在设置值超过 600 时把请求 `max_tokens` 封顶 600，避免“简洁档”仍花详解档的输出预算。
- 设置页 `max_tokens` 最小 200：若用户把它调到很小，模型可能输出空内容或被截断；前者给出空内容错误，后者追加截断警告（不写查询缓存；`auto_save` 开启且非文本时仍会写入生词本，见 `docs/ARCHITECTURE.md` §9.3）。
- 界面提示“简洁目标是 180–250 token；详解给完整六段”是产品目标，不等同于硬 token 计数（实际 token 由模型/usage 返回）。
- 流式与非流式使用同一组 `temperature`/`max_tokens`/语言指令；`stream_options` 只在流式 payload 中出现，若网关 400/422 且报错提到 `stream_options`/`stream options`，`stream_request` 会去掉它重试（见 §4 与 `docs/ARCHITECTURE.md` §8.7）。

### 4.1 查询缓存与 `PROMPT_VERSION`

- 查询缓存键为 `(term, style, model, language, prompt_version)`（`lookup_cache` 主键，`wordbook.rs:65–77`；`cache_get/cache_put` L169/L205）。`style` 为 `compact`/`detailed`；`language` 为 `explain_language`；`prompt_version` 为 `llm::PROMPT_VERSION`（当前 `v3-2026-12-20`）。
- 仅非文本模式、且结果 `finish_reason != "length"` 才写入缓存（`app.rs` 的 `poll_worker`）；文本模式不缓存；`force=true`（重新解释/切换档位）跳过读取并覆盖写入（新结果非 length 时）。
- 流式查询的缓存写入发生在 `Explained` 到达后（用完整 `markdown`）；流中途出错保留的部分内容不写缓存、不记 `lookups`、不写生词本（即便 `auto_save` 开启）。
- 改了提示词/输出结构/语言指令后，若不同时递增 `PROMPT_VERSION`，旧缓存仍会命中并返回旧提示词产生的内容；因此改提示词时**必须**递增 `PROMPT_VERSION`，让缓存自然失效。缓存键不含 `temperature`，若修改默认温度或希望参数变化立即失效，需同时递增版本。
- 提示词/模板变更也应更新本文件；涉及请求字段变化时同步更新 `docs/ARCHITECTURE.md` §6.2/§9 与 `docs/roadmap-v0.2.md`。

---

## 5. 如何改提示词

1. 改 `src/llm.rs` 中对应常量：`SYSTEM_PROMPT_COMPACT` / `SYSTEM_PROMPT_DETAILED` / `SYSTEM_PROMPT_TEXT`（L15–85）；用户侧结构在 `build_user_prompt`（L615）/`build_text_prompt`（L634），改动前先确认是否需要同步 `PROMPT_VERSION`（L13）。
2. 保持与 `app.rs` 简易 Markdown 渲染器兼容（见 §5.1）：只用 `###`/`##`/`#` 标题、`- `/`* `/`• ` 无序列表、行内 `**粗体**` 与 `` `代码` ``；不要依赖表格、代码块、链接、图片、有序列表、引用块、HTML 等。新增段标题/列表层级需要确认 `render_markdown`（`app.rs:3127`）能显示。
3. 修改后递增 `PROMPT_VERSION`（例如 `"v4-YYYY-MM-DD"`），避免旧缓存串用；同时确认 `prompt_version_is_pinned` 测试（若有断言）与文档一致。
4. 改 `build_user_prompt` 时保留“只有拆分多于 1 段才追加拆分推测”的行为与现有测试；新增/调整测试（见 §5.2）。
5. 运行 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo build --release`（由负责编译的 agent/lead 执行；arch-docs 未运行）。确认 `llm.rs` 的 17 个测试全部通过，并检查设置页/查词页实际输出、流式逐段显示与缓存行为。
6. 同步文档：本文件、`docs/ARCHITECTURE.md`（§2.2/§6.2/§9.2）、`docs/roadmap-v0.2.md`（若涉及任务状态）、`CHANGELOG.md`（由 readme-docs/lead 维护）。

### 5.1 渲染器兼容清单（`app.rs:3127`）

| 语法 | 是否支持 | 说明 |
| --- | --- | --- |
| `# 标题`、`## 标题`、`### 标题` | ✅ | 按级别设置字号/粗体；标题行不参与行内标记 |
| `- 列表`、`* 列表`、`• 列表` | ✅ | 无序列表项，圆点/缩进；不支持嵌套层级/有序列表 |
| 行内 `**粗体**` | ✅ | 成对标记切换；未配对会翻转该行后续样式 |
| 行内 `` `代码` `` | ✅ | 等宽/背景；未配对同样可能翻转 |
| 普通段落/空行 | ✅ | 空行留白；长行自动换行 |
| 表格、代码块（```）、链接 `[]()`、图片、HTML、引用 `>`、有序列表 `1.`、转义 | ❌ | 按普通文本显示，标记会原样出现 |
| 嵌套列表/缩进子项 | ❌ | 按普通列表/文本处理，不保留层级语义 |

提示词设计因此限定为 `###` 标题 + `- ` 列表 + 少量行内 `**`/`` ` ``；如果未来需要表格/代码块，先扩展 `render_markdown`（并补单测），再改提示词。

### 5.2 现有测试与验证

`src/llm.rs` 的 17 个单测（L661–868）：

- `prompt_mentions_split_guess_for_identifiers`：`getUserById` 的 user prompt 含 `get / User / By / Id` 与“详解”；
- `prompt_has_no_split_guess_for_simple_words`：普通单词不追加拆分推测；
- `prompt_mentions_selected_explain_language`：语言指令包含所选语言；
- `compact_style_caps_max_tokens_and_detailed_uses_setting`：简洁档 `max_tokens` 封顶、详解档用设置值；
- `parses_usage_with_deepseek_cache_fields`：DeepSeek 缓存字段解析；
- `parses_openai_error_body`：错误体 `error.message` 提取；
- `official_deepseek_payload_disables_thinking_by_default` / `official_deepseek_payload_can_enable_thinking` / `non_deepseek_endpoints_never_get_the_thinking_field`：`thinking` 字段条件附加；
- `missing_key_is_reported_without_network_call`：缺 Key 不发请求；
- `prompt_version_is_pinned`：`PROMPT_VERSION` 固定值断言；
- `text_prompt_keeps_the_whole_sentence`：整句 prompt 保留原文；
- `empty_text_is_rejected_without_network_call`：空整句拒绝、不发网络请求；
- `parse_sse_line_handles_content_finish_usage_and_done`：SSE 行解析 `delta.content`、`finish_reason`、`usage` 与 `[DONE]`；
- `parse_sse_line_surfaces_gateway_errors`：SSE error 块映射为错误；
- `stream_payload_requests_sse_with_usage`：流式 payload 含 `stream: true` 与 `stream_options.include_usage: true`；
- `streaming_helpers_report_missing_key_without_network_call`：流式入口缺 Key 时不发网络请求。

集成/手工验证：

- 2026-12-20 11:25 真机“真实整句翻译”已通过；v0.2 真机项（主题/i18n、简洁/详解 + usage、缓存、解释语言 en-US 等）已于 lead 12:14 E2E 通过（见 `docs/ARCHITECTURE.md` §9.2）；
- v0.3 流式真机（lead 13:5x）：约 1.5s 出现半段、spinner/“正在生成”可见、4.9s 完成；usage 与缓存正常；断网/超时/网关报错/长回答未逐项记录；在线 TTS 与安装包见 `docs/ARCHITECTURE.md` §9.2；
- `cargo test` 由 lead 13:5x 实测 **172 passed = 132 单元 + 40 集成**（`llm.rs` 17 个）；`v0.2.0` tag 与 Release 已发布（CI 50580646101 / Release 50580631828，zip 5,518,950 B + `.sha256` 97 B）；**`v0.3.0` 已发布**（`main` `35841e6`、tag `v0.3.0`、CI 50589684566 / Release 50589698117 成功、Release 2026-12-20 14:15；runner 资产 zip 5,550,054 B / SHA-256 `cd0a99e7…`、setup 4,088,154 B / SHA-256 `76ed4e05…`、`.sha256` 97 B/103 B、`SHA256SUMS.txt` 203 B，**未签名**；详见 `docs/ARCHITECTURE.md` §9.1）。

### 5.3 不要做的事 / 不存在的配置

- 不要编造 `settings.json` 中不存在的提示词/系统消息/档位/语言配置项（当前只有 §4 与 `docs/ARCHITECTURE.md` §6.2 列出的 19 个字段；提示词是硬编码常量）。
- 不要把提示词写成依赖未发送的参数（如 `top_p`、`response_format`、`stop`、`tools` 等）；当前 payload 含 `model/messages/temperature/max_tokens/stream`，流式再加 `stream_options.include_usage`，必要时加 `thinking`（仅 DeepSeek 官方端点）。
- 不要把 `stream_options` 视为所有网关都支持：`stream_request` 只在 400/422 且错误体提到 `stream_options`/`stream options` 时才去掉重试；如果目标网关静默忽略或不接受但报错不含关键字，流式可能失败。
- 不要在提示词里要求模型输出表格/代码块/链接等渲染器不支持的结构，除非同步扩展 `render_markdown` 并更新本文件的兼容清单。
- 不要把真实 API Key、用户数据写入提示词/测试/日志；`docs/ARCHITECTURE.md` §9.3、`CHANGELOG.md` 记录的限制仍然适用。
- 改提示词后不要忘记递增 `PROMPT_VERSION`；否则查询缓存会返回旧内容，表现为“改了 prompt 但结果没变”。

---

*本文档随 `src/llm.rs` 的提示词与请求结构同步；改动提示词、用户消息构造、请求参数或渲染器支持范围时请同时更新本文件与 `docs/ARCHITECTURE.md`。*
