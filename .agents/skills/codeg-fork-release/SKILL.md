---
name: codeg-fork-release
description: 为 keh4l/codeg 定制版发一个新版本（改版本号、写双语发版说明、打 tag、盯 Release 工作流、验证更新通道和签名）。用户说"发版 / 发新版本 / release / 打 tag"时使用。
---

# 发布定制版

调用参数（可能为空，可能是想要的版本号或这一版的要点）：$ARGUMENTS

## 约定

- 仓库：Mac 上 `/Users/keh4l/Documents/Github/codeg`，Linux 服务器上 `/www/gitroot/codeg`，从 **`keh4l` 分支**发版；`origin` = `keh4l/codeg`。
- 提交身份 `git -c user.name=keh4l -c user.email=2461454684@qq.com …`，不改 git config。
- 版本号 = 上游版本 + `-N`（N 只能是数字，Windows 安装包要求）：上游 `0.32.4` 上的第一版是 `0.32.4-1`，再发是 `0.32.4-2`；同步到上游 `0.33.0` 后从 `0.33.0-1` 开始。带 `-rc` 的 tag 会被标成预发布。
- `release.yml` 由 tag `v*.*.*` 触发，检查两件事：tag 等于 `v` + `tauri.conf.json` 的 version；tag 指向的提交在默认分支 `keh4l` 上。**发版说明 = tag 指向的那个提交的提交信息**，标题是 `codeg vX`。
- 签名：更新签名私钥已存为 fork secrets `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`，本地备份在 `~/.codeg-signing/`。**不要读取、打印或复制里面的内容。**
- 没配 Apple 证书时 macOS 包是 ad-hoc 签名、未公证（配了 `APPLE_CERTIFICATE` 等 6 个 secrets 会自动正式签名+公证）。Docker 默认不发；要发需仓库变量 `CODEG_PUBLISH_DOCKER=true`，并配 `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN`。
- 发版是公开且难撤回的操作：**推 tag 之前必须让用户确认版本号和发版说明。**

## 步骤

1. **准备**
   ```bash
   git switch keh4l && git pull --ff-only && git status --short   # 必须干净
   git fetch origin --tags && git fetch upstream
   git rev-list --count keh4l..upstream/main   # >0 说明上游有新东西没合，问用户要不要先跑 codeg-fork-sync（同步后接着发版时合并先不推，见下）；比 upstream 不比 origin/main：fork 的 main 没有定时同步了，可能落后
   BASE=$(git show $(git merge-base keh4l upstream/main):src-tauri/tauri.conf.json | python3 -c 'import json,sys;print(json.load(sys.stdin)["version"])')   # keh4l 合进来的最新上游版本
   git tag -l "v${BASE}-*" --sort=-v:refname | head -3      # 已有的 fork 版本
   PREV=$(git describe --tags --abbrev=0 --match 'v*-*' 2>/dev/null)   # 上一个 fork 版本
   ```
   新版本 `VER=${BASE}-<下一个数字>`（用户在参数里指定了就用用户的，但要符合上面的格式）。
   同步完上游接着发版时，`codeg-fork-sync` 的合并提交先留在本地，和第 5 步的发版提交一起推送：每次推送 `keh4l` 都会跑一遍约 75 分钟的 CI，同一分支的新推送还会取消没跑完的旧一遍，分两次推只是多跑一遍。
2. **整理这一版的内容**
   ```bash
   git log --oneline --no-merges ${PREV}..keh4l              # fork 自己和合进来的改动
   git log --format='%h %s' --grep='^# Release version' ${PREV}..keh4l   # 期间合进来的上游版本
   ```
   上游发版提交的信息就是上游的发版说明，可以直接引用其中的要点。
3. **改版本号**（四处，和上游的发版提交一样）：
   - `package.json` 的 `"version"`
   - `src-tauri/tauri.conf.json` 的 `"version"`
   - `src-tauri/Cargo.toml` `[workspace.package]` 的 `version`（所有 workspace 成员共享同一版本）
   - 运行 `(cd src-tauri && cargo update --workspace --offline)` 同步 `src-tauri/Cargo.lock` 里 `codeg` 与所有 workspace 成员的 `version`

   检查：`(cd src-tauri && cargo metadata --format-version 1 --no-deps --locked >/dev/null && echo ok)`。
4. **写发版说明草稿并给用户确认**。格式照上游（英文在前，分隔线，中文在后；只写有内容的小节）：
   ```markdown
   # Release version <VER>

   <一两句概述：基于上游哪个版本，fork 加了什么>

   ## New
   - **<一句话结论>** — <细节>
   ## Improved
   ## Fixed
   ## Note
   - **This build updates from keh4l/codeg, not from the official releases**, and is signed with this fork's own update key.
   - **The macOS app is not notarized.** If macOS says it is damaged or can't be opened, run `xattr -cr /Applications/codeg.app` once, or allow it in System Settings → Privacy & Security.

   -----------------------------

   # 发布版本 <VER>

   <中文概述>

   ## 新增
   ## 改进
   ## 修复
   ## 注意
   - **这个版本从 keh4l/codeg 获取更新，不再接收官方版本的更新**，并使用本 fork 自己的更新签名密钥。
   - **macOS 应用没有经过 Apple 公证。** 如果提示「已损坏」或「无法打开」，执行一次 `xattr -cr /Applications/codeg.app`，或者在「系统设置 → 隐私与安全性」里允许打开。
   ```
   配了 Apple 证书之后，去掉"未公证"那两条。
5. **提交并推送**（用户确认后）
   ```bash
   git add package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
   git -c user.name=keh4l -c user.email=2461454684@qq.com commit -F /tmp/release-notes.md   # 第一行就是 "# Release version <VER>"
   git push origin keh4l
   ```
   **不等 CI，推送后直接打 tag（第 6 步）**（2026-10-30 起，用户定的）。推送前本地门禁必须已经全过（Linux 服务器上 `/root/codeg-staging/run-gate.sh`，命令见 `codeg-fork-sync` 第 5 步）：CI 的 Linux 部分和它跑的是同样的命令，CI 只多了 macOS、Windows 上的测试；而各平台能不能编译，Release 工作流本身就会编一遍（它只编译打包，不跑测试、lint、clippy）。CI 和发版同时跑，等发版时顺带看 CI：`gh run list -R keh4l/codeg -w test.yml -b keh4l -L 1`。macOS 的 runner 在美国白天常常排不上（作业等 15 分钟拿不到 runner 就取消，没有任何步骤），那不算失败。
6. **打 tag 触发发版**
   ```bash
   REL=$(git log -1 --format=%h --grep="^# Release version ${VER}$" keh4l)
   git tag "v${VER}" "$REL" && git push origin "v${VER}"
   gh run list -R keh4l/codeg -w release.yml -L 1
   ```
   整个流程约 40–60 分钟（桌面 6 个平台 + 服务端 5 个；macOS 任务常要 1.5 小时以上，排不上 runner 时由 `release-retry.yml` 自动重跑，见「出错时」）。等待时用 `gh run view <id> -R keh4l/codeg --json status,conclusion,jobs` 轮询，中间不要逐条播报。
7. **验证**
   ```bash
   gh release view "v${VER}" -R keh4l/codeg --json isDraft,isPrerelease,assets --jq '"draft=\(.isDraft) prerelease=\(.isPrerelease) assets=\(.assets|length)"'
   curl -fsSL https://github.com/keh4l/codeg/releases/latest/download/latest.json | python3 -c 'import json,sys;d=json.load(sys.stdin);print(d["version"], len(d["platforms"]))'
   ```
   期望：不是草稿；`latest.json` 的版本等于 `VER`，有 12 个平台条目，其中有 `linux-x86_64-rpm`（v0.32.4-1 时是 36 个附件）。RPM 从 0.36.0-1 起叫 `codeg-<上游版本>-<N>.<arch>.rpm`（RPM 的版本和 release），不再是 `codeg-<VER>-1.<arch>.rpm`，由 `release.yml` 里单独的 RPM 步骤打包。需要更进一步时，下载最小的 `codeg-server-darwin-arm64.tar.gz` 和它的 `.sha256`/`.sig`（用 `curl -C - --retry 3`，大文件容易中断），`shasum -a 256 -c` 校验，再用一个临时测试调用 `crate::update::verify::verify_release_signature(data, sig, VER)` 验签，验完删除临时测试。0.36.0 起签名必须写明版本（trusted comment 里的 `version:<VER>`，桌面版 `requireSignedVersion`、服务端 `verify_signed_version` 都会检查），验签失败说没写版本时，看 `release.yml` 的 `tauri signer sign` 是否还带着 `--app-version`。
8. **汇报**：版本号、Release 链接 `https://github.com/keh4l/codeg/releases/tag/v<VER>`、各平台构建结果、验证结果、发版提交的 CI 结果（还没跑完就说明，并给出 run 链接）、需要用户注意的事。

## 出错时

- 推送 `keh4l` 或 tag 后一个运行都没出现（`gh run list` 里没有新的；手动 `gh workflow run` 报 `HTTP 422: Actions has been disabled for this repository`，而 `gh api repos/keh4l/codeg/actions/permissions` 仍是 `enabled: true`、工作流也都是 `active`）：GitHub 停用了 fork 上的工作流，登录后的 Actions 页显示「Workflows on this fork have been disabled」（2026-11 遇到过：从 11-06 起一周没跑，发 0.43.0-1 时才发现）。没有 API 能恢复，请用户打开 https://github.com/keh4l/codeg/actions 点「I understand my workflows, go ahead and re-enable them」。停用期间推的 tag 不会补跑：先确认 `gh release view v<VER>` 是 not found（没有任何 Release 挂在上面），再删远端 tag、推同名 tag 重新触发（`git push origin :refs/tags/v<VER> && git push origin v<VER>`）；删 tag 是破坏性操作，自动模式会拦下，交给用户执行或请用户放行。推送前先看一眼最近的运行时间，能早点发现。
- macOS 任务排队约 15 分钟拿不到 runner 被取消（标注 `The job was not acquired by Runner of type hosted even after multiple attempts`，一步没跑；GitHub 的 macOS arm64 容量不够，美国白天常见）：**不用管**，fork 独有的 `release-retry.yml`（2026-11-24 起）在 Release 以失败结束时自动重跑这些任务，直到成功、出现真正的失败或到第 30 次（一次排不上约 15 分钟，0.48.1-1 那次缺机器从 13:40 持续到 20:10 UTC 以后）；进度看 `gh run list -R keh4l/codeg -w release-retry.yml -L 1`。它放弃了（第 30 次还没排上）再手动 `gh run rerun <id> -R keh4l/codeg --failed`。北京时间白天（美国夜里）打 tag 很少碰上。
- 某几个构建失败、原因是偶发（网络、runner）：`gh run rerun <id> -R keh4l/codeg --failed`，草稿 release 会被复用。
- 需要改代码才能修好：在 `keh4l` 上修复并推送，然后**问用户**选哪种：(a) 删掉草稿 release 和 tag 后在新提交上重打同名 tag（删 tag 属于破坏性操作），或 (b) 直接发下一个版本号 `-N+1`。
- 发版后 CI 在 macOS 或 Windows 上报测试失败：先看是真问题还是测试本身（时序、环境）。真问题告诉用户，修好后发下一个版本 `-N+1`；已经发出去的版本不撤。只有"GitHub runner 换了新 Rust、clippy 在上游原有代码上报新 lint、上游 main 也一样红"这种，不在 fork 里修，汇报里说明。
- 不要修改 `release.yml` 去绕过版本或默认分支检查。
