# SillyPup

Windows 桌宠「小笨狗」：单个原生 EXE（Rust 2024 edition + `windows-sys` + CPUI 0.4），无浏览器/JS 运行时，无外部素材。运行时是一个置顶、透明、可拖动的分层窗口：左击互动，左拖移动，右拖改尺寸（180–480，默认 300），右键角色或托盘图标打开菜单，可走路、跳跃、坐下、睡觉、写作业、找苹果，另有隐藏、置顶、开机自启和番茄钟（默认 25 分钟，可自定义 1–999 分钟，到点提示 6 秒，隐藏不暂停）。当前只适配主显示器工作区；按键气泡、状态标注、复制诊断信息尚未迁移。

## 代码与素材布局

- `src/main.rs`：唯一入口。单实例互斥体（`Local\SillyPup.Rust`）、Win32 窗口与托盘消息、鼠标输入与拖拽、16ms 帧定时器、菜单动作；读写 `%LOCALAPPDATA%\SillyPup` 下的 `size.txt`、`minutes.txt` 和 HKCU `Run\SillyPup`。
- `src/pet.rs`：行为与状态机（帧推进、行走位移、跳跃轨迹、苹果追逐、专注/犯困循环）；clip 用 `&'static str` 标识。
- `src/clips.rs`：每个 clip 的 `(帧数, fps)`，`timing` 对未知名称会 `unreachable!()`。
- `src/atlas.rs`：运行时按需解码并缓存帧；`CLIPS`、`INTERVAL` 来自构建期生成的 `index.rs`，clip 清单实际上由帧目录决定。
- `src/render.rs`：CPUI 离屏绘制到透明 DIB 后 `UpdateLayeredWindow`，含左右镜像。`src/focus.rs`：番茄钟计时、原生输入对话框与倒计时/到期提示窗。
- `src/renderer/src/assets/`：未打包的源素材（`frames/<clipId>/<clipId>_NNN.png`、`apple.png`、`base/idle_base.png`）。构建期 `tools/atlas.py` 按动作打图集，`build.rs` 连同 `resources/` 的图标与 `focus.rc` 用 windres 或 rc.exe 嵌入 RCDATA（clip 资源 id 从 101 起）。
- `src/main/`、`src/preload/`、`src/shared/`、`src/renderer/src/{animation,fsm,stage}`、`build/` 是 Electron 迁移残留（空目录或已不被读取的图标副本）；`桌宠项目-*.md` 是 Electron 时期的需求与方案，仅作历史参考，与现行实现不一致。

## 构建与验证

- 依赖 Rust stable（MSVC 或带 windres 的 MinGW 工具链）、Windows SDK、Python 3 + Pillow + numpy（`build.rs` 直接调用 `python`，可用 `RC` 指定资源编译器）。只面向 Windows，不需要引入跨平台抽象。
- 改动用 `cargo test --release --locked` 验证，发布用 `cargo build --release --locked`，唯一产物 `target/release/sillypup.exe`。构建时 `build.rs` 会重新生成图集，所以动了素材或 `atlas.py` 必须重跑测试；测试会把全部帧从图集解码并与源 PNG 比对（默认逐像素相等，lite 变体比对覆盖率），部分测试会创建真实窗口，需要可用的桌面会话。
- 变体共用同一份源码，靠 `cfg(feature = "lite")` 分支区分：`--profile lite --features lite` 用有损 WebP（192×192、16 级透明度、质量 36、每帧独立），产出 `target/lite/sillypup.exe`；`--features lite-hd` 继承 lite，保留 300×300、质量 57；默认无特性用无损逐帧差分包，每 16 帧一个关键帧。改到解码、图集格式或素材时，三种构建都要过测（lite/lite-hd 下的测试断言不同）。

## 约定

- 单文件免依赖是硬约束：素材必须从仓库内嵌进 EXE，不引入运行时下载、外部资源包或额外进程。
- `tools/atlas.py` 严格校验素材：`frames/<clipId>/<clipId>_000.png` 起连续编号、每张 300×300，不符即报错。新增或改名 clip 要同时改 `src/clips.rs` 的 `timing` 与素材目录；`atlas.rs` 会断言图集帧数与 `timing` 一致。
- 版本号取 `Cargo.toml` 的 `version`，编译发布产物前更新：测试版写作 `YY.MM.DD-Beta.hh.mm`（如 `26.12.23-Beta.16.1`，`main.rs` 在托盘提示里把时、分补齐为两位）；稳定的 `YY.MM.DD` 只在用户明确要求时使用。
- `README.md` 是现行说明，改动行为、构建方式或目录结构时同步更新；界面文案用中文。`.gitignore` 只提交源码、素材、`.rc` 与构建脚本，`target/`、`release/`、Python 缓存、`plan.md`、`HANDOFF.md`、`.env` 不入库，不要恢复 Electron/Node 构建文件。
