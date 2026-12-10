---
name: codeg-fork-release
description: 为独立维护的 keh4l/codeg 发一个新版本（改版本号、写双语发版说明、打 tag、盯 Release 工作流、验证更新通道和签名）。用户说"发版 / 发新版本 / release / 打 tag"时使用。
---

# 发布 Codeg

调用参数（可能为空，可能是想要的版本号或这一版的要点）：$ARGUMENTS

## 约定

- 仓库：Mac 上 `/Users/keh4l/Documents/Github/codeg`，Linux 服务器上 `/www/gitroot/codeg`，从 **`main` 分支**发版；`origin` = `keh4l/codeg`。
- 提交身份 `git -c user.name=keh4l -c user.email=2461454684@qq.com …`，不改 git config。
- 独立维护后的正式版使用 `MAJOR.MINOR.PATCH`，按本仓库的变更选择下一个版本，必须大于当前正式版。保留 `v0.53.0-1` 及更早的历史 tag，不用上游版本推算新版本。工作流仍会把带 `-rc` 的 tag 标为预发布。
- `release.yml` 由 tag `v*.*.*` 触发，检查两件事：tag 等于 `v` + `tauri.conf.json` 的 version；tag 指向的提交在默认分支 `main` 上。**发版说明 = tag 指向的那个提交的提交信息**，标题是 `codeg vX`。
- 签名：更新签名私钥保存在仓库的 Actions secrets `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`，本地备份在 `~/.codeg-signing/`。**不要读取、打印或复制里面的内容。**
- 没配 Apple 证书时 macOS 包是 ad-hoc 签名、未公证（配了 `APPLE_CERTIFICATE` 等 6 个 secrets 会自动正式签名+公证）。Docker 默认不发；要发需仓库变量 `CODEG_PUBLISH_DOCKER=true`，并配 `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN`。
- 发版是公开且难撤回的操作：**推 tag 之前必须让用户确认版本号和发版说明。**

## 步骤

1. **准备**
   ```bash
   git switch main && git pull --ff-only && git status --short   # 必须干净
   git fetch origin --tags
   PREV=$(gh release view -R keh4l/codeg --json tagName --jq '.tagName')
   git merge-base --is-ancestor "$PREV" HEAD
   ```
   从本仓库最新正式 Release 取上一版，不要把历史里只有 tag、没有 Release 的提交误当成上一版。若查不到 Release 或它不在 `main` 的历史上，先排查，不打 tag。拟定新版本 `VER`，确认 `v${VER}` 未占用。
2. **整理这一版的内容**
   ```bash
   git log --oneline --no-merges "${PREV}..main"
   ```
3. **改版本号**（四处）：
   - `package.json` 的 `"version"`
   - `src-tauri/tauri.conf.json` 的 `"version"`
   - `src-tauri/Cargo.toml` `[workspace.package]` 的 `version`（所有 workspace 成员共享同一版本）
   - 运行 `(cd src-tauri && cargo update --workspace --offline)` 同步 `src-tauri/Cargo.lock` 里 `codeg` 与所有 workspace 成员的 `version`

   检查：`(cd src-tauri && cargo metadata --format-version 1 --no-deps --locked >/dev/null && echo ok)`。
4. **写发版说明草稿并给用户确认**。英文在前，分隔线，中文在后；只写有内容的小节：
   ```markdown
   # Release version <VER>

   <一两句概述：这一版解决了什么问题>

   ## New
   - **<一句话结论>** — <细节>
   ## Improved
   ## Fixed
   ## Note
   - **This build updates from keh4l/codeg, not from the official releases**, and is signed with this repository's update key.
   - **The macOS app is not notarized.** If macOS says it is damaged or can't be opened, run `xattr -cr /Applications/codeg.app` once, or allow it in System Settings → Privacy & Security.

   -----------------------------

   # 发布版本 <VER>

   <中文概述>

   ## 新增
   ## 改进
   ## 修复
   ## 注意
   - **这个版本从 keh4l/codeg 获取更新，不再接收官方版本的更新**，并使用本仓库的更新签名密钥。
   - **macOS 应用没有经过 Apple 公证。** 如果提示「已损坏」或「无法打开」，执行一次 `xattr -cr /Applications/codeg.app`，或者在「系统设置 → 隐私与安全性」里允许打开。
   ```
   配了 Apple 证书之后，去掉"未公证"那两条。
5. **提交并推送**（用户确认后）
   ```bash
   git add package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
   git -c user.name=keh4l -c user.email=2461454684@qq.com commit -F /tmp/release-notes.md   # 第一行就是 "# Release version <VER>"
   git push origin main
   ```
   **不等 CI，推送后直接打 tag（第 6 步）**（2026-10-30 起，用户定的）。推送前本地门禁必须已经全过（Linux 服务器上 `/root/codeg-staging/run-gate.sh`，见 `AGENTS.md` 和 `CLAUDE.md`）：CI 的 Linux 部分和它跑的是同样的命令，CI 只多了 macOS、Windows 上的测试；而各平台能不能编译，Release 工作流本身就会编一遍（它只编译打包，不跑测试、lint、clippy）。CI 和发版同时跑，等发版时顺带看 CI：`gh run list -R keh4l/codeg -w test.yml -b main -L 1`。macOS 的 runner 在美国白天常常排不上（作业等 15 分钟拿不到 runner 就取消，没有任何步骤），那不算失败。
6. **打 tag 触发发版**
   ```bash
   REL=$(git log -1 --format=%h --grep="^# Release version ${VER}$" main)
   git tag "v${VER}" "$REL" && git push origin "v${VER}"
   gh run list -R keh4l/codeg -w release.yml -L 1
   ```
   整个流程约 40–60 分钟（桌面 6 个平台 + 服务端 5 个；macOS 任务常要 1.5 小时以上，排不上 runner 时由 `release-retry.yml` 自动重跑，见「出错时」）。等待时用 `gh run view <id> -R keh4l/codeg --json status,conclusion,jobs` 轮询，中间不要逐条播报。
7. **验证**
   ```bash
   gh release view "v${VER}" -R keh4l/codeg --json isDraft,isPrerelease,assets --jq '"draft=\(.isDraft) prerelease=\(.isPrerelease) assets=\(.assets|length)"'
   curl -fsSL https://github.com/keh4l/codeg/releases/latest/download/latest.json | python3 -c 'import json,sys;d=json.load(sys.stdin);print(d["version"], len(d["platforms"]))'
   ```
   期望：不是草稿；`latest.json` 的版本等于 `VER`，有 12 个平台条目，其中有 `linux-x86_64-rpm`（v0.32.4-1 时是 36 个附件）。独立正式版的 RPM 叫 `codeg-<VER>-1.<arch>.rpm`；历史版本 `A.B.C-N` 对应 `codeg-A.B.C-N.<arch>.rpm`（RPM 版本 `A.B.C`、发行号 `N`）。需要更进一步时，下载最小的 `codeg-server-darwin-arm64.tar.gz` 和它的 `.sha256`/`.sig`（用 `curl -C - --retry 3`，大文件容易中断），`shasum -a 256 -c` 校验，再用一个临时测试调用 `crate::update::verify::verify_release_signature(data, sig, VER)` 验签，验完删除临时测试。0.36.0 起签名必须写明版本（trusted comment 里的 `version:<VER>`，桌面版 `requireSignedVersion`、服务端 `verify_signed_version` 都会检查），验签失败说没写版本时，看 `release.yml` 的 `tauri signer sign` 是否还带着 `--app-version`。
8. **汇报**：版本号、Release 链接 `https://github.com/keh4l/codeg/releases/tag/v<VER>`、各平台构建结果、验证结果、发版提交的 CI 结果（还没跑完就说明，并给出 run 链接）、需要用户注意的事。

## 出错时

- 推送 `main` 或 tag 后没有工作流运行：检查仓库 Actions 权限、工作流是否启用，以及该提交 / tag 的触发条件。若停用期间的 tag 没触发，先确认没有已发布的 Release，再请用户确认是否重推 tag；不要自动删除 tag。
- macOS 任务排队约 15 分钟拿不到 runner 被取消（标注 `The job was not acquired by Runner of type hosted even after multiple attempts`，一步没跑；GitHub 的 macOS arm64 容量不够，美国白天常见）：**不用管**，仓库的 `release-retry.yml`（2026-11-24 起）在 Release 以失败结束时自动重跑这些任务，直到成功、出现真正的失败或到第 30 次（一次排不上约 15 分钟，0.48.1-1 那次缺机器从 13:40 持续到 20:10 UTC 以后）；进度看 `gh run list -R keh4l/codeg -w release-retry.yml -L 1`。它放弃了（第 30 次还没排上）再手动 `gh run rerun <id> -R keh4l/codeg --failed`。北京时间白天（美国夜里）打 tag 很少碰上。
- 某几个构建失败、原因是偶发（网络、runner）：`gh run rerun <id> -R keh4l/codeg --failed`，草稿 release 会被复用。
- 需要改代码才能修好：在 `main` 上修复并推送，然后**问用户**选哪种：(a) 删掉草稿 release 和 tag 后在新提交上重打同名 tag（删 tag 属于破坏性操作），或 (b) 修复后发下一个补丁版本。
- 发版后 CI 在 macOS 或 Windows 上报测试失败：先看是真问题还是测试本身（时序、环境）。真问题告诉用户，修好后发下一个补丁版本；已经发出去的版本不撤。
- 不要修改 `release.yml` 去绕过版本或默认分支检查。
