---
name: codeg-fork-sync
description: 为独立维护的 Codeg 按需引入 spacering-net/codeg 的改动。先列出真实的功能和修复，再用提问工具让用户选具体项目或同步整个上游。不配置上游 remote，不自动同步或发版。
---

# 按需引入上游改动

调用参数（功能名称、上游 PR、commit 或明确要整批合并的版本）：$ARGUMENTS

独立仓库仍保留共同的 Git 历史，可以合并或挑选上游代码，不依赖 GitHub 的 Fork 关系。`keh4l/codeg` 的 `main` 是开发和发版主线，`origin` 指向本仓库。不新增 `upstream` remote、上游镜像分支或定时任务，不用 `gh repo sync`。

## 1. 盘点上游，再用提问工具选范围

### 先做只读盘点

- 从本仓库最新的 `origin/main` 出发，默认检查上游 `main`；调用时指定上游版本则以该版本为候选上限。临时用 URL 拉取，不导入上游 tag、不改 Git 配置，也不切分支或改工作区。下面的命令在同一个 shell 中执行：
  ```bash
  SOURCE_URL=https://github.com/spacering-net/codeg.git
  git fetch --no-tags origin refs/heads/main &&
    BASE=$(git rev-parse --verify 'FETCH_HEAD^{commit}') &&
    git fetch --no-tags "$SOURCE_URL" refs/heads/main &&
    SOURCE=$(git rev-parse --verify 'FETCH_HEAD^{commit}') &&
    git merge-base "$BASE" "$SOURCE" &&
    git log --oneline --right-only --cherry-pick "$BASE...$SOURCE"
  ```
  若指定**上游 tag**，把 `refs/heads/main` 换成 `refs/tags/$SOURCE_TAG`（先设为准确的标签名）。记住解析后的 `BASE` 和 `SOURCE` SHA，后续只用这份上游快照，不依赖下一次 fetch 已经覆盖的 `FETCH_HEAD`。拉取失败、没有共同历史或来源不确定时先停，不猜候选。
- 用 `git show` 和上游 PR 核对实际差异，按功能或修复归组，不把提交标题原样堆给用户。已经合并、挑入或重写实现的改动不要重复列。逐项给出**可理解的功能名、用户会看到的变化、PR/提交及必要依赖**。调用参数点名的功能排在前面；给的是 PR 时，用 `gh pr view <编号> -R spacering-net/codeg` 核对已合并的落地提交，不用未合并的 PR 源分支冒充上游。没有可引入的改动就说明并结束。

### 当场用工具让用户选

- **调用 `/codeg-fork-sync` 或只说「同步上游」而未明确范围时，列出候选并用提问工具收集选择。** 优先使用 Codeg 的 `ask_user_question`（可能显示为 `mcp__codeg-mcp__ask_user_question`），或宿主等价的结构化提问工具，不只在普通消息里问。已经对本次范围作出明确选择的请求（例如「只同步 PR #123，不用再问」）按已选范围处理，不再确认。工具不可用时只给候选清单，停在预览等用户明确选择。
- 「同步整个上游」的选项说明写明来源分支或版本、短 SHA，并说明会合并到该快照为止的全部差异，包括没有单列成选项的改动。全量不作为推荐项。
- **1–3 项候选**：在同一道题中把每项功能或修复单独列成选项，同时提供「同步整个上游」。允许勾选多个功能；若要全量，提示只勾全量那一项。推荐项放第一项，尾缀 ` (Recommended)`。
- **超过 3 项候选**：先按主题列出清单，再用提问工具单选「按功能挑选 (Recommended)」「同步整个上游」「暂不同步」。选「按功能挑选」后，继续用提问工具按组列出真实功能，允许多选；每题最多三项功能外加「本组不选」，每次最多四题，更多就分批。不只显示少数候选，也不要把没展示的项目当成已选。
- 在选择明确前不建集成分支、不 `cherry-pick`、不合并。取消、暂不同步或没有选中任何项就停止；同时选了部分功能和全量、意思不明确时，只澄清范围，不擅自全量。Codeg 工具返回 `pending: true` 时，用同一个 `question_id` 调 `get_question_answer` 等当前答案，不重新发同一道题。选定后只执行选中的范围，不再问一次「是否继续」；选择不等于授权推送或发版。

## 2. 在独立主线的临时分支上集成

先确认工作区干净、没有其他操作进行中。更新 `origin/main`，本地 `main` 只能快进且须与之对齐；从它开 `sync/<topic>`，不要直接在 `main` 上试合。

- **挑功能（默认）**：确认目标提交在已取的上游历史里，按依赖顺序执行 `git cherry-pick -x`（提交身份见 `AGENTS.md`）。检查补丁是否也夹带无关改动；如果提交不可干净拆分，就把需要的实现适配到当前代码并注明来源，不为了一个功能吞下整批。对于 merge commit，不能盲挑；先核对父提交和要引入的差异。冲突后也应在提交信息里保留来源 SHA。
- **整批合并（仅明确选择时）**：只合并选择题中展示并固定的 `$SOURCE`，先看全部新增提交与影响。用 `git merge --no-ff --no-commit "$SOURCE"`，检查结果再提交。不允许不相关历史、不重写 `main`、不强推。最终合入本仓库时保留这次 merge 的父提交，不 squash 掉上游祖先。
- 冲突用 `git diff --name-only --diff-filter=U` 逐项看，不把共享文件整份替换成上游版本。需要放弃时，按当前操作使用 `git cherry-pick --abort` 或 `git merge --abort`。即使无文本冲突，也要核对相同功能是否被上游实现悄悄替换。

## 3. 保住独立版的配置和行为

| 核对项 | 处理规则 |
| --- | --- |
| 版本及锁文件 | 保留本仓库当前版本。核对 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 的 workspace 版本与 `Cargo.lock` 中成员版本；确有依赖变更才核对、合并相应锁文件条目，不整份照搬。 |
| 更新与安装 | 保留 `app.codeg` 标识、本仓库 Releases 地址和更新公钥；同时核对桌面 `tauri.conf.json` 与服务端 `src-tauri/src/update/`。`install.sh`、`install.ps1` 和 CLI 的安装入口继续指向 `keh4l/codeg` 的 `main`。 |
| CI、发版、文档与技能 | 保留 `.github/workflows/` 的 `main` 和独立签名、打包规则，以及本仓库的 README、`AGENTS.md`、`CLAUDE.md` 和技能。不要带回自动同步、向上游提 PR 或上游定号的流程。 |
| 已发布数据与本地功能 | 不删、不改名已发布的数据库迁移；有迁移冲突要核对执行顺序及旧库升级。涉及已有定制时，用原有测试确认行为仍在（例如移动端交互、委托续跑、远程 Web 性能、macOS 本地凭据）；不确定是否用上游实现替换时先说明取舍。 |

涉及原有定制的大范围冲突，可用 `git show b0de8f48c:.agents/skills/codeg-fork-sync/SKILL.md` 查迁仓前的冲突记录。它只用于定位旧改动，里面的分支、同步命令和版本规则已废弃。

## 4. 验证并汇报

在维护服务器按 `AGENTS.md`、`CLAUDE.md` 和 `.github/workflows/test.yml` 验证。挑单项时跑相关测试和受影响入口的检查；整批合并时跑当前 workspace 与前端完整门禁。桌面 Rust 构建若需要 `out/`，先完成前端构建。涉及用户行为，更新受影响的十种 README 和专题文档。最后用 `git diff --check` 和对独立版 `main` 的差异确认没有残留冲突或越界改动。

汇报来源 SHA、引入了什么、哪些上游改动没带进来、冲突和验证结果。不因一次同步自动推送、合入 `main`、打 tag 或发版；这些操作要有用户授权。发版另走 `codeg-release`。
