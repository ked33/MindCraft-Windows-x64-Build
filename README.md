# MindCraft Windows x64 Build

这是 MindCraft 的独立 Windows x64 云构建仓库。仓库不复制应用源码，GitHub Actions 每次从公开源仓库拉取指定版本，并在 GitHub-hosted Windows runner 上完成测试、Release 编译和打包。

## 构建内容

- 源仓库：[gnawlrak/MindCraft](https://github.com/gnawlrak/MindCraft)
- runner：`windows-latest`
- Rust target：`x86_64-pc-windows-msvc`
- 依赖：`Cargo.lock` 锁定
- 输出：`MindCraft-<版本>-windows-x64-<源码 SHA>.zip` 和 `SHA256SUMS.txt`

构建产物会作为 GitHub Actions artifact 保存 30 天。此仓库不要求本地 Rust 或 Windows 编译环境，构建只在 GitHub Actions 中执行。

## 开始构建

在此仓库的 **Actions → Build Windows x64 → Run workflow** 中输入源仓库的分支、标签或 commit SHA。默认值是 `main`。

也可以使用 GitHub CLI 触发已发布的 `repository_dispatch` 事件：

```sh
gh api repos/ked33/MindCraft-Windows-x64-Build/dispatches \
  -f event_type=build-windows-x64 \
  -f 'client_payload[source_ref]=main'
```

工作流会先使用 `cargo test --locked --no-run` 编译测试二进制，再执行 Release 构建和 ZIP 打包。这样可以验证 Windows x64 的测试代码可编译，同时避免运行依赖图形环境或平台行为的 UI 测试。

## 许可证

构建仓库采用 MIT License。MindCraft 源代码和第三方许可仍以源仓库中的文件为准。
