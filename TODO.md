# TODO

## 已实现（MVP 主干）

- [x] M0 窗口骨架 / 透明 / 托盘 / 单实例 / 路径回落
- [x] M1 Three.js 渲染 + 程序化占位模型 + 拖拽位置记忆
- [x] M2 SQLite 待办 + 设置面板
- [x] M3 提醒定时器 + 遮罩窗口
- [x] M4 气泡 / 点击穿透 / 右键菜单 / 相框模式
- [x] M5 README / CHANGELOG / 打包配置

## 待作者补齐

- [ ] 正式 `pet.glb` 与 `thumb.png`（Clip 命名见实施方案 6.2）
- [ ] 托盘专用剪影图标 `icons/tray.png`（当前暂用默认窗口图标）
- [ ] 干净 Win11 虚拟机安装验收
- [ ] 24h 内存稳定性实测
- [x] 绿色版 zip 脚本自动化（pnpm portable）

## 与文档差异记录

- `@tauri-apps/plugin-single-instance` 无 npm 包，仅 Rust 侧接入（符合官方现状）
- 占位模型为程序化几何体；有正式 GLB 后自动优先加载
- 提醒音效使用 Web Audio 蜂鸣，未内置 wav 文件
- Cargo `edition` 使用 2021（与方案一致；模板曾为 2024）
