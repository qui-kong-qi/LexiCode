# LexiCode Prompt 设计说明

> 范围与依据：本文说明 `src/llm.rs` 中 `SYSTEM_PROMPT`、`build_user_prompt` 与 `explain()` 请求参数的设计与修改方式，依据当前 `src/llm.rs`（2026-12-19 21:21 版本，281 行；2026-12-20 00:16 复核仍未改动，单实例修复未触碰 `llm.rs`）、`src/settings.rs`、`src/app.rs` 源码。`src/llm.rs` 由 Codex（主 agent）维护；本文作者（dsh）只读源码，未修改 `src/**`，未运行 `cargo`，也未调用真实 LLM 接口。
>
> 当前状态（2026-12-20 00:16 同步；00:27 复核）：A1/A2/A3/A4 已通过（A3 真机冒烟完成，含真实 API Key 查词与「保存并测试连接」；开启 `thinking=true` 后的真实耗时/返回形态仍无专项记录）；`cargo test --locked` **92 passed = 52 单元 + 40 集成**（lead 00:16 实测；单元 app 4 / autostart 2 / capture 6 / hotkey 9 / llm 7 / settings 3 / single_instance 1 / term 6 / wordbook 14 = 52；集成 regression 6 / settings 6 / term 10 / txt 6 / wordbook 12 = 40），`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo build --release` 通过（exe **11,807,744 B、mtime 2026-12-20 00:16:36**；详见 `docs/ARCHITECTURE.md` 9.1）。`src/llm.rs` 的 7 个单元测试（两个 prompt 测试、错误解析、缺 Key 不发请求、3 个 thinking payload 测试）包含在 92 passed 内；`single_instance` 的 1 个 Windows-only 单测不计入 `llm.rs`。**Prompt 原文（`SYSTEM_PROMPT` 与 `build_user_prompt`）自 thinking 与 21:19–21:20 修复以来未变**；21:33–23:57 的窗口恢复、取词/热键线程、A-续1/2/4/5/6/7、C-续2/3、D-续4、托盘/关闭到托盘/开机自启/图标，以及 00:15–00:16 的单实例修复，均未触碰 `src/llm.rs`（`src/single_instance.rs` 为新增；`Settings` 此前新增的 `pinned`/`fixed_size`/`hotkey`/`start_with_windows` 与 Prompt/请求体无关）。历史测试数不再逐项列出（见 `AGENTS.md` 变更记录）；当前为 92（52 + 40）。原分工单写作时「A2 尚未完成、prompt 测试尚未实际执行」的说明已过时；本 agent 未运行 `cargo`、未调用真实 LLM。`tests/tmp_txt_real.rs` 为临时真机验证文件（1 例），00:01 仍在、00:09 复核已不在 `tests/`，始终不应计入 40 个正式集成用例（见 `docs/ARCHITECTURE.md` 9.1）。v0.2 路线图中与 Prompt 相关的「回答档位（简洁/详解）/usage/max_tokens 调整」「解释语言」「查询缓存」均**尚未实现**（见 `docs/roadmap-v0.2.md` §2.5/§2.6/§6.2），当前仍只有这一套 `SYSTEM_PROMPT` 与基础五字段请求。
>
> 事实边界：Prompt 没有在设置页暴露成可编辑配置；请求体基础字段为 `model`、`messages`、`temperature`、`max_tokens`、`stream` 五个，**仅当 `base_url` 指向 DeepSeek 官方接口时**额外附加 `thinking: {"type": "enabled" 或 "disabled"}`（默认 `disabled`，设置页「开启深度思考」可切换，见 §4）；非官方端点不带。`ping` 只把 `max_tokens` 改为 1，其它同 `explain`（官方接口下同样带 `thinking`）。本文不描述任何源码中不存在的 prompt 字段或配置项。

## 1. Prompt 在调用链中的位置

`llm::explain` 的完整流程（`src/llm.rs`）：

1. `normalize_term(raw_term)` 清理首尾空白与复制带入的标点；
2. 结果为空 → `没有可查询的词条`；字符数超过 200 → `词条太长（上限 200 字符），请只选一个单词或标识符`；
3. `validate(settings)`：缺少 API Key 或 `model` 为空时在本地直接报错，**不发起网络请求**；
4. 组装两条消息：`system` = `SYSTEM_PROMPT`，`user` = `build_user_prompt(&term)`；
5. `request(settings, messages, settings.max_tokens)`：先由 `build_payload`（`llm.rs:106-123`）组装 JSON（基础五字段；DeepSeek 官方接口额外加 `thinking`，见 §4），再由 `reqwest::blocking` POST 到 `settings.endpoint()`，非流式，总超时 120 秒、连接超时 15 秒；若官方端点返回 400/422 且响应体（转小写）含 `thinking` 且 payload 含该字段，则去掉 `thinking` 重试一次（`request`，`llm.rs:125-158`，重试在 `llm.rs:135-148`）；
6. 读取 `choices[0].message.content` 并 `trim`：为空时按 `finish_reason` 给出错误（见 4.3）；非空且 `finish_reason == "length"` 时在末尾追加截断警告（`llm.rs:70-76`，见 4.3）；无警告或其它 `finish_reason` 时直接作为 Markdown 文本返回给 `app.rs` 渲染。

`llm::ping` 是连接测试：同样先 `validate`，消息只有一条 `{"role": "user", "content": "ping"}`，`max_tokens = 1`，共用 `build_payload` 与 `request`，因此官方接口下也会按 `settings.thinking` 带 `thinking`（默认 `disabled`），并同样具备 400/422 去字段重试；只验证 HTTP 成功与响应是合法 JSON，不检查 `choices` 内容。设置页「保存并测试连接」会先 `save_settings()` 再调用它。

`llm.rs` 没有引入任何 prompt 模板引擎或外部文件，`SYSTEM_PROMPT` 是编译进二进制的 `&str` 常量；系统消息和用户消息都是普通的 `role`/`content` 结构，没有 tools、function calling、多轮历史或 few-shot 示例。

## 2. `SYSTEM_PROMPT` 的六段 Markdown 结构

### 2.1 当前原文快照

以下为 `src/llm.rs` 当前 `SYSTEM_PROMPT` 的逐字内容（`r#"..."#` 原始字符串；**以 `src/llm.rs` 为唯一事实来源**，若源码已改动请同步本文）：

```text
你是一名资深程序员兼英语词典编辑。用户会给你一个英文单词、短语，或来自代码里的标识符（可能是 camelCase、snake_case、缩写、领域复合词）。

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
- 不确定的冷门缩写要明确说「不确定」，不要编造。
```

开头两段（角色设定 + 输出形式约束）不属于六个内容段，但同样影响输出：角色设定让模型同时以「资深程序员」和「英语词典编辑」的视角作答；第二段明确要求简体中文、严格按给定 Markdown 结构、不要开场白/结束语。尖括号 `<...>` 是给模型看的占位说明，实际输出应为替换后的正文。

### 2.2 六段的设计目的

| 段落 | 占位提示 | 设计目的 |
| --- | --- | --- |
| `### 一句话` | 一句话说清楚它是什么，不超过 30 字 | 先给最短定义，便于用户快速判断是否是自己要找的词；也适合生词本卡片预览最先展示（`preview` 会去掉 `#` 标题标记，保留正文）。30 字上限防止开头写成段落。 |
| `### 词义` | 常见含义 1、常见含义 2（没有就省略） | 覆盖普通英语义项与编程语境义项；允许只有一条含义，避免模型为凑格式编造生僻义。 |
| `### 拆分` | 标识符逐词根 + 中文；普通单词给词根/词缀；无法拆分写「无需拆分」 | LexiCode 的核心差异化段落：camelCase / snake_case / 缩写 / 领域复合词要拆成能理解的词根（如 `get`（获取）+ `User`（用户）+ `By`（按）+ `Id`（标识符））；普通单词则解释构词；确实无法拆分时明确写「无需拆分」，避免为凑格式硬拆。该段与 `build_user_prompt` 的「标识符拆分推测」、`term::split_identifier`、查词页的拆分标签相呼应。 |
| `### 编程语境` | 编程或工程里指什么、通常出现在哪里，2 到 3 句 | 把词放回工程语境，说明它在该语境下指什么、常出现在哪里，避免输出通用词典释义而缺少编程含义。 |
| `### 作用与场景` | 它解决什么问题、什么场景下使用 | 回答「为什么会有它、何时使用」，帮助用户判断何时选用；与「编程语境」分工：前者偏定义与出现位置，本段偏用途与时机。 |
| `### 易混与示例` | 容易混淆的词或常见误用；一个简短的代码片段或例句 | 通过对比易混词/误用与具体示例强化记忆，示例可帮助用户把词根或用法迁移到自己的代码里。示例要求「简短」，避免大段代码拖长输出并触碰渲染器限制。 |

设计上的顺序：先一句话结论，再词义，再拆词（LexiCode 的入口特色），再编程语境与作用场景，最后用易混与示例收尾；固定顺序与 `###` 标题是 Prompt 与 `app.rs` 渲染器、生词本预览之间的隐含契约。

### 2.3 四条硬性要求及其目的

| 要求 | 设计目的与影响 |
| --- | --- |
| 全文控制在 200 到 400 字，信息密度高，不写空话。 | 控制输出篇幅与请求成本，保证用户能在桌面小窗里快速扫读；也避免生成过长内容触发 `max_tokens` 上限或读起来像泛泛而谈。与默认 `max_tokens = 1200` 配合：1200 token 足以容纳 200–400 汉字加 Markdown 结构，同时为模型措辞留余量。 |
| 输入是代码标识符时，必须把拆分出来的每一段都解释清楚。 | 与「拆分」段及 `build_user_prompt` 的拆分推测呼应，防止模型只解释整体含义或漏掉缩写/词根；这是对「拆分」段的质量兜底。 |
| 输入是中文时，给出对应的英文表达和用法。 | 支持中文词条查询：用户输入「借用」这类中文时，需要知道对应的英文表达（如 `borrow` / `borrowing`）及用法，而不只是中文释义。注意：Prompt 没有按语言分流，中文词条同样走这一套 system prompt；`term::has_cjk` 只用于 TTS 选择语音，不参与 `llm.rs`；`split_identifier` 对常规纯中文词条通常只返回一段，因此一般不会附带拆分推测。 |
| 不确定的冷门缩写要明确说「不确定」，不要编造。 | 降低模型对冷门缩写/领域词幻觉编造的概率；与低 `temperature`（0.2）的保守采样配合，但**不能保证**模型一定如实声明不确定，仍需人工判断。 |

### 2.4 与 `app.rs` 渲染器的关系

`SYSTEM_PROMPT` 规定的 `###` 标题和 `- ` 列表正好落在 `app.rs` 简易 Markdown 渲染器的支持子集内：标题用 `### ` 前缀，词义/拆分/作用与场景/易混与示例用 `- ` 列表，占位提示中的 `get`（获取）等用行内反引号代码。模型若自行加入表格、围栏代码块、链接或有序列表，当前渲染器不会正确渲染（详见 5.2）。因此修改 Prompt 时应继续保持这一 Markdown 子集。

## 3. user prompt 构造：`build_user_prompt(term)`

实现（`src/llm.rs` 私有函数）：

```rust
fn build_user_prompt(term: &str) -> String {
    let words = split_identifier(term);
    if words.len() > 1 {
        format!("词条：{term}\n标识符拆分推测：{}", words.join(" / "))
    } else {
        format!("词条：{term}")
    }
}
```

- 输入 `term` 是 `explain` 中已经 `normalize_term` 过的词条（不是用户原始粘贴文本）。
- 只有当本地 `split_identifier` 返回**多于 1 段**时，才追加第二行 `标识符拆分推测：a / b / c`；只有 1 段时仅发送 `词条：xxx`。
- 这两行是 user message 的全部内容，没有额外角色说明或输出格式要求；格式规则全部在 `SYSTEM_PROMPT` 中。
- 用词是「推测」：这是本地规则给出的参考拆分，模型可结合语义纠正；同时它仍必须遵守 system prompt 中「标识符每一段都解释清楚」的要求。
- 该推测是纯文本提示，不是单独字段，也没有对应的请求参数。

### 3.1 示例

| 输入（已 normalize） | `split_identifier` 结果 | user prompt |
| --- | --- | --- |
| `getUserById` | `get` / `User` / `By` / `Id` | `词条：getUserById` + 换行 + `标识符拆分推测：get / User / By / Id` |
| `XMLHttpRequest` | `XML` / `Http` / `Request` | `词条：XMLHttpRequest` + `标识符拆分推测：XML / Http / Request` |
| `HTTPServer` | `HTTP` / `Server` | `词条：HTTPServer` + `标识符拆分推测：HTTP / Server` |
| `snake_case_name` | `snake` / `case` / `name` | `词条：snake_case_name` + `标识符拆分推测：snake / case / name` |
| `kebab-case-name` | `kebab` / `case` / `name` | `词条：kebab-case-name` + `标识符拆分推测：kebab / case / name` |
| `get user`（带空格短语） | `get` / `user` | `词条：get user` + `标识符拆分推测：get / user` |
| `borrow` | `borrow`（1 段） | `词条：borrow` |
| `HTTP` / `ID` / `userId` 以外的单段缩写（全大写、无大小写边界） | `HTTP`（1 段） | `词条：HTTP`（不追加推测行） |
| `借用`（中文） | `借用`（1 段） | `词条：借用`（不追加推测行） |

说明：`split_identifier` 的规则见 `src/term.rs`——非字母数字视为分隔符；大写字母在「前一个字符是小写或数字」或「前一个字符是大写且后一个字符是小写」时另起一段（因此 `XMLHttpRequest` 拆成 `XML` + `Http` + `Request`，`HTTPServer` 拆成 `HTTP` + `Server`）；其余连续字符归为一段。包含空格、连字符、下划线的短语/标识符也会因分隔符产生多段，从而出现拆分推测行。`term::split_identifier` 的既有测试覆盖 camelCase、缩写边界、snake/kebab 等规则。

## 4. 请求参数

`explain` 的请求体由 `build_payload(settings, &messages, max_tokens)`（`llm.rs:106-123`）用 `json!` 构造。基础部分固定为五个字段：

```json
{
  "model": "<settings.model.trim()>",
  "messages": [
    { "role": "system", "content": "<SYSTEM_PROMPT>" },
    { "role": "user", "content": "<build_user_prompt(term)>" }
  ],
  "temperature": 0.2,
  "max_tokens": 1200,
  "stream": false
}
```

当 `base_url` 指向 DeepSeek 官方接口时，`build_payload` 额外追加 `thinking` 字段（下例为默认关闭）：

```json
"thinking": { "type": "disabled" }
```

`Settings.thinking == false`（默认）时为 `"disabled"`；设置页勾选「开启深度思考」并保存后为 `"enabled"`。判定函数 `sends_thinking_flag`（`llm.rs:101-104`）先把 `base_url` `trim` 并转小写，满足 `contains("://api.deepseek.com")` 或 `starts_with("api.deepseek.com")` 才发送：`https://api.deepseek.com`、`https://api.deepseek.com/v1` 会带；`https://dashscope.aliyuncs.com/compatible-mode/v1` 等非官方端点不带，开关对其不生效。

上例中的 `temperature`、`max_tokens` 是默认值（`Settings::default()`）；实际取值来自当前生效的 `Settings`，`max_tokens` 由 `explain` 传入 `settings.max_tokens`（`ping` 固定传 1，其余字段相同，因此官方接口下 `ping` 也带 `thinking`，默认 `disabled`）。

重试：`request`（`llm.rs:125-158`，重试在 `llm.rs:135-148`）在四个条件同时满足时去掉 `thinking` 字段重试一次：响应非 2xx、状态码为 400 或 422、响应体转小写后包含 `thinking`、本次 payload 确有 `thinking` 字段。重试后仍失败则按最终响应报错；其它错误不重试。常见触发场景是部分兼容网关不接受未知字段 `thinking`。

### 4.1 模型与采样参数

| 参数 | 默认值 | 来源 / 可调范围 | 说明 |
| --- | --- | --- | --- |
| `model` | `deepseek-flash`（`DEFAULT_MODEL`） | 设置页「模型」输入框；保存时 `trim`，为空回填默认 | 请求体使用 `settings.model.trim()`。`deepseek-flash` 的最终可用性仍待用户/联调确认（`docs/分工详情单.md` 待确认事项）；模型名是否可用、实际输出风格取决于所配置的服务端。 |
| `temperature` | `0.2` | 设置页 Slider：`0.0..=1.5`（两位小数） | 解释类任务需要稳定、可比较的输出：低温度降低措辞随机性，让同一词条多次解释与固定格式更一致，也与「不确定要明说、不编造」的约束相配合。调高会增加措辞多样性，但可能带来格式漂移、事实偏差或超出字数；调低更保守但可能重复、呆板。当前默认 0.2 偏保守，不是 0.0 的完全贪心解码。 |
| `max_tokens` | `1200` | 设置页 Slider：`200..=4000` | 输出 token 上限。默认 1200 足以容纳六段结构、200–400 汉字正文与少量 Markdown 标记。设置下限 200 很可能不足以写完六段，实践中不建议调低；若出现截断或空内容，应先调大。`content` 非空但 `finish_reason == "length"` 时会在解释末尾追加截断警告（见 4.3）。`ping` 不使用该值（固定 1）。 |
| `stream` | `false`（硬编码） | 无 UI，不可配置 | 非流式请求：`reqwest::blocking` 等待完整响应后才返回，UI 只显示 spinner 与「模型思考中…」；不支持增量渲染、中途取消或 SSE。 |
| `thinking` | `false`（关闭） | 设置页复选框「开启深度思考」+ 灰色提示「仅对 DeepSeek 官方接口生效；查词建议保持关闭」 | 仅 DeepSeek 官方接口的请求体附加 `"thinking": {"type": "enabled" 或 "disabled"}`；非官方端点不发送。默认关闭：查词需要快速、稳定的输出，开启后模型可能先进行较长的内部推理，耗时与 token 消耗会明显增加，仍受 120 秒总超时与 `max_tokens` 上限约束。`ping` 同样遵循此开关（官方接口默认带 `disabled`）。 |

### 4.2 请求地址、鉴权与超时

- 地址：`settings.endpoint()`，即去掉 `base_url` 尾部 `/` 后，若不以 `/chat/completions` 结尾则追加 `/chat/completions`；因此 `base_url` 既可填 `https://api.deepseek.com`，也可填完整的 `.../chat/completions`。
- 鉴权：`Authorization: Bearer {settings.api_key.trim()}`，`Content-Type: application/json`。API Key 只从 `settings.json` 或 `DEEPSEEK_API_KEY` 环境变量读取，不写入 Prompt、文档或日志。
- 超时：请求总超时 120 秒，连接超时 15 秒；每次 `request` 新建一个 `reqwest::blocking::Client`。超时/连接失败/HTTP 错误/非 JSON 响应的错误文案见 `docs/ARCHITECTURE.md` 3.6，并由状态栏直接展示。
- 重试：只有一个条件性重试：DeepSeek 官方接口的请求带 `thinking` 且返回 400/422、响应体转小写包含 `thinking` 时，`request` 去掉该字段重试一次（见 §4）。其它失败（网络错误、超时、401/403/404/429/5xx、其它 400/422、非 JSON 响应等）不自动重试，需用户重新点击「解释」「重新解释」或重试连接测试。

### 4.3 空内容与截断行为（重要边界）

`explain` 对返回内容的处理是（`llm.rs:58-78`）：

- `content` 为空字符串或缺失时（`llm.rs:63-68`）：
  - 若响应含 `choices[0].finish_reason` 字符串，报错 `模型没有返回解释（finish_reason = {reason}），可以尝试调大 max_tokens`；
  - 否则报错 `模型返回了空内容，请稍后重试`。
- `content` 非空且 `finish_reason == "length"` 时（`llm.rs:70-76`）：**不报错**，而是在内容末尾追加
  `\n\n⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。`
  后返回；界面会在解释末尾显示这段纯文本警告，开启 `auto_save` 时警告也会随解释一起写入生词本（之后缓存命中/「查看」仍带警告，直到「重新解释」刷新）。若发现输出在句子中间或 `### 易混与示例` 段中途结束，优先调大 `max_tokens` 或点「重新解释」。
- `content` 非空且 `finish_reason` 为其它值（如 `"stop"`、缺失）时直接返回，不追加警告；若服务端未把截断标成 `"length"`，仍可能静默展示不完整内容。
- 正文超出 Prompt 约定的 200–400 字不会触发代码层校验；长度约束只靠 Prompt 要求与 `max_tokens` 上限。

### 4.4 没有发送的参数

除五个基础字段与上文的条件性 `thinking`（仅 DeepSeek 官方接口，由 `Settings.thinking` 控制，不是 Prompt 字段）外，当前请求**不包含** `top_p`、`top_k`、`stop`、`presence_penalty`、`frequency_penalty`、`n`、`seed`、`response_format`、`logprobs`、`stream_options` 等字段；设置文件与设置页也没有这些配置项或自定义系统 Prompt 字段（与请求相关的可调项为 `model`、`max_tokens`、`temperature`、`thinking`，以及 `base_url`/`api_key`）。修改请求参数需要改 `src/llm.rs`（或 `src/settings.rs`/`src/app.rs`，由 Codex 执行），不是改 Prompt 文档能生效的。若接入的服务要求额外字段（如某些兼容接口），需单独评估并在 `build_payload`/`request` 中显式加入，同时更新本文与 `docs/ARCHITECTURE.md`。

## 5. 如何修改 Prompt

### 5.1 协作与归属

- `src/llm.rs` 归 Codex 维护。本文作者（dsh）不修改 `src/**`；如需改 Prompt，由 Codex 修改，或先与用户/Codex 确认后由有权限的一方提交。
- 遵循 `AGENTS.md`：不要与其他 agent 同时跑 `cargo`（会抢 `target/` 锁）；改完在变更记录中登记。不要提交真实 API Key。

### 5.2 修改 `SYSTEM_PROMPT` 的步骤

1. 编辑 `src/llm.rs` 顶部 `const SYSTEM_PROMPT: &str = r#"..."#;`。保持原始字符串包裹；Prompt 正文中避免出现连续 `"#`（会提前结束 `r#"..."#`；如需在正文中写双引号加井号，改用 `r##"..."##` 或调整措辞）。
2. 尽量保持六段标题及其顺序：`### 一句话`、`### 词义`、`### 拆分`、`### 编程语境`、`### 作用与场景`、`### 易混与示例`。当前 `render_markdown` 不依赖具体中文标题文本（任何 `### ` 开头的行都会渲染为标题，`preview` 也只是去掉行首 `#`），因此**仅改标题文字不会破坏渲染器**，但会改变用户界面/生词本预览/文档与测试预期，属于行为变更，应同步 `docs/PROMPT.md`、`README.md` 与相关说明，并保持六段稳定、不要无故增删。
3. 输出必须落在 `app.rs` 渲染器支持的 Markdown 子集内（见 5.3）：只使用 `#`/`##`/`###` 标题、`- `/`* `/`• ` 列表、行内 `**粗体**` 与反引号代码、普通段落和空行；不要在 Prompt 中要求或示范表格、围栏代码块（三个反引号）、链接、图片、有序列表、引用、删除线、斜体、4 级及以上标题、嵌套列表或 HTML。代码示例请保持「简短、单行、放在列表项内、用行内反引号」，与现有「一个简短的代码片段或例句」一致。
4. 修改要求时保持四类约束的原意与措辞一致性：篇幅 200–400 字且信息密度高；标识符每段都要解释；中文输入给英文表达与用法；不确定的冷门缩写明说「不确定」不编造。若调整字数区间，需同时评估默认 `max_tokens = 1200`、设置页允许范围 `200..=4000` 以及 `explain` 的空内容/截断行为（见 4.1、4.3），不要只改 Prompt 导致默认参数不够用。
5. 若新增段落或改变输出结构，检查 `app.rs` 的 `render_markdown` 是否支持；若需要表格/代码块等新语法，必须先在 `src/app.rs` 扩展渲染器（由 Codex 完成），并在 `docs/ARCHITECTURE.md` 7.2 与本文 5.3 更新支持范围，再改 Prompt。不要在渲染器尚未支持时先让 Prompt 要求新语法。
6. 若修改 `build_user_prompt`（例如改提示文字、分隔符、追加规则），必须同步更新 `src/llm.rs` 的现有测试；若改变 `split_identifier` 或 `normalize_term`（`src/term.rs`），同时检查 `term.rs` 测试与 `build_user_prompt` 的推测输出。

### 5.3 渲染器兼容性清单（改 Prompt 前对照）

当前 `app.rs` 的 `render_markdown` / `inline_segments` 行为（与 `docs/ARCHITECTURE.md` 7.2 一致）：

| 项 | 是否支持 | 修改 Prompt 时的注意点 |
| --- | --- | --- |
| 标题：行首（trim 后）为 `### `、`## `、`# ` | 支持 | 去掉前缀后统一渲染为 15 px、加粗、强调色文本；**各级标题样式相同**，不要指望 `#` 比 `###` 更大。`#### ` 及更深级别不匹配，会按普通行显示。 |
| 列表：行首为 `- `、`* `、`• ` | 支持 | 渲染为加粗的「•」+ 行内内容；不支持嵌套或子列表缩进语义。 |
| 行内 `**粗体**` | 支持 | `**` 是开关，不要求配对；未配对的 `**` 会被吞掉而不是原样显示。处于行内代码中时 `**` 不生效。 |
| 行内反引号代码 `` `code` `` | 支持 | 反引号总是切换代码状态，未配对的反引号也会被吞掉；代码内不解析 `**`。 |
| 表格 `| a | b |` | 不支持 | 不要要求输出表格；`render_markdown` 会把每行当普通文本/列表处理。 |
| 围栏代码块（三个反引号） | 不支持 | 反引号会被当作行内代码开关并吞掉，代码围栏标记会丢失；代码片段请写在同一行行内反引号中。 |
| 缩进代码块 | 不支持 | 不会保留等宽块格式；按普通行渲染。 |
| 链接 `[text](url)`、图片 | 不支持 | 不会变成可点击链接/图片，按普通文本显示；不要在 Prompt 中要求输出链接。 |
| 有序列表 `1. `、任务列表 | 不支持 | 按普通行显示；需要列表时用 `- `。 |
| 引用 `> `、分割线 `---`、删除线、斜体 | 不支持 | 不保证视觉区分；行内单 `*` 原样显示，行首 `* ` 会被当列表。 |
| 4 级及以上标题、HTML、嵌套列表、转义 | 不支持 | 按普通文本或有限样式处理。 |

其他渲染细节：空行只增加 4 px 间距；普通行和列表用 `horizontal_wrapped` 自动换行；每行独立渲染，不支持行内软换行合并。生词本预览 `preview` 会逐行 `trim`、去掉行首 `#` 后拼接，累计到 90 字符停止并截断加「…」，因此第一段（「一句话」）的文字会最先出现在列表摘要中。

### 5.4 改完后的验证

当前 `src/llm.rs` 有 7 个单元测试，均不访问网络：

| 测试 | 验证内容 |
| --- | --- |
| `prompt_mentions_split_guess_for_identifiers` | `build_user_prompt("getUserById")` 包含 `get / User / By / Id` |
| `prompt_has_no_split_guess_for_simple_words` | `build_user_prompt("borrow") == "词条：borrow"` |
| `parses_openai_error_body` | 从典型 OpenAI 错误 JSON 中提取 `error.message` |
| `official_deepseek_payload_disables_thinking_by_default` | 默认 `Settings` 构造的 payload 中 `thinking.type == "disabled"` |
| `official_deepseek_payload_can_enable_thinking` | `Settings.thinking = true` 时 `thinking.type == "enabled"` |
| `non_deepseek_endpoints_never_get_the_thinking_field` | 非官方 `base_url`（`https://dashscope.aliyuncs.com/compatible-mode/v1`）即使 `thinking = true` 也不含 `thinking` 字段 |
| `missing_key_is_reported_without_network_call` | 默认 `Settings` 无 API Key 时 `explain` 在请求前返回含 `API Key` 的错误 |

推荐验证顺序（由有权限的 agent 在无并发 cargo 时执行；本 agent 未执行）：

1. `cargo test --locked`（全部测试；或 `cargo test llm::tests` 只跑 `llm` 模块测试，`cargo test prompt_` 只跑两个 prompt 测试）。按 2026-12-20 00:16 实测（lead 00:18 同步），当前全量为 **92 passed = 52 单元 + 40 集成**（含新增的 `single_instance` 1 个 Windows-only 单测），其中 `llm::tests` 的 7 个测试（含两个 prompt 测试）已实测通过；历史测试数不再逐项列出（见 `AGENTS.md` 变更记录）；当前为 92 passed（52 + 40）。若修改 Prompt 只动了 `SYSTEM_PROMPT` 文案、未动 `build_user_prompt`，这两个 prompt 测试仍应通过——它们校验的是 user prompt 的拆分推测，不是 `SYSTEM_PROMPT` 文本本身。thinking 的 3 个测试只覆盖 `build_payload` 构造，400/422 去字段重试分支没有自动化测试；`finish_reason == "length"` 的截断警告也没有自动化测试（需要真实/模拟 HTTP 响应）。注意：`tests/tmp_txt_real.rs` 是读取用户桌面 `wordbook.txt` 的临时验证文件（1 例，未 `#[ignore]`），始终不应计入正式测试或提交；00:01 检查时仍在，00:09 复核已不在 `tests/`（若保留会依赖本机文件）。
2. `cargo fmt --check`（或 `cargo fmt`）与 `cargo clippy --all-targets -- -D warnings`、`cargo build`，确认无编译/格式/警告回归。
3. 若改了 `build_user_prompt` 或 `split_identifier`，补充/调整对应断言并确认 `term.rs` 的 6 个测试仍通过；新增行为应同时覆盖「标识符多段」与「简单单词/中文单段」两类输入。
4. 在真机用真实 API Key 调用一次并检查：六段是否齐全、总字数是否接近 200–400、标识符是否逐段解释、冷门缩写是否如实说「不确定」、中文输入是否给出英文表达、输出是否全部落在 5.3 支持语法内、UI 渲染与生词本预览是否正常。**单元测试不能验证模型实际输出质量**，因为不调用真实服务。A3 真机冒烟已于 2026-12-19 通过（真实查词与连接测试成功、生词本/朗读/热键/导入导出/托盘等均验证），但**改动 Prompt 后仍应重新做一次真实查词抽查**，尤其是六段结构、字数与渲染兼容性。
5. 任何 Prompt 改动都不会回填已保存生词本：历史解释保持旧文本；如需按新 Prompt 更新，逐条「重新解释」（`auto_save` 开启时会更新库中解释），或重新导入。

## 6. 当前限制与待同步

- **不可配置**：`SYSTEM_PROMPT` 硬编码在 `src/llm.rs`；`settings.json` / 设置页没有 Prompt 编辑、Prompt 版本、few-shot 示例、按语言/词条类型分流或 per-term 模板；可调的只有 `api_key`、`base_url`、`model`、`max_tokens`、`temperature`、`auto_save`、`thinking`、`pinned`、`fixed_size`、`hotkey`、`start_with_windows`（后四项与 Prompt/请求体无关）。v0.2 规划中的 `answer_style`、`tts_*`、`data_dir`、`explain_language`、`ui_language`、`theme`、`conflict_processes` 等字段**均尚未实现**（见 `docs/roadmap-v0.2.md`）。
- **思考模式（thinking）**：`Settings.thinking` 默认 `false`；仅 DeepSeek 官方接口发送 `thinking`，非官方端点不带该字段（开关不生效）；官方接口返回 400/422 且响应体提及 `thinking` 时自动去字段重试一次；`ping` 同样遵循（官方接口默认带 `disabled`）。开启后可能显著变慢、消耗更多 token，且当前不流式、只读取 `choices[0].message.content`（不解析 `reasoning_content` 等推理字段）。A3 已验证设置页「开启深度思考」可见、默认关闭；`thinking=true` 下的真实耗时/返回形态与 400/422 重试分支仍无专项真机/自动化记录，仅 payload 构造有 3 个单测。
- **无流式输出**：`stream: false` 固定，模型完整返回后才更新界面。
- **自动重试有限**：仅「官方接口请求带 `thinking` 且返回 400/422、响应体小写含 `thinking`」时去字段重试一次（见 §4）；其它失败直接展示错误，无降级；`ping` 只做 HTTP + JSON 粗略检查，不校验模型输出。
- **长度截断只追加警告（不报错）**：`content` 非空且 `finish_reason == "length"` 时，`explain` 在末尾追加 `⚠️ 输出达到 max_tokens 上限，可能被截断：把设置里的 max_tokens 调大后点「重新解释」。`（`llm.rs:70-76`，见 4.3）；其它截断原因或服务端未标 `length` 时无提示。警告会进入 `result`，开启 `auto_save`（或手动加入生词本）时也会写入生词本，缓存命中仍带警告；点「重新解释」或调大 `max_tokens` 可刷新。
- **中文输入与拆分**：Prompt 未对中文输入单独分流；「拆分」段对中文词条该写「无需拆分」还是构词说明由模型自行判断。A3 已通过中文词条查词，但该段的固定写法仍无专项样例/自动化覆盖；`has_cjk` 仅用于 TTS。改 Prompt 后可抽查一次中文输入。
- **默认模型 `deepseek-flash`**：`docs/分工详情单.md` 的待确认事项仍列有默认模型名待用户确认；若最终更换默认模型，需同步 `src/settings.rs` 的 `DEFAULT_MODEL`、设置页/README 示例、`docs/ARCHITECTURE.md` 与本文。
- **测试状态**：A2 已通过（当时仅单元测试）；B7 集成测试 28 例合入、Codex 21:15–21:16 新增 thinking、21:19–21:20 修复批次、lead 的 B-续3 回归集成测试（`tests/regression_integration.rs` 6 例）、A-续 系列、C-续2/3、D-续4（`tests/txt_integration.rs` 6 例）、托盘/自启/图标批次与 C-续4 单实例批次后，2026-12-20 00:16 实测 `cargo test --locked` **92 passed = 52 单元 + 40 集成**（单元 app 4 / autostart 2 / capture 6 / hotkey 9 / llm 7 / settings 3 / single_instance 1 / term 6 / wordbook 14；集成 regression 6 + settings 6 + term 10 + txt 6 + wordbook 12 = 40），`src/llm.rs` 的 7 个单元测试（含两个 prompt 测试与 3 个 thinking payload 测试）均在其中通过；新增的 `single_instance` 1 个 Windows-only 互斥量单测不在 `llm.rs`。`cargo fmt`、`cargo clippy --all-targets -- -D warnings` 通过（exit 0），`cargo build --release` 通过（release exe **11,807,744 B、mtime 2026-12-20 00:16:36**，含 C-续4 单实例）；A3 真机冒烟已通过（见 `docs/ARCHITECTURE.md` 9.1 与 `AGENTS.md`；lead/Codex 报告，本 agent 未运行 `cargo` 或真实接口）。`tests/tmp_txt_real.rs` 为临时真机验证文件（1 例），00:01 仍在、00:09 复核已不在 `tests/`，不计入 40 个正式集成用例，始终不应提交或在 CI 运行。原分工单写作时「prompt 测试尚未实际执行」「A3 尚未完成」的说法均已过时（见文首）。Prompt 质量（六段结构、字数、中文拆分写法）与 thinking=true 行为仍需在改 Prompt 后真机抽查验证；单实例修复未触碰 `src/llm.rs`。
- **集成测试**：`tests/` 已落地 5 个正式文件、40 个集成用例：`term_integration.rs`（10 例）、`wordbook_integration.rs`（12 例）、`settings_integration.rs`（6 例，`Settings` 字面量已补 `thinking` 等新字段）、`regression_integration.rs`（6 例，B-续3 新增：CSV 精确往返/多次往返/`word`/`term` 数据行、Anki 元信息头与 `#define`/`#include`、`thinking` 序列化与旧配置反序列化）、`txt_integration.rs`（6 例，D-续4 新增：TSV 行格式、块格式往返、纯词表、重复导入覆盖、导出转义、缺失文件报错）；均通过 `lexicode` 库公开接口调用，离线、不启 GUI、不依赖本机数据。另 `tests/tmp_txt_real.rs`（1 例，读桌面 `wordbook.txt`）为临时文件，00:01 仍在、00:09 复核已不在 `tests/`，不应保留。`build_user_prompt`、`build_payload`、`sends_thinking_flag` 是 `llm.rs` 私有函数，这些集成测试不能直接调用，相关测试继续作为模块内单元测试保留。若未来希望集成测试覆盖 Prompt 或 payload 构造，需由 Codex 调整可见性或增加公开封装。
- **CI / 发布工作流**：`.github/workflows/ci.yml`（`windows-latest`；fmt → clippy `-D warnings` → test → build，`--locked`）与 `.github/workflows/release.yml`（`v*` tag 触发）已落地，但均未在 GitHub runner 实跑；相关状态见 `docs/ARCHITECTURE.md` 第 8、9.1 节。
- **文档漂移**：2.1 的 Prompt 原文为当前源码快照（2026-12-19 21:21 版本；2026-12-20 00:16 复核 `src/llm.rs` 仍为 281 行，Prompt 文本、`build_user_prompt`、`build_payload`、`sends_thinking_flag`、`explain` 截断逻辑均未变；00:15–00:16 的单实例修复只改 `src/main.rs`/`src/tray.rs`/`src/lib.rs`/`Cargo.toml` 并新增 `src/single_instance.rs`）；行号仍为 `SYSTEM_PROMPT` 9–39、`explain` 42–79、空内容 63–68、length 警告 70–76、`sends_thinking_flag` 101–104、`build_payload` 106–123、`request` 125–158、`build_user_prompt` 189–196。`src/llm.rs` 更新后请同步本文（待同步）。本文与 `docs/ARCHITECTURE.md`（2026-12-20 00:20–00:27 按 00:16 源码同步单实例与 92 passed）、`docs/roadmap-v0.2.md`（已按同批源码更新状态）中关于 Prompt、参数默认值、渲染器支持范围的描述应保持一致；`README.md`、`CHANGELOG.md`、`CONTRIBUTING.md` 由 lead/readme-docs 维护（`docs/issues-from-dsh.md` 已由本 agent 标注历史快照并加当前摘要），本 agent 只改 `docs/ARCHITECTURE.md`、`docs/PROMPT.md`、`docs/roadmap-v0.2.md` 与 `docs/issues-from-dsh.md`。
