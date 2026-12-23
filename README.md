# SillyPup 小笨狗桌宠

Windows 10/11，Rust + CPUI 0.4。双击单文件 sillypup.exe 即可启动，无需外部素材。旧版请先关闭并取消其开机自启，避免同时启动两份。旧需求及方案文档仅作历史参考。

- 左击互动，左拖移动；右拖调整大小（180–480 像素）。右击角色或点击通知区图标打开菜单。
- 菜单可控制走、跳、坐下、睡觉、写作业及获得苹果。拖动会取消追逐。静置约五分钟后入睡，点击可唤醒。
- 番茄钟：右键或托盘选择“开始专注”，默认 25 分钟。“自定义时长…”采用现代卡片式设置窗口（支持 15/25/45/60 分钟快捷预设、加减步进与键盘输入），可输入 1–999 分钟并立即开始，记在 `%LOCALAPPDATA%\SillyPup\minutes.txt`。再次开始会重新计时。隐藏不暂停，系统睡眠计入时长，到点显示 6 秒提醒；提前停止不提醒。退出程序不保留未完成的计时。
- 主题：右键菜单、番茄钟设置窗口与倒计时气泡支持跟随系统浅色/深色主题（默认跟随系统），也可在右键菜单的“外观与窗口”分组中手动切换为浅色或深色，保存在 `%LOCALAPPDATA%\SillyPup\theme.txt`。
- 支持隐藏、置顶、登录时启动。尺寸保存在 `%LOCALAPPDATA%\SillyPup\size.txt`，自启项位于 HKCU 的 Run 下，名为 SillyPup。移除前先关闭自启。
- 当前限定主显示器工作区。尚未迁移按键气泡、状态标注与复制诊断信息。动画编排为原生重写，不完全等同旧版。

## 构建

安装 Rust stable（MSVC 或带 windres 的 MinGW 工具链）、Windows SDK 和 Python 3（`python -m pip install Pillow numpy`）。项目根目录执行 `cargo test --release --locked`、`cargo build --release --locked`。只发布 `target/release/sillypup.exe`。构建时 tools/atlas.py 将原始 PNG 按动作生成纵向雪碧图，每 16 帧一个关键帧，逐帧无损差分压缩并记录偏移。build.rs 调用 windres（GNU）或 rc.exe（MSVC） 将图集和多尺寸图标嵌入 EXE，可通过 RC 指定资源编译器路径。

`src/main.rs` 处理 Win32 消息、托盘与分层窗口，`src/theme.rs` 检测系统深浅色并管理配色与 `theme.txt`，`src/menu.rs` 用 CPUI 绘制带圆角阴影与矢量图标的右键菜单，`src/pet.rs` 负责行为，`src/clips.rs` 保存逐帧参数。`src/atlas.rs` 按需解码并缓存最后一帧，`src/render.rs` 负责绘制，使用 CPUI Offscreen 绘制到透明表面，复用 DIB；透明像素由系统穿透。`src/focus.rs` 负责番茄钟计时、现代化时长设置窗口和气泡。隐藏时暂停帧定时器。无需浏览器或 JS 运行时。

### Lite 试用版

执行 `cargo build --profile lite --features lite --locked`，单独发布 `target/lite/sillypup.exe`（可改名为 `sillypup-lite.exe`）。需要 Pillow 支持 WebP。Lite 保留全部帧，使用 192×192、16 级透明度、质量 36 的有损 WebP。默认构建仍使用无损图集。两版共享单实例锁和设置，切换前请先退出正在运行的版本。

### Lite HD

把特性换成 `lite-hd`（继承 `lite`）即得 `sillypup-lite-hd.exe`：仍是有损 WebP，但保留 300×300 原尺寸、质量 57、16 级透明度。

## 目录结构

| 路径 | 说明 |
| --- | --- |
| `src/` | Rust 源码：`main.rs`（窗口/托盘/消息）、`theme.rs`（系统主题与配色）、`menu.rs`（自定义右键菜单）、`pet.rs`（行为）、`clips.rs`（帧参数）、`atlas.rs`（解码缓存）、`render.rs`（绘制）、`focus.rs`（番茄钟） |
| `src/renderer/src/assets/` | 未打包的原始素材：`frames/<clipId>/<clipId>_000.png…` 逐帧 PNG（300×300）、`apple.png`、`base/idle_base.png` |
| `resources/` | 图标 `icon.png` 与对话框资源 `focus.rc`，均被 `build.rs` 引用 |
| `tools/atlas.py` | 构建期脚本，生成雪碧图、图标与 `.rc` 清单，输出到 Cargo 的 `OUT_DIR` |
| `build.rs` | 调 `atlas.py`，再调 windres 或 rc.exe 嵌入资源 |
| `build/` | Electron 时期遗留的图标副本，现行构建只读 `resources/icon.png`，可随时删 |
| `release/` | 本地产出的发布副本（如 `release/<版本>/sillypup-lite-hd.exe`），已在 `.gitignore` 中忽略 |
| `桌宠项目-*.md` | Electron 时期的需求与技术方案，仅作历史参考，与当前实现不一致 |

`.gitignore` 已忽略 `target/`、`release/`、Python 缓存与日志，只提交源码、素材和构建脚本。

## 版本号

`Cargo.toml` 的 `version` 即版本号，测试版写作 `YY.MM.DD-Beta.hh.mm`（如 `26.12.23-Beta.16.1`）。SemVer 不允许预发布字段的纯数字带前导零，所以 `16.1` 在托盘提示里会显示为 `16.01`，由 `main.rs` 补齐。
