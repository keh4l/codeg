---
name: codeg-add-builtin-agent
description: 给 Codeg 新增内置 ACP 智能体。先用隔离环境验证真实 ACP 协议，再更新 Rust workspace、MCP 和技能、前端、i18n 及文档。用户说“加一个 agent / 内置某某 CLI / 集成新智能体”时使用。
---

# 新增内置智能体

调用参数（智能体名称、启动命令、文档链接等）：$ARGUMENTS

从本仓库的 `main` 开功能分支；不配置 `upstream`，也不向旧归档仓库提交 PR。找最接近的现有实现：厂商安装器可参考 Kiro CLI，原生 ACP 可参考 [MiniMax Code](../../../docs/agents/minimax-code.md)，需要独立桥接器可参考 [ZCode](../../../docs/agents/zcode.md)。旧提交里的文件位置只作历史参考，以当前 workspace 为准。

## 1. 先验证真实 ACP

- 记录 CLI/桥接器版本、启动命令和可用平台。先查实际安装方式，再选 `AgentDistribution`：npm → `Npx`、按平台发布的二进制 → `Binary`、PyPI → `Uvx`、只能用厂商安装器且不应由 Codeg 托管 → `System`。桥接器的版本和厂商 CLI 的版本分开记录。
- 在临时 HOME（或该 CLI 确认支持的配置目录）和只含测试文件的工作目录运行 ACP。只带必要的环境与测试凭据，不指向正式会话目录；需要厂商登录而当前环境做不了，就写明未验证，不读取或复制用户凭据。不要复用从 Codeg 会话里继承的 `CODEG_DATA_DIR`、`CODEG_HOME`、`GIT_CONFIG_*` 或 CLI 会话 ID。
- 保存脱敏的 JSON-RPC 样本：`initialize` 的能力、认证方式和 MCP transport → `session/new` 的模式、模型与配置项 → `session/prompt` 的工具调用/更新、流式消息和结束原因 → 实际支持的 `session/load`、`session/cancel` 和扩展通知。测试权限请求时只批准临时工作目录里的明确操作；其余拒绝，不自动全放行。记录 stdout 协议与 stderr 诊断，给每个请求设超时。
- 查清历史目录、MCP 配置归属、技能目录和重定位变量。区分智能体原生读取与 Codeg 转发，避免打开重复 MCP 连接。没有实测的能力不对用户宣称支持。

## 2. 按 workspace 更新

下列 Rust 路径相对于 `src-tauri/`。不是所有智能体都用到每项；按实测能力逐项核对。

| 位置 | 核对内容 |
| --- | --- |
| `crates/codeg-protocol/src/models/agent.rs` | `AgentType`、稳定的 wire 名、显示名和 registry ID。 |
| `crates/codeg-core/src/acp/registry.rs`、`crates/codeg-core/src/acp/custom_registry.rs` | 分发、启动参数和默认配置；已有自定义注册的冲突处理。 |
| `crates/codeg-core/src/db/service/agent_setting_service.rs` | 内置默认设置，更新 `default_enabled` 和它的守护测试；保持「我的智能体」现有的可见/启用逻辑。 |
| `crates/codeg-acp/src/acp/` 的 `preflight.rs`、`latest_release.rs`、`file_system_runtime.rs`、`connection.rs`、`session_state.rs` | 预检、版本发现、启动环境和会话生命周期；按实测处理配置项、权限、工具规范化和扩展事件。尽量把专属逻辑放独立模块，用脱敏帧写回归测试。 |
| `crates/codeg-acp/src/commands/acp.rs`、`crates/codeg-acp/src/commands/mcp.rs`、`crates/codeg-acp/src/acp/connection.rs` | `SkillStorageSpec`、`McpAppType`、MCP 读写和兼容的 transport；`load_mcp_servers_for_agent_with_env` 检查是否已由智能体直接读取。需要 MCP 编辑器支持时也检查 `crates/codeg-acp/src/commands/mcp_engine/agents.rs`。 |
| `crates/codeg-harness/src/commands/` 的 `agent_skills.rs`、`custom_skills.rs`、`experts.rs`、`science.rs`、`office_tools.rs` | 按实际支持更新技能管理和安装矩阵，验证全局和项目目录及优先级。 |
| `apps/codeg-mcp/src/tool_schema.json`、`apps/codeg-mcp/src/companion.rs` | 支持委托时更新目标 enum、列表和测试。 |
| `src/invoke_handler.rs`、`src/web/router.rs`、`src/web/handlers/` | 仅在需要新增命令时接入桌面与 Web；两条入口调用共享的 `_core`，遵守 workspace 依赖方向。 |

**历史**：有可验证的原生历史时，在 `crates/codeg-history/src/parsers/` 增加解析器并在 `mod.rs` 注册；否则用现成的 `acp_native.rs`。在 `build_agent_parser` 中传实际启动时的 `AgentEnv`，用 `for_env` 和解析器的重定位变量读取历史，不能只读 Codeg 进程自己的 HOME。检查 `crates/codeg-core/src/db/service/import_service.rs` 的导入、备份覆盖；实时流和重新打开后应读到一致的工具卡片。快照用例在 `crates/codeg-history/tests/parsers_snapshot.rs`；在 `src-tauri/` 下用 `INSTA_UPDATE=new cargo test -p codeg-history --features test-utils --test parsers_snapshot`，先审阅快照再接受。

**数据库**：只有需要迁移已有数据时才新增 `crates/codeg-db-schema/src/db/migration/` 的迁移，编号晚于本仓库现有迁移。若需要把已有 `custom:<id>` 迁到内置 wire 名，核对所有存 agent 类型的表和 JSON、保护冲突数据，参考实际迁移 `m20261015_000001_kiro_builtin_agent.rs`。`m20261001_000001_kiro_builtin_agent.rs` 是历史占位，不是实现范例；已发布的迁移不删不改名。

## 3. 前端和文档

- 检查 `src/lib/types.ts`、`src/lib/api.ts`、`src/components/agent-icon.tsx` 和 `src/components/settings/acp-agent-settings.tsx`。选项先用协商到的 `configOptions` 等信息，再为实测缺口补兼容；验证安装、升级、预检、权限和会话选择器。
- 有 MCP 支持时检查 `src/lib/mcp/types.ts`、`src/components/harness/mcp/`；有委托支持时检查 `src/components/settings/delegation-agent-defaults.tsx`。工具卡片变更同步 `src/lib/tool-call-normalization.ts` 和测试。
- 要展示的新文案同步全部十种 `src/i18n/messages/*.json`；更新 `README.md` 和 `docs/readme/README.*.md` 中受影响的智能体数量、列表和功能说明。安装方式、认证或已知限制需要说明时，更新 `docs/agents/` 的对应文档。

## 4. 验证与收尾

- 按 `AGENTS.md`、`CLAUDE.md` 和 `.github/workflows/test.yml` 跑当前 workspace 门禁：覆盖改过的 crate、桌面和服务端入口、前端和架构检查。Rust 编译放维护服务器，别把旧脚本里已经拆成独立包的检查当作通过。
- 真实验证至少走安装/启动、发一轮提示、权限请求、取消、断开重连及重新打开历史；对宣称支持的模型/模式切换、斜杠命令、MCP/技能、委托逐项验收。macOS 专属行为在 Mac 上验证。缺凭据、平台或网络时记下缺口，不把 mock 结果当作真实 CLI 已通过。
- 需要本地运行时才用临时数据目录和 `CODEG_HOME`；桌面用不同的 app identifier，Web 绑定 `127.0.0.1` 和非生产端口，从 `--no-default-features --features server-bin --bin codeg-server` 构建。生产实例 `:3080`、已安装版数据和真实 CLI 配置不碰；只停自己启动的进程。用户没要求时，不为他们另起可访问的测试实例。
- 汇报能用的功能、测试结果、没验证到的平台或能力，以及更新了哪些文档。提交、推送或开 PR 都要用户明确同意；如开 PR，只以本仓库的 `main` 为目标。
