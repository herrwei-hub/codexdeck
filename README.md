<p align="center">
  <img src="src/assets/logo.svg" width="80" height="80" alt="">
</p>

<h1 align="center">CodexDeck</h1>

<p align="center">轻量、专注的 Codex 账号切换工具</p>

<p align="center">
  <a href="https://github.com/herrwei-hub/codexdeck/releases">Windows 下载</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="https://github.com/herrwei-hub/codexdeck/issues">问题反馈</a> ·
  <a href="LICENSE.txt">CC BY-NC-SA 4.0</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-dark.png">
  <img src="docs/images/home-light.png" alt="CodexDeck 账号控制台，展示当前账号、5 小时和每周剩余额度、SkyDive 试用时间及账号切换操作">
</picture>

*截图使用已打码的示例账号和模拟额度。*

## 快速开始

1. 在 [Releases](https://github.com/herrwei-hub/codexdeck/releases) 下载 Windows x64 安装包。选择 EXE 或 MSI 其中一种即可。
2. 打开 CodexDeck，点击右上角的 **添加账号**。可以通过浏览器完成 ChatGPT 授权，也可以导入本机凭据、账号 JSON、Token 或 API Key。
3. 在 **设置 → 切号后启动方式** 中选择 Codex 桌面程序或 Codex CLI。请先安装对应客户端。Windows 下若未自动找到桌面程序，可在 **桌面程序路径** 中指定可执行文件。
4. 在账号列表中点击 **切换**，核对目标账号和剩余额度，再选择 **切换** 或 **切换并启动**。

> [!IMPORTANT]
> 切换会关闭正在运行的 Codex 客户端并更新本机登录凭据。请先保存工作，等正在执行的任务结束。

## 查看额度

- **当前账号**和账号列表显示 5 小时及每周的剩余百分比和重置时间。支持按邮箱或备注搜索，按可用、额度用尽、需要重新登录等状态筛选。
- **排序**默认沿用添加顺序。可在设置中改为按账号或别名排序，切换账号不会改变列表顺序。
- **订阅时间**在取得到期日期后显示剩余天数，不足一天时显示小时。将鼠标悬停在剩余时间上可查看到期日期。
- **SkyDive** 使用蓝绿色进度条。接口返回试用标记时，按 60 分钟总量估算剩余时间。可在设置中关闭显示。
- **API Key** 账号可参与切换，不查询 ChatGPT 订阅额度。

| 刷新时机 | 刷新范围 |
| --- | --- |
| 启动后 1 秒 | 全部 ChatGPT 账号 |
| 添加成功后 1 秒 | 新增的 ChatGPT 账号 |
| 每 100 秒 | 当前 ChatGPT 账号 |
| 每 15 分钟 | 全部 ChatGPT 账号 |

全量刷新期间会跳过当前账号的独立刷新。也可以随时点击 **刷新配额**，或使用单个账号旁的刷新按钮。

## 窗口与外观

再次启动 CodexDeck 会唤起已有窗口，包括已最小化或隐藏到托盘的窗口。

支持浅色、深色和跟随系统三种模式。启动时沿用上次的窗口大小。调整到常用尺寸后，在 **设置 → 默认窗口尺寸** 点击 **记住当前尺寸**，以后可用标题栏中间的尺寸按钮一键恢复。

## 本地数据与隐私

账号详情加密保存在本机，账号索引包含邮箱等信息。登录、查询额度和刷新凭据时，应用会访问对应的在线服务。

请勿公开账号数据目录、密钥文件、`auth.json` 或导出的账号 JSON。提交问题反馈前，请遮住截图和日志中的邮箱、账号标识、本机路径及凭据。

## 从源码运行

项目使用 React、TypeScript、Vite 和 Tauri 2。准备好 Node.js、npm、Rust 和 Tauri 2 的系统依赖后，在项目根目录执行以下命令。

```sh
npm ci
npm run tauri:dev
```

| 命令 | 用途 |
| --- | --- |
| `npm run build` | 检查 TypeScript 类型并构建前端 |
| `cargo test --workspace --locked` | 运行 Rust 工作区测试 |
| `npm run tauri -- build` | 构建桌面程序和安装包 |

## 致谢与许可

CodexDeck 基于 [Cockpit Tools v1.6.6](https://github.com/jlcodes99/cockpit-tools/tree/v1.6.6) 改编，聚焦 Codex 多账号管理，重新设计了控制台、额度展示和 Windows 客户端切换流程。感谢 [jlcodes99](https://github.com/jlcodes99) 和 [Cockpit Tools](https://github.com/jlcodes99/cockpit-tools) 的所有贡献者。

本项目沿用 [CC BY-NC-SA 4.0](LICENSE.txt) 许可，仅限非商业使用。分享或改编时请保留署名、注明修改，并以相同许可分发。第三方依赖和资源遵循各自的许可。

CodexDeck 是独立的第三方项目，与 OpenAI 无隶属关系。联系作者 [javake@yeah.net](mailto:javake@yeah.net)。
