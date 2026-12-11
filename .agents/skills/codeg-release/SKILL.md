---
name: codeg-release
description: 从 keh4l/codeg 的 main 发布独立版本，或做不发版的打包签名演练。覆盖版本号、双语说明、门禁、tag、Release 和更新验签。用户说“发版 / 发新版本 / release / 打 tag / 发版演练”时使用。
---

# 发布 Codeg

调用参数（可选：版本号、发版要点，或只做演练）：$ARGUMENTS

## 约定

- 唯一发版仓库是 `keh4l/codeg`，唯一发版主线是 **`main`**。不配置 `upstream`，不从历史归档仓库发版。正式版使用独立的 `MAJOR.MINOR.PATCH`，按本仓库改动定号，必须大于上一个正式版；保留 `v0.53.0-1` 及更早的历史 tag，不再使用 `<上游版本>-N`。
- 保持 Releases 地址、应用标识、更新公钥和签名私钥不变。用 `gh secret list -R keh4l/codeg` 只核对仓库中的 `TAURI_SIGNING_PRIVATE_KEY`、`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 两个名字；不要读取、打印或复制私钥、密码或本地签名备份，也不要自行更换密钥。
- 无 Apple Developer ID 配置时，macOS 包为 ad-hoc 签名、未公证；只有配置齐全才走正式签名与公证。Docker 默认不发；发布镜像需要 `CODEG_PUBLISH_DOCKER=true` 和相应凭据，不要为演练临时更改正式仓库配置。
- **正式推送前需要用户确认版本号与发版说明**。请求修改规则或做演练不等于授权发版。提交用 `AGENTS.md` 约定的身份，不改 Git 全局配置。

## 只做演练

当用户要求验证打包、签名或发布流程而不发版时，使用 `workflow_dispatch`，不创建或推送 tag：

```bash
gh workflow run release.yml -R keh4l/codeg --ref main
```

默认验证 `main`；如果要验证指定的功能分支，先核对该分支已推送以及提交正确，再把 `--ref` 换成该分支。分支还只在本地时，推送需要另行确认。等待这次 `workflow_dispatch` 的结果，确认发版任务已跳过；六个桌面构建、五个服务端构建的包通过 Actions artifacts 下载。至少分别抽查一个新构建的桌面和服务端签名，用旧客户端公钥验签并核对签名内版本。演练不发布 Release，不改变 `latest.json`，不推送 Docker 镜像。

## 正式发布

1. **核对仓库和上一版。** 确认 `origin` 指向 `keh4l/codeg`、默认分支是 `main`，工作区干净，再运行：
   ```bash
   (
     set -e
     git switch main
     git fetch origin --prune --tags
     git merge --ff-only origin/main
     test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)"
     PREV=$(gh api repos/keh4l/codeg/releases/latest --jq .tag_name)
     git merge-base --is-ancestor "$PREV" HEAD
     git log --oneline --no-merges "$PREV..HEAD"
   )
   ```
   任一步出错先停：未发布的历史 tag 不是上一版，`main` 上有本地未推送提交也不能直接发版。拟定 `VER` 后，确认 `v${VER}` 在本地和远端都没被占用。从当前 `main` 开 `release/v${VER}` 准备。
2. **改版本号。** 同步 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 的 `[workspace.package].version`。在 `src-tauri/` 下运行 `cargo update --workspace --offline` 更新 `Cargo.lock`，再用 `cargo metadata --format-version 1 --no-deps --locked` 验证；不要顺手升级依赖。检查必要的 README 和专题文档是否已随改动更新。
3. **写双语说明并让用户确认。** Release 页面取 tag 对应提交的完整提交信息；第一行用 `# Release version <VER>`，英文在前，分隔线后写 `# 发布版本 <VER>` 及中文。按 New / Improved / Fixed 和新增 / 改进 / 修复组织，只写有内容的小节。说明此版本继续从本仓库获取签名更新；确实没配 Apple 公证时，才注明 macOS 包未公证并指向 README 的安装说明。
4. **跑完本地门禁。** 按 `AGENTS.md`、`CLAUDE.md` 和 `.github/workflows/test.yml` 跑维护服务器上的前端、Rust workspace（桌面、服务端、独立库与 sidecars）和架构门禁。旧机器脚本漏跑的项要补齐。若改了打包、签名或更新流程，先跑上面的不发版演练。失败时先处理，不推 tag。
5. **提交、快进 `main` 并推 tag。** 确认第 3、4 步通过；`VER` 是确认过的版本，`NOTES_FILE` 指向已确认的说明。只暂存本次发版的文件，确认提交里没有无关改动。下面的命令按顺序执行，任一步失败就停，不使用强推：
   ```bash
   (
     set -euo pipefail
     : "${VER:?先设置已确认的版本号}" "${NOTES_FILE:?先设置已确认的说明文件}"
     git add package.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json
     git -c user.name=keh4l -c user.email=2461454684@qq.com commit -F "$NOTES_FILE"
     REL=$(git rev-parse HEAD)
     git push origin HEAD:refs/heads/main
     test "$(git ls-remote --exit-code origin refs/heads/main | cut -f1)" = "$REL"
     git tag "v${VER}" "$REL"
     git push origin "refs/tags/v${VER}"
   )
   ```
   `release.yml` 只接受版本相符、提交已在默认分支历史内的 tag。**本地门禁已过就不等远端 Test 完成才推 tag**。以确切的 tag 查 Release run，以同一个提交查 `main` 上的 Test，不要误看别的提交：
   ```bash
   gh run list -R keh4l/codeg -w release.yml -b "v${VER}" -e push -L 1
   gh run list -R keh4l/codeg -w test.yml -b main --commit "$(git rev-parse "v${VER}^{commit}")" -L 1
   ```
6. **验收正式更新。** 确认 Release 已公开，不是草稿或预发布；看正式更新清单的版本、平台与下载链接：
   ```bash
   gh release view "v${VER}" -R keh4l/codeg --json tagName,isDraft,isPrerelease,assets,url
   curl -fsSL https://github.com/keh4l/codeg/releases/latest/download/latest.json |
     python3 -I -c 'import json,sys; m=json.load(sys.stdin); assert m["version"] == sys.argv[1]; assert len(m["platforms"]) == 12; assert "linux-x86_64-rpm" in m["platforms"]; print(m["version"], len(m["platforms"]))' "$VER"
   ```
   抽取桌面清单中的一个安装包和服务端的一个归档（如 `codeg-server-darwin-arm64.tar.gz`），验证服务端 `.sha256` 并用 `src-tauri/tauri.conf.json` 中的公钥验签两者。Tauri 的公钥和 `.sig` 是 base64 包裹的 minisign 文本：解包后用 `minisign -V`，还要检查**已验签**的 trusted comment 中含 `version:${VER}`。桌面用清单中的签名，服务端用对应 `.sig`。不运行下载的程序验证签名；签名内版本不对时检查打包是否仍传 `--app-version`。正式版的 RPM 形如 `codeg-<VER>-1.<arch>.rpm`。
7. **汇报。** 列出版本、Release 链接、构建与更新验证结果、Test run 状态（未完就标明）。不要为了验收重启或升级正在使用的服务器实例。

## 出错时

- **没触发：** 核对 Actions 已启用、tag 和提交的位置以及工作流触发条件。不能绕过 `release.yml` 的校验，也不要自动删 tag 重推。
- **GitHub runner 未领取作业：** `release-retry.yml` 可在符合条件时自动重跑失败的发版作业；先核对失败注释和重跑状态。若是偶发网络/runner 错误、自动重试已结束，再对本次 run 使用 `gh run rerun <id> -R keh4l/codeg --failed`；未发布的草稿可复用。不要把真正的构建失败当成 runner 问题。
- **需要改代码：** 保留已发布的版本和 tag，修好以后发新的补丁版本。仅当版本尚未发布且用户另行确认时，才允许处理其草稿和未公开发布的 tag。
