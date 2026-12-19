---
name: Bug 报告
about: 报告 LexiCode 的异常行为、错误提示或崩溃
title: "[Bug] "
labels: bug
assignees: ""
---

<!--
提交前请先：
1. 搜索已有 Issue，确认不是重复问题；
2. 阅读 README 的「已知限制与后续方向」，确认不是已说明的限制（例如：无 UI Automation 取词、热键固定不可配置、无托盘/单实例/安装包、请求非流式、取词会覆盖剪贴板等）；
3. 确认内容中不含 API Key、settings.json 内容、wordbook.db、真实用户路径或私人文本。截图与日志请先脱敏。
-->

## 问题描述

<!-- 用一两句话说明发生了什么 -->

## 复现步骤

1.
2.
3.

## 期望行为

<!-- 你认为应该发生什么 -->

## 实际行为

<!-- 实际发生了什么；如果界面有错误提示，请附上状态栏原文 -->

## 环境信息

- Windows 版本：（例如 Windows 11 23H2）
- LexiCode 版本 / commit：
- 运行方式：`cargo run --release` / `target/release/lexicode.exe` / `cargo run` / 其他
- Rust 版本（如自行构建）：
- 模型与 Base URL：（只写模型名和地址，**不要填写 API Key**）
- 触发方式：输入框查词 / 热键 `Ctrl+Alt+D` / 从剪贴板取词 / 生词本导入导出 / 设置保存或测试连接 / 其他

## 错误信息与日志

<!-- 状态栏原文、控制台输出（debug 构建）或接口报错；请先去除 API Key 与私人信息 -->

## 已尝试的排查

- [ ] 已确认 API Key、Base URL、模型名配置正确
- [ ] 已尝试「保存并测试连接」
- [ ] 已搜索现有 Issue 和 README 的「已知限制与后续方向」

## 补充信息

<!-- 截图、相关词条示例、是否必现、其他上下文 -->
