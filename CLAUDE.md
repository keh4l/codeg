@AGENTS.md

## Claude Code 与服务器维护环境

- 维护环境有两处：Mac（`/Users/keh4l/Documents/Github/codeg`）和 Linux 服务器（`/www/gitroot/codeg`，Ubuntu 24.04，无显示器）。Rust 编译和全部门禁放服务器上跑（Mac 内存小，编译会卡死）；桌面开发版（`pnpm tauri dev`）和只在 macOS 上的功能回 Mac 验证。在服务器上：
  - 同时跑着用户正在用的 Codeg（端口 3080，宝塔守护）：不要停、重启或替换它，测试实例换端口和数据目录，只停自己启动的进程。
  - 硬盘慢：`src-tauri/target` 是挂在内存里的 tmpfs（重启后清空），`/www/gitroot/.cargo/config.toml` 把 dev 调试信息降到行号表，不要把 `CARGO_TARGET_DIR` 指回硬盘。
  - 以 root 运行、CPU 单核慢：`cargo test` 要去掉 root 无视文件权限的能力并减少测试线程，`setpriv --inh-caps=-dac_override,-dac_read_search,-fowner --bounding-set=-dac_override,-dac_read_search,-fowner -- cargo test … -- --test-threads=28`，否则「文件不可读 / 目录只读时应当失败」的用例和只给异步步骤 50 ms 的用例会失败；`pnpm test` 加 `--maxWorkers=50%`，否则重的 jsdom 用例会超过 5 秒超时。维护服务器上的 `/root/codeg-staging/run-gate.sh` 已处理权限和线程数，但它早于 workspace 拆分，不能当作完整的当前门禁；以 `AGENTS.md` 和 `.github/workflows/test.yml` 为准，按现有包和 feature 补齐。

## 仓库技能入口

技能正文在 `.agents/skills/`；Kiro 的 `.kiro/skills/` 链接随仓库更新。Claude Code 从 `.claude/skills/` 读取本地链接，此目录不受版本控制。在仓库根目录执行以下命令，可给新 clone 建链接，或在旧 clone 升级后移除失效入口；不会覆盖自定义技能。

```bash
mkdir -p .claude/skills
for name in codeg-fork-release codeg-upstream-pr; do
  link=".claude/skills/$name"
  if [ -L "$link" ] && [ ! -f "$link/SKILL.md" ] &&
     [ "$(readlink "$link")" = "../../.agents/skills/$name" ]; then
    unlink "$link"
  fi
done
for skill_file in .agents/skills/*/SKILL.md; do
  [ -f "$skill_file" ] || continue
  dir=${skill_file%/SKILL.md}
  link=".claude/skills/${dir##*/}"
  [ -e "$link" ] || [ -L "$link" ] || ln -s "../../$dir" "$link"
done
```

如果编辑器仍显示已退役的空技能目录，可以用 `rmdir` 清理；不要删目录中的本地文件。若命令面板还显示旧名字，重新打开该仓库的会话。
