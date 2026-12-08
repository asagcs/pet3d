# 3D桌宠

常驻 Windows 桌面的 3D 小宠物：可拖拽、可互动、40 分钟休息提醒、本地待办清单，可选强制休息遮罩。

## 技术栈

- Tauri 2 + Rust
- Vue 3 + TypeScript + Pinia + Vite
- Three.js
- SQLite（`rusqlite`，数据在 exe 同级 `data/`）

## 开发

要求：Windows 10 21H2+ / Windows 11 x64，Node 20/22，pnpm 9+，Rust stable，WebView2。

```bash
pnpm install
pnpm tauri dev
```

## 功能概览

- 透明置顶桌宠窗口 + 托盘
- 单击/双击/右键/Ctrl+滚轮缩放
- 气泡对话与空闲随机动作
- 40 分钟周期提醒（可改间隔）+ 系统通知
- 可选全屏强制休息遮罩（长按跳过）
- 待办增删改完成恢复排序
- 开机自启（HKCU Run）

## 数据位置

默认：`<exe 目录>/data/`

- `task.db` — 待办
- `settings.json` — 设置
- `logs/app.log` — 日志（不记录待办正文）

若装在 Program Files 等不可写目录，会自动回落到 `%LOCALAPPDATA%\DoubaoPet3D\`。

## 强制休息遮罩 · 能力边界

**能拦：** 鼠标点击/滚轮/右键、Alt+F4（遮罩窗口）、一般窗口切换。

**不能拦：** `Ctrl+Alt+Del`、`Win` 键、`Ctrl+Shift+Esc`、部分 `Alt+Tab` 场景、系统热键。

本产品不做全局键盘钩子。若需真正锁屏，请使用系统自带的 **Win + L**。

## 3D 资产

正式角色请按 `实施方案` 第 6 节导出 GLB，放到：

`src-tauri/assets/pets/default/pet.glb`

开发时若无 GLB，前端会使用程序化占位「小豆」。

```bash
node scripts/copy_assets.mjs
```

## 打包

```bash
pnpm tauri build
```

产物：NSIS 安装包（currentUser）+ `src-tauri/target/release/3D桌宠.exe`。

绿色版建议：复制 exe 与 `resources/`，自建空 `data/`，打 zip；**不要放进 `C:\Program Files`**。

## 许可证

私人分发用途。
