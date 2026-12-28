# 第三方依赖的本地补丁

这里记录 [Arke 原项目](https://github.com/Koimsurai/Arke) 对 crates.io 软件包做的修改，供维护者核对依赖。工作区 [Cargo.toml](../Cargo.toml) 的 `[patch.crates-io]` 指向本地副本。各软件包保留原许可，完整文本见[第三方依赖许可](../THIRD_PARTY_LICENSES.md)。下文的性能数字、问题描述和测试环境来自[原始补丁说明](https://github.com/Koimsurai/Arke/blob/b7254b96c246b9927871c9611f3a24505cf2d61f/third_party/README.md)，用于解释修改原因。

[补丁维护](#补丁文件) · [Linux 窗口](#gpui-pre-linux-0314) · [Linux 渲染](#gpui-pre-wgpu-0314) · [Windows](#gpui-pre-windows-0314) · [无障碍](#accesskit_windows-0340) · [输入法](#xim-ctext-030) · [GPUI 核心](#gpui-pre-0314)

## 0.14 候选版补丁

本次同步自[上游 8a2e0dd3 的补丁说明](https://github.com/Koimsurai/Arke/blob/8a2e0dd3338e74dab9fd398ee4f6f34524ee1d08/third_party/README.md)。Windows 窗口补丁修正自绘标题栏与系统按钮重叠、虚拟文件拖放、长按键和退出处理。GPUI 核心同步窗口尺寸、键盘状态与指针离开处理。另有 Windows 无障碍控件和文件名匹配修正。具体文件见对应目录下的补丁及 [第三方声明](../THIRD_PARTY_NOTICES.md)。

## 0.14.1 与 0.14.2 开发快照

本地整合以 [0.14.1](https://github.com/Koimsurai/Arke/tree/0b1fadc8b8a0b0a384ff869d59c36f956847e65c) 和 [546ba1f5](https://github.com/Koimsurai/Arke/tree/546ba1f532b51887cc458c11787c1d0b7e3a2af6) 为界。

- `gpui-pre` 0031–0036 包含输入焦点、字体、图集、路径缓冲与无障碍调试数据的调整。
- `gpui-pre-wgpu` 0004–0005 配合共享渲染接口，分离图片并复用路径缓冲。
- `gpui-pre-windows` 0038–0052 沿用开发快照的输入法、标题栏、绘制和用户离开通知等修改。先前单独移植的窗口关闭与调整大小修复已由下列补丁接续。

## Limen 1.2.0

本次以 [0.14.2](https://github.com/Koimsurai/Arke/tree/a272bf9becaae11a505f73b8811899d1f848b0ef) 与 [0.15 开发快照](https://github.com/Koimsurai/Arke/tree/c80bbd879b38dbe0a1bc2a6e6d7269d19cc1cc96) 为界。Windows x64 本地适配于 2026-12-23。

- `gpui-pre` 0037–0042 覆盖文本截断、SVG 局部绘制、解码组件共用、鼠标松开事件、最小窗口尺寸与触摸滑动。
- `gpui-pre-windows` 按补丁文件名排序。同为 0053 的 `cjk-symbols-in-any-locale` 补上不同系统语言的中日韩符号。0054–0061 涵盖弹窗、边框命中、窗口资源释放、剪贴板图片、位置保留、旧系统、高缩放和触摸拖出。
- [0053-stable-close-and-resize](patches/gpui-pre-windows/0053-stable-close-and-resize.patch) 沿用原有文件名。旧版关闭和边框改动现由 0055、0056、0059 覆盖，重复应用会导致冲突和同名测试。当前文件只含 Limen 的窗口类名与隐藏消息窗口保护。关闭程序时，隐藏窗口若先被销毁，主窗口就无法提交最后的退出通知。`WM_QUERYENDSESSION` 和 `WM_ENDSESSION` 的系统处理流程保持不变。可用 [独立关窗测试](../tools/test-limen-window-close.ps1) 分别检查主窗口单独关闭、内部窗口先收到关闭请求和最后收到关闭请求。

- [0043 局部磨砂填充](patches/gpui-pre/0043-limen-frosted-fill.patch) 使用背景的预留字段，维持结构大小和旧序列化格式。仅显式请求的半透明纯色会启用磨砂。同一块圆角区域只采样一次，避免左右边缘重复叠色。
- [0044 保留分区位置](patches/gpui-pre/0044-scroll-item-offset.patch) 为滚动定位增加相对视口的偏移量。设置页在测得上一分区实际高度后，按本帧位置对齐可见标题，再绘制内容。
- [0063 局部背景采样](patches/gpui-pre-windows/0063-limen-local-glass.patch) 让设置底部导航直接悬浮在内容上。DirectX 只复制导航附近的可见区域，裁到窗口内，再通过缩小纹理和加权采样模糊。窗口缩放或不再绘制时释放缓存。硬件不支持时使用不透明底色，其他平台保留普通填充。

在以上快照基础上，后续整合锁定到 [23a319f4](https://github.com/Koimsurai/Arke/tree/23a319f485a7814a2fe2628ea5926080d496d4bb)，保留本地材质和圆角补丁。为避免重号，以下文件按实际应用顺序编号。

- [0045 整页滚动](patches/gpui-pre/0045-wheel-by-page.patch) 在系统滚轮设置为一次一屏时保留一行上下文。
- [0046 Alt 输入](patches/gpui-pre/0046-alt-code-text.patch) 与 [0066 小键盘字符](patches/gpui-pre-windows/0066-alt-code-text.patch) 区分 Alt 数字组合生成的文本和普通按键。
- [0064 等待拖放来源就绪](patches/gpui-pre-windows/0064-drop-may-wait.patch) 允许压缩管理器在松手后才解出文件，避免阻塞界面。
- [0065 输入法焦点](patches/gpui-pre-windows/0065-composition-keeps-its-field.patch) 让输入法组合内容留在原输入框，避免取消组合时误删新输入框的选区。

## 补丁文件

[patches](patches/) 下按包名分目录保存与原始发布包的差异。升级时可以重放补丁，检查时能发现尚未记录的改动。

| 文件 | 作用 |
| --- | --- |
| `NNNN-name.patch` | 一项修改一个补丁，按文件名顺序用 `git apply` 应用。首个 `diff --git` 之前是修改说明，应与下方条目对应 |
| `removed.txt` | 列出本地副本排除的目录和文件，如 `examples`、`tests` 和 `benches`。先排除再应用补丁，以免补丁包含无关删除 |
| `version.txt` | 补丁对应的原始软件包版本 |

项目从升级到 0.3.14 时开始提交成套补丁。早期检出目录缺少相应文件夹时，检查会指出这一点。

[cargo xtask gpui-patches 的实现](../tools/xtask/src/gpui_patches.rs)会下载所需的原始包，向 crates.io 索引核对 SHA-256 后缓存在 `target/gpui-upstream/`。比较时按 LF 统一换行，并忽略 `cargo package` 自动附带的 `Cargo.toml.orig`、`Cargo.lock` 和 `.cargo_vcs_info.json`。

| `cargo xtask gpui-patches` 的子命令 | 结果 |
| --- | --- |
| `check` | 核对副本与原始包加补丁是否一致。不一致时列出文件并返回失败 |
| `export [--per-file]` | 从副本导出差异。已有补丁保留顺序和说明，未归类的变化写入最后的 `NNNN-unsorted.patch`。首次导出或使用 `--per-file` 时按文件拆分 |
| `apply <version> [--force]` | 在 `target/gpui-upstream/work/` 组合指定版本与补丁，逐项报告已应用、三方合并、上游已含或冲突。成功后才替换副本，上一份放在 `target/gpui-upstream/backup/`。默认遇到冲突不替换，`--force` 会把带冲突标记的结果放入工作副本 |

可用 `--crate` 限定包名，例如 `gpui-pre`、`gpui-pre-windows`、`gpui-pre-linux`、`gpui-pre-wgpu`。`--root <dir>` 指向另一个含 `third_party` 的项目根目录。

### 修改一个依赖

1. 编辑本地副本并验证改动。
2. 执行 `cargo xtask gpui-patches export`。新改动通常进入 `NNNN-unsorted.patch`。独立修改应按内容命名，已有功能的补充可并入对应补丁。
3. 更新本页相应条目。执行 `cargo xtask gpui-patches check`，确认没有遗漏。

### 拆分与重组

补丁是普通的 Git 差异文件。移动某个修改块时，要一同保留该文件的 `diff --git`、`index`、`---` 和 `+++` 行，以及文件内各块的先后顺序。

较大的调整可在隔离的临时仓库中进行。用 `target/gpui-upstream/<crate>-<version>/` 中的原始包作为起点，每个补丁形成一个提交，在临时仓库里用 `git add -p` 和 `git rebase -i` 拆分或合并。每个提交可用 `git show --format=%B --full-index --binary <commit> > NNNN-name.patch` 写回对应文件。之后再执行 `export` 重算行号，并用 `check` 验证。

### 升级 GPUI

1. 运行 `cargo xtask gpui-patches apply <新版本>`。有冲突时优先手动更新补丁并重试，检查结果中不能留下冲突标记。
2. 核对工作区清单中 `gpui`、`gpui_platform`、`gpui_windows` 等依赖的精确版本约束，在 Windows 和 Linux 上构建、测试。
3. 执行 `cargo xtask gpui-patches export`，按新版本重新生成补丁。已被上游吸收的差异会消失，不能直接套用的改动可能重新出现在 `NNNN-unsorted.patch`，需要重新归类。
4. 执行 `cargo xtask gpui-patches check`。更新下面各节的版本，并核对已进入上游的条目。

## gpui-pre-linux 0.3.14

[Linux 平台副本](gpui-pre-linux/)源自 Zed，采用 Apache-2.0。`gpui_platform` 通过 `x11` 与 `wayland` 功能使用它。以下文件路径相对于该软件包。

### 菜单弹窗

- **X11 锚定弹窗**　`src/linux/x11/window.rs` 的 `popup_bounds`、`X11WindowState::new`、`origin`、`map_window`、`activate` 和 `src/linux/x11/client.rs` 的 `open_window` 支持 `WindowKind::AnchoredPopup`。原依赖在 X11 上拒绝此类窗口，导致 Arke 每个菜单各用一个弹窗的设计无法工作。现在使用带 `_NET_WM_WINDOW_TYPE_POPUP_MENU` 的直接管理窗口，窗口管理器不负责摆放、装饰或聚焦。位置由父窗口原点、`anchor_rect` 中的 `anchor`、`offset` 和 `gravity` 算出，不加普通窗口的 2 像素偏移。
- **显示和焦点**　应用根据显示器工作区用 `ConfigureWindow` 自行摆放，不应用 `constraint_adjustment` 和 `grab`。以 `show: false` 创建时不立即映射，定位好后才显示。`activate` 只映射，键盘仍留在父窗口。不设置 `XdndAware`，弹窗不接收文件拖放。鼠标输入区由 `crates/ui/src/linux_popup.rs` 通过 XShape 设置。
- **Wayland 按布局定位**　`src/linux/wayland/window.rs` 中的 `PendingPopupState`、`WaylandPopupSurfaceState::new` 和 `show_pending_popup` 允许隐藏弹窗在 `activate_window` 前暂不分配角色。菜单完成排版后，`Window::place_popup` 先传入选项、尺寸和几何区域。已显示的窗口用 `xdg_popup.reposition` 移动。
- **Wayland 几何与关闭顺序**　`window_geometry` 和 `set_window_geometry` 按无阴影的面板定位。锚点相对父窗口几何区域，`bounds` 返回合成器最终位置在父表面中的坐标，供 `crates/ui/src/popup/wayland.rs` 判断菜单方向。`handle_popup_event` 和 `unmap_child_popups` 从最上层开始移除子弹窗的角色，避免子菜单仍显示时先销毁父弹窗导致 Mutter 断开连接。

### 多屏、激活和窗口位置

- **逻辑像素**　`src/linux/wayland/client.rs` 的 `Output::logical`、`Output::logical_bounds`、`output_done` 与 `zxdg_output_v1` 分发，以及 `src/linux/wayland/window.rs` 的 `display`，改用 xdg-output 的位置和尺寸，避免 125% 或 150% 缩放时各入口使用不同整数比例。部分 Mutter 环境关闭分数缩放后，即使比例为 200% 也可能报告设备尺寸。若比例大于 1 且逻辑尺寸与原模式相等，按设备像素处理。
- **Wayland 激活**　常驻进程可接收后续启动传来的 `XDG_ACTIVATION_TOKEN`。`src/linux/platform.rs`、`display_connection.rs` 和 `wayland/client.rs` 中的 `set_activation_token`、`WaylandClientStatePtr::take_activation_token` 保存并消费它。下一个顶层窗口或 `wayland/window.rs` 的 `activate` 使用该值请求焦点，避免没有近期输入的自行申请被合成器拒绝。
- **X11 应用标识**　`X11WindowState::new` 创建窗口时便按 `WindowParams::app_id` 设置 `WM_CLASS`，桌面菜单和任务栏可从首个窗口开始匹配应用。
- **X11 恢复位置**　`WM_NORMAL_HINTS` 通过 `PPosition` 表示位置由程序指定，恢复会话时保留保存的位置。原先统一右移 2 像素的规避措施只在屏幕角落需要时应用，避免每次重开都向右偏移。
- **X11 激活**　`src/linux/x11/client.rs` 的 `set_activation_token` 和 `take_activation_token` 保存后续请求携带的 `DESKTOP_STARTUP_ID`。`src/linux/x11/window.rs` 的 `activate` 使用其时间和 `_NET_WM_USER_TIME`，通过 `_NET_ACTIVE_WINDOW` 向窗口管理器请求激活，降低只抬高窗口但没得到焦点的情况。

### 输入法、文件拖放与显示兼容

- **输入法**　X11 的 `xim_handler.rs`、`client.rs` 和 `window.rs` 中的 `sync_xim` 让输入上下文随文本框取得焦点。离开输入框后舍弃组合文字，排版完成后再让候选窗跟随光标。Wayland 的 `client.rs` 和 `window.rs` 按 text-input-v3 协议等到 `done`，依次应用预编辑、提交及 `delete_surrounding_text`，保留组合光标，下一帧同步光标区域。
- **向外拖动文件**　`src/linux/file_drag.rs` 和 Wayland 的 `start_file_drag_out` 用按下事件的序号创建 `wl_data_source`，提供 `text/uri-list`、文本及复制或移动动作。X11 的 `src/linux/x11/drag_out.rs` 作为 XDND 拖动源，管理指针与键盘抓取、`XdndProxy`、超时、`XdndActionList` 和 Esc 取消。接收侧完整读取 `XDND_DATA`，修复 4 KiB 截断。
- **软件渲染时的黑窗**　`src/linux/x11/window.rs` 的 `argb_window_stays_black` 检测旧版 Mesa、CPU Vulkan 和缺少 DRI3 的组合。Mesa 24.0.2 之前，lavapipe 可能用深度 24 的 PutImage 向 32 位 ARGB 窗口提交，整窗保持黑色。必要时先以 1 × 1 探测窗口创建适配器，仅在命中该情形时采用屏幕原生视觉格式并交由窗口管理器绘制边框。
- **没有 XIM 服务**　`src/linux/x11/client.rs` 的 `take_xim` 在没有 IBus、Fcitx 或输入法服务已退出时直接跳过，避免每次点击和焦点切换都产生错误日志。

## gpui-pre-wgpu 0.3.14

[渲染器副本](gpui-pre-wgpu/)源自 Zed，采用 Apache-2.0，为 Linux 的 GPUI 窗口绘制图形。

- **共享渲染管线**　`src/wgpu_renderer.rs` 的 `SharedPipelines`、`WgpuRendererCore::new`、`rebuild_pipelines` 与 `src/wgpu_context.rs` 的 `WgpuContext::pipelines` 让同一设备共享绑定组布局，按表面格式、透明度模式和着色器变体缓存管线。设备恢复时使用新上下文。原实现每窗都要重新编译着色器，部分 X11 透明窗口还要重复两次。原作者在 AMD 780M 的样例里记录到菜单显示耗时由约 80 至 95 毫秒降到约 32 毫秒。
- **共享视频帧**　`prepare_surfaces`、`SurfaceTextures`、`ycbcr_to_rgb` 和 `Surfaces` 批次绘制 `SharedFrames`。NV12 帧分别写入 R8 亮度和 RG8 色度纹理，仅在序号变化时更新。`src/shaders.wgsl` 的 `SurfaceParams::ycbcr_to_rgb` 根据帧的 BT.601、BT.709 或 BT.2020 及全范围、有限范围信息选择矩阵。
- **可变字体**　`src/cosmic_text_system.rs` 的 `at_weight`、`weight_axis`、`LoadedFont::weight` 和 `render_glyph_image` 按请求设置 `wght` 轴，将可用字重缓存为单独字体。cosmic-text 排版和 swash 绘制使用同一字重，避免 Ubuntu Sans、Cantarell 等可变字体的粗体显示成常规体。

## gpui-pre-windows 0.3.14

[Windows 平台副本](gpui-pre-windows/)源自 Zed，采用 Apache-2.0。本节中的问题编号指原项目记录。文件路径以该包为起点。

### 字体、图像与渲染资源

- **图像格式**　`Cargo.toml` 为 `image` 只启用 `bmp`、`gif`、`jpeg`、`png`、`rayon`、`tiff` 和 `webp`，与下面的 GPUI 核心一致。
- **从右向左排字**　`src/direct_write.rs` 的 `DrawGlyphRun`、`StringIndexConverter` 和 `glyph_utf16_start_indices` 采用 [Zed 合并请求 67281](https://github.com/zed-industries/zed/pull/67281) 的处理。DirectWrite 已完成重排与字形塑造，必须保留 `bidiLevel` 和 `baselineOriginX`。阿拉伯语、希伯来语和波斯语的字形从基线原点向左排，再按视觉位置从左到右整理，宽度排除字形偏移。非 ASCII 文字使用转换表处理递减的 UTF-16 簇索引与 UTF-8 字节位置。
- **制表符及验证**　从 0.3.14 开始，制表符的不可见字形按命中测试的 `metrics.left` 定位，用最右侧边缘作宽度。相关测试包括 `test_cluster_map`、`test_cluster_map_handles_rtl_clusters`、`test_string_index_converter_handles_descending_utf16_indices`、使用 Segoe UI 的 `rtl_runs_are_laid_out_in_visual_order`。希伯来语样例移出 `tabs_preserve_native_advances_and_cursor`。还需配合核心的 `LineLayout::split_at` 和 `wrapped_rtl_names_fill_their_lines_and_end_with_the_ellipsis`。见问题 277。
- **拖动阈值**　`src/platform.rs` 的 `Platform::drag_threshold` 从 `SM_CXDRAG`、`SM_CYDRAG` 读取按 96 DPI 换算的逻辑像素。典型值为 4，避免 GPUI 旧值 2 导致拖动过于灵敏。
- **按需分配深度缓冲**　`src/directx_renderer.rs` 的 `DirectXResources::depth_stencil_texture`、`ensure_depth_buffer`、`is_opaque_rectangle`、`render` 和 `pre_draw` 只在出现完全不透明、实色、直角、无边框的矩形时分配 `D32_FLOAT` 缓冲。窗口改尺寸或下一帧不再需要时释放。这些矩形从前往后写入深度，其余绘制可跳过被遮住的像素。没有此类矩形时不绑定深度缓冲，省去相应步骤。`opaque_rectangles_match_the_shader` 检查 Rust 与着色器判断一致，`RUST_LOG=gpui_windows=debug` 可查看分配和释放记录。
- **显存估算**　交换链三个缓冲每像素合计 12 字节。0.3.11 的路径中间纹理另占 20 字节，包含一张四倍多重采样纹理。0.3.14 已改用分块路径渲染，旧补丁对应部分不再需要。深度缓冲每像素另占 4 字节，所以按需分配后为 12 或 16 字节。在 2880 × 1800 的窗口上差约 21 MB，集成显卡可能把它计入进程的私有内存。见问题 95。

### 空闲状态与触控板

- **垂直同步**　`src/frame_gate.rs`、`src/platform.rs` 的 `begin_vsync_thread`、`src/window.rs` 的 `frame_waker`、`schedule_frame`、`draw` 和 `src/events.rs` 的 `draw_window`、`report_visibility` 共同控制唤醒。原依赖的 `VSyncProvider` 每次刷新都让窗口失效，最小化或只剩托盘时也会唤醒。在原作者 164 Hz 的测试里每秒约有 1,300 次上下文切换。
- **休眠和恢复**　某个同步周期内没有提交也没有请求新帧，窗口就转为空闲。刚提交后再保留一个周期处理延后工作。同步线程跳过空闲、隐藏、最小化窗口。没有活动窗口时等待事件，停止反复调用 `DwmFlush`。新帧请求、恢复显示、延迟重绘和改尺寸失败都会唤醒。设备丢失时，`ID3D11Device4::RegisterDeviceRemovedEvent` 也会唤醒线程。
- **降低无关日志量**　`src/window.rs` 的 `calculate_window_bounds` 与 `mouse_position` 只在窗口仍有效时记录 `GetWindowPlacement` 和 `ScreenToClient` 的失败，锁屏时 `GetCursorPos` 的失败改记调试信息。`src/util.rs` 的 `configure_dwm_dark_mode`、`dark_mode_attribute`、`windows_build_number` 选择与 Windows 构建号匹配的深色边框属性。18985 起用 20，较早支持的 Windows 10 用 19，1809 以前跳过。测试为 `dark_mode_attribute_follows_the_build`，见问题 909。
- **触控板唤醒**　`handle_dm_pointer_hit_test`、`draw_window` 和 `src/direct_manipulation.rs` 的 `interacting` 在触控开始时唤醒窗口，并在 `RUNNING` 和 `INERTIA` 状态持续读取 Direct Manipulation 更新。此前未点击的空闲窗口只能响应一次双指滚动。见问题 258。
- **捏合缩放**　`handle_mouse_wheel_msg` 同时检查消息里的 `MK_CONTROL` 和线程按键状态，使模拟滚轮的捏合手势进入缩放逻辑。Direct Manipulation 提供的 `PinchEvent` 仍由应用处理。见问题 825。

### 窗口创建、移动和销毁

- **拖动窗口边缘**　`src/events.rs` 收到 `WM_SIZE` 时只记录最新尺寸。`src/window.rs` 的 `draw` 在每帧绘制前通过 `src/directx_renderer.rs` 的 `apply_pending_resize` 调整一次交换链，失败时在此处处理设备失效。调整窗口大小的计时器继续执行任务，已有垂直同步驱动的窗口不再重复绘制。见问题 1340。
- **记住最大化状态**　`src/window.rs` 的 `comes_back_maximized` 让应用在保存最小化窗口的位置时，仍能分辨还原后应为最大化还是普通窗口。
- **拖动搜索框移动窗口**　`PlatformWindow::start_window_move` 在 `ReleaseCapture` 后发送带 `SC_MOVE | HTCAPTION` 的 `WM_SYSCOMMAND`，由系统接管移动循环，避免先被搜索框消费鼠标按下。
- **直接最大化**　`WindowsWindow::new` 配合 `WindowParams::maximized`，让按 `WindowBounds::Maximized` 打开的前台窗口在首次定位时使用 `SW_SHOWMAXIMIZED`，仍保留还原位置。避免先显示还原尺寸再异步最大化的闪烁。见问题 244。
- **关闭后清理**　`impl Drop for WindowsWindow` 先用 `IsWindow` 判断系统是否已销毁窗口，跳过重复隐藏、撤销拖放目标和销毁操作。`handle_destroy_msg` 在 `WM_DESTROY` 时便撤销拖放目标，让 OLE 在窗口仍存在时释放包括渲染器在内的引用。原作者在 ARM64 设备连续关闭 15 个窗口后记录到进程内存从 569 MB 降到 118 MB，残留显存从 1.45 GB 降到零。见问题 986、658。

### 接收其他程序拖来的文件

- **松手时重新查询**　`src/window.rs` 的 `WindowsDragDropHandler::Drop` 在放下时再次向来源查询实际文件。7-Zip 和 NanaZip 等工具在拖动期间可能只给占位路径，松手后才解压临时文件。路径变化时先按新路径重新通知进入，再处理放下。见问题 168。
- **虚拟文件**　`src/virtual_drop.rs` 和窗口的 `dropped_paths`、`DragEnter`、`Drop` 支持 `FileGroupDescriptorW` 或 ANSI 的 `FileGroupDescriptor` 配合 `FileContents`，适用于邮件附件、浏览器图片、压缩目录和手机。传入 `VIRTUAL_DROP_ROOT` 标记后，应用在事件分发期间通过 `take_dropped_data_object` 和 `platform/windows/virtual_drop.rs` 读取内容。同时提供两种格式时优先 `CF_HDROP`。不支持的格式会记入诊断。见问题 206。
- **交给系统拖放目标**　某些压缩工具提供空的 `CF_HDROP` 列表，实际解压由系统拖放处理器完成。使用 `SHELL_DROP_ROOT` 标记，通过 `platform/windows/shell_drop.rs` 把数据对象交给目标目录的系统处理器。见问题 553。
- **修饰键和光标**　`src/drop_effect.rs` 与 `WindowsDragDropHandler` 的 `report_keys`、`DragEnter`、`DragOver`、`DragLeave`、`Drop` 传递 OLE 按键状态。先发送 `ModifiersChanged`，再发送 `FileDropEvent`，让 `Window::modifiers` 保持准确。应用在移动期间通过 `set_drop_effect` 报告操作，`drop_allows` 提供来源允许的动作。不支持时依次选择可用的复制、移动、链接，未指定则沿用复制。最终向来源报告复制，由 Arke 自己完成移动，避免来源重复删除。见问题 609。
- **右键拖放**　`note_button` 和 `dragged_with_right_button` 记录移动时的 `MK_RBUTTON`，一直保留到拖放结束。放下时按键已经释放，此信息用于弹出复制或移动菜单。见问题 667。
- **延迟提供数据**　若 `QueryGetData` 表示有 `CF_HDROP`，但悬停时 `GetData` 返回 `DV_E_FORMATETC`，`listed_paths` 按调试级别记录。部分程序只在真正放下时交出数据。见问题 482。

### 鼠标焦点、弹窗和消息

- **延迟激活窗口**　`WM_MOUSEACTIVATE`、`mouse_activate_answer`、`handle_mouse_activate_msg`、`handle_mouse_down_msg`、`handle_mouse_up_msg` 和 `activate_on_release` 让非活动窗口客户区的首次左键按下返回 `MA_NOACTIVATE`，同时标记 `first_mouse`。若在其上松手再激活。这样从后面的文件窗口拖向前面的目标时不会把目标遮住。标题栏、边框和其他按钮仍立即激活。
- **锚定弹窗**　`WindowKind::AnchoredPopup` 在 `WindowsWindow::new`、`popup_rect`、`activate`、`open_window` 与命中测试中建立由 `PopupOptions::parent` 拥有的 `WS_POPUP`。`WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` 使它保持在父窗之上，不抢焦点，也不进入任务栏或 Alt+Tab。根据 `anchor_rect`、`anchor`、`offset`、`gravity` 与 `window_bounds` 在目标屏幕的 DPI 下确定初始位置。应用按工作区用 `SetWindowPos` 最终定位，不额外处理 `constraint_adjustment` 和 `grab`。
- **菜单命中区域**　弹窗只显示而不激活。`WM_MOUSEACTIVATE` 返回 `MA_NOACTIVATE`。`set_popup_mouse_passthrough` 让淡出的窗口返回 `HTTRANSPARENT`。`set_popup_hit_area` 把阴影留白排除在可点击区域之外。弹窗不接收文件拖放。见问题 600。
- **鼠标捕获被转移**　`handle_capture_changed_msg`、`button_bit`、鼠标按下、抬起、移动处理器和 `pressed_buttons` 跟踪按键。捕获中途被其他程序取得时，在窗口外远处为仍按下的按钮发送 `click_count` 为零的 `MouseUp`，表示取消。否则双击打开文件后，下一次移动可能误触发拖放。同线程菜单、OLE 拖放和移动循环之间的转移不触发此逻辑。`crates/app/src/press_guard.rs` 也会在发现按键已释放时取消。
- **窗口类和接口**　`src/window.rs` 的 `WINDOW_CLASS_NAME`、`POPUP_CLASS_NAME`、`window_class_for`、`register_window_class` 区分 `LimenWindow` 和 `LimenWindow.Popup`，不再把全部窗口都登记为 `Zed::Window`。`set_copydata_handler`、`answer_copydata`、`window_procedure` 与 `src/gpui_windows.rs` 的导出支持处理带 `COPYDATA_ID` 的 `WM_COPYDATA`。普通会话在读取窗口状态前用快照回答，借助 `SendMessageTimeoutW` 返回相同标记和回复，避免访问正在借用的 GPUI。其他标记按默认方式处理。个人版管理员会话不注册此接口，详见[集成说明](../docs/integration.md)。见问题 193。
- **销毁通知**　`set_destroy_handler` 和 `window_procedure` 在 GPUI 处理 `WM_DESTROY` 前传出 HWND，不访问窗口状态。Arke 通过 `crates/platform/src/windows/app_id.rs` 及时移除窗口的 AppUserModel 属性。见问题 589。
- **字体名称回退**　`src/direct_write.rs` 的 `get_name` 在字体缺少界面语言及 en-us 名称时使用第一个名称，避免仅含繁体中文名称的字体在简体环境被遗漏。见问题 343。
- **避免输入重入**　`begin_modal_drag`、`DispatchingInput`、`on_input` 与 `handle_hit_test_msg` 避免在输入回调或 Windows 模态拖动循环期间，通过 `WM_NCHITTEST` 再次借用应用状态。`crates/app/src/platform/windows/fileops.rs` 的 `drag_out` 持有拖动保护对象，`on_input` 的回调包装维护计数。见问题 338、343。

### 系统消息和无障碍

- **界面停顿诊断**　`src/ui_activity.rs` 记录当前窗口消息、按键转换、前台任务或 OLE 拖放回调。其他线程可通过 `ui_activity` 查看状态，用 `message_name` 解析消息。Arke 的 `crates/app/src/ui_stall.rs` 记录耗时超过半秒的工作。
- **嵌套消息循环**　`src/dispatcher.rs` 的 `run_tasks_in_nested_loop` 在拖放等操作进入内部循环前重新投递唤醒消息，使其他前台任务仍能执行。拖放远程文件时，下载进度和取消按钮依赖它。见问题 1433。
- **边框命中测试**　`src/events.rs` 中的 `handle_hit_test_msg`、`in_client_area` 把左右及下方缩放边框、系统标题栏等非客户区交给 `DefWindowProc`。客户区内的顶部缩放带仍自行处理。核心提供 `PlatformWindow::on_hit_test_window_control_at` 后，按系统正在询问的坐标判断最大化按钮和标题栏，避免指针移得太快时仍按前一帧位置返回 `HTCLIENT`，影响 Windows 11 的贴靠布局。旧接口保留以兼容其他平台。
- **调整窗口大小**　`handle_nc_mouse_down_msg`、`is_resize_border` 和 `handle_set_cursor` 在缩放边缘收到左键按下时直接交给系统。这样应用的监听器不会抢走调整大小的操作，GPUI 也不会一直等待被系统循环接收的松手事件。参考 [Zed 的相关修改](https://github.com/zed-industries/zed/pull/67410)及问题 658。
- **粘贴**　`handle_paste_msg` 和 `paste_keystroke` 将 `WM_PASTE` 转换为自带 Ctrl 状态的 Ctrl+V，让文本框粘贴文字、文件列表粘贴文件。默认窗口没有原生编辑控件时，直接交给系统可能忽略剪贴板管理器发来的消息。
- **前进和后退**　`handle_appcommand_msg` 把鼠标或手势程序发送的 `WM_APPCOMMAND` 中的 `APPCOMMAND_BROWSER_BACKWARD` 和 `APPCOMMAND_BROWSER_FORWARD` 转为 `back` 和 `forward`。键盘本身已有按键事件，避免重复派发。见问题 472。
- **鼠标离开**　`handle_mouse_leave_msg` 在收到 `WM_MOUSELEAVE` 时，用最后指针位置发送 `PlatformInput::MouseExited`，及时清除悬停和浮窗。见问题 841。
- **主题与退出**　`handle_system_theme_changed` 每次收到 `ImmersiveColorSet` 都通知外观变化，使强调色变化也能被识别。旧 Windows 的深色边框属性及关闭后的指针换算按照前述兼容方式处理。`src/dispatcher.rs` 的 `dispatch_on_main_thread` 在退出过程中平台窗口已销毁时跳过无效句柄错误。见问题 958、909、934。
- **图集采样**　`src/shaders.hlsl` 的 `polychrome_sprite_vertex`、`polychrome_sprite_fragment` 把采样限制在自身图块中。放大图片时，右边缘和下边缘不再混入相邻图块的细线。
- **无障碍焦点初值**　`src/window.rs` 的 `a11y_init` 依据 `GetActiveWindow` 设置焦点，与 `WM_ACTIVATE` 一致。首次激活消息可能早于适配器创建，窗口也可能暂时还不是前台窗口。原逻辑会使 NVDA 在主窗口和设置中读不到焦点。见问题 322。
- **精简系统兼容**　系统目录中无法加载 `uiautomationcore.dll` 时不创建适配器，相应的无障碍功能不可用，其他路径继续运行。`src/destination_list.rs` 的 `create_destination_list` 自行计数 UTF-16 单元，减少对 `icuuc.dll` 中 `u_strlen` 的依赖。见问题 462。
- **窗口显示时机**　`WindowsWindow::new` 将位置暂存于 `pending_show`。`a11y_init` 完成后通过 `show_pending` 和 `SetWindowPlacement` 显示窗口。未创建适配器时由 `show_deferred` 补上显示。这样屏幕阅读器首次看到窗口便能识别 UI 自动化支持。弹窗仍按原方式显示。`a11y_tree_update` 和 `handle_activate_msg` 通过 `told_focused` 记录上次已通知的焦点，借用冲突期间错过的通知可在下一次更新时补发。

### Windows 10 顶边框

这组补丁来自 [Zed 合并请求 63821](https://github.com/zed-industries/zed/pull/63821)，修改块标记为 `zed#63821`。隐藏系统标题栏后，Windows 10（内部版本低于 22000）可能不再绘制顶边。调整后将 DWM 边框向客户区延伸 1 像素，由渲染器清空这一行，使 DWM 绘制活动状态。非活动时，用一个预乘颜色为 `[43, 43, 43, 128]` 的 DirectComposition 像素横向拉伸为边框。明暗主题都申请深色框，避免出现白边。

- `src/util.rs` 的 `is_windows_10`、`top_border_color` 和 `configure_dwm_dark_mode` 判断系统与边框样式。
- `src/events.rs` 的 `top_border_height`、`needs_win10_top_border`、`update_top_border`、`update_frame_margins` 以及创建、尺寸、激活和主题消息处理器更新边界。
- `src/directx_renderer.rs` 的 `DirectComposition`、`TopBorderVisual`、`draw`、`draw_top_border`、`set_top_border_visible`、`resize` 与窗口的 `WindowsWindowState::active`、`WindowsWindow::new` 和 `draw` 同步渲染。

无边框且不激活的锚定弹窗不参与。Windows 11 只保留承载场景的根视觉对象。组合目标继续使用 0.3.14 的 `CreateTargetForHwnd(hwnd, false)`，其顺序主要影响子窗口，边框和场景仍位于同一棵树。升级 GPUI 时检查依赖是否已经纳入相应修改。见问题 420。

### DirectX 初始化与缓存

- **后台预建设备**　`src/directx_devices.rs` 的 `PendingDevices` 与 `src/platform.rs` 的 `new`、`pending_devices`、`attach_pending`、`connect_initially`、`finish_attach`、`attach_gpu`、`detach_gpu`、`is_windowed`、`run` 和 `open_window` 配合。原作者测得冷启动约 370 毫秒，其中设备与着色器约占 220 毫秒。现在 `WindowsPlatform::new` 在可能显示窗口时启动 `DirectXDevices` 线程，沿用原适配器顺序和标志。建立设备后交给主线程，继续在持有缓存时构建着色器。
- **首次窗口等待**　`run` 不再阻塞启动回调。第一次 `open_window` 或未开窗时的回调末尾接收设备并完成垂直同步等初始化。工作能与 DirectWrite、平台窗口和启动回调并行。0.3.14 的彩色字形在 CPU 合成，DirectWrite 不再保留 GPU 状态。最终无窗口时丢弃未用设备，线程无法启动或异常退出时回到界面线程创建。初始化错误推迟到首次需要设备时报告，设备丢失恢复逻辑不变。日志分别记录准备时间和界面等待时间。
- **同一设备共享着色器**　`src/directx_renderer.rs` 的 `PipelineShader`、`PipelineShaders`、`ShaderCache`、`PipelineState::new`、`OpaqueQuadPipeline::new`、`DirectXRenderPipelines::new`、`DirectXRenderer::new` 和 `handle_device_lost_impl` 使用 `DirectXDevices::shaders`。阴影、四边形、不透明四边形、路径图块、下划线与三类精灵共 8 条管线的 16 个着色器，以及混合和深度模板状态，按设备建立一次。各窗口分别保留实例、路径曲线和绘制缓冲。设备重建后由首个恢复窗口填充新缓存。`RUST_LOG=gpui_windows=debug` 记录各窗口渲染器的创建耗时。
- **最后一个窗口关闭后释放显存**　`src/platform.rs` 的 `schedule_idle_gpu_release`、`release_idle_gpu`、`IDLE_GPU_TIMER_ID`、`IDLE_GPU_DELAY_MS`、`WindowsPlatformState::idle_gpu_release`、`WM_TIMER`、`handle_gpui_events` 和 `open_window` 管理计时。由最后一次关闭起算 2 秒，若中途开窗则取消。否则 `DirectXDevices::release_idle_memory` 调用 `ClearState`、`Flush` 和 `IDXGIDevice3::Trim`，释放交换链、图集、实例及驱动暂存的资源。保留设备、着色器和同步线程，避免下次开窗重新付出约 0.2 至 0.6 秒的建置时间。新窗口会自行绑定所需状态。日志关键字为 `GPU memory released`，测试为 `releasing_idle_memory_keeps_the_device`。见问题 658。

### 文字、触屏和视频

- **字形与字体匹配**　`src/direct_write.rs` 的 `picked_faces` 保留 DirectWrite 选用的字体对象，避免释放后复用地址造成字符错乱。由 `font_drawing` 和 `same_font_file` 核对同名字体是否来自同一个文件。
- **测试属性**　`src/directx_renderer.rs` 和 `src/util.rs` 的测试显式引入标准 `test` 属性，避免与 `gpui::test` 冲突。
- **排版语言**　`src/direct_write.rs` 的 `DirectWriteState::layout_locale`、`set_locale`、`layout_line_without_separators` 和 `DirectWriteTextSystem::new` 使字体回退使用 `PlatformTextSystem::set_locale` 指定的界面语言。同一个汉字在不同语言下可使用对应字形。传入 `None` 恢复 `GetUserDefaultLocaleName`。系统名称去掉尾部空字符，字体名称仍按用户语言读取，缓存不依赖排版语言。
- **触摸输入**　`src/touch.rs`、`src/events.rs` 的 `handle_pointer_msg`、`handle_pointer_capture_changed_msg`、`touch_event`、`WM_POINTER*` 分支和 `WindowsWindowState::touches` 将 `PT_TOUCH` 接触转换为 `PlatformInput::Touch`。由 GPUI 将轻点、拖动、惯性滚动和长按转换为操作，`ScrollSource::Touch` 标记滚动来源，应用在 `crates/app/src/touch_hold.rs` 接受长按。处理后不再把同一次触摸交给系统合成鼠标拖动。触控笔、触控板、鼠标和标题栏等 `WM_NCPOINTER*` 消息不变。见问题 378。
- **触点生存期**　Windows 会复用指针编号，因此每次接触分配新 `TouchId`，忽略未移动的重复事件。无法接收新输入期间开始的接触交给默认窗口过程。已分发而在这期间结束的接触，会在下一个触摸事件前报告取消，避免单指识别器持续等待。锚定弹窗收到 `WM_POINTERACTIVATE` 时继续保持不激活。
- **共享纹理**　`draw_surfaces`、`SharedTextures`、`SharedRing`、`SharedFrame`、`open_shared_ring`、`SHARED_TEXTURE_WAIT_MS`、`surface_sprites` 以及 `begin_frame`、`end_frame` 支持 `SurfaceSource::SharedTexture`。第一次绘制时通过 `ID3D11Device1::OpenSharedResource1` 打开环形纹理的资源视图和带键互斥量。下一帧不用时释放，设备丢失时全部清掉。颜色精灵着色器使用独立实例缓冲和边缘钳制采样器绘制整张纹理。
- **视频同步**　绘制期间使用键 0，等待生产者超过 8 毫秒则跳过该帧。`AcquireSync` 把超时报告为成功类返回码，需要比较具体结果。提交时才读 `SharedTexture::current_index`，新帧只需 `Window::request_present`。`src/directx_devices.rs` 的 `ADAPTER_LUID` 和 `adapter_luid` 通过 `src/gpui_windows.rs` 导出，保证快速预览视频宿主和窗口使用同一适配器。见问题 37。
- **退出全屏**　`toggle_fullscreen` 和 `WindowsWindowState::fullscreen_placement` 用 `GetWindowPlacement` 保存最大化状态及还原矩形。退出全屏时恢复样式和位置后，再用 `SetWindowPlacement` 写回完整放置状态。见问题 37。
- **窗口材质（0062）**　从 Windows 11 内部版本 22621 起，`set_background_appearance` 分别为 Mica、Mica Alt 和亚克力请求系统背景 2、4、3。离开系统材质时先写入 `DWMSBT_NONE`，避免切到纯色后残留上次的背景。软件显卡、远程会话和 Hyper-V 基本会话使用同一套不透明备用底色。通过系统产品名识别来宾，主机开启 Hyper-V 不触发此判断。
- **窗口圆角（0062）**　普通窗口和对话框优先请求 Windows 原生圆角。系统不提供圆角或处于上述兼容环境时，自绘标题栏窗口使用随 DPI 缩放的圆角区域。客户区延伸到边缘，由现有的八方向命中检测处理缩放。最大化、全屏和系统贴靠时撤去裁剪，桌面和菜单弹窗不参与。见 [Windows 圆角说明](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-rounded-corners)。

## accesskit_windows 0.34.0

[AccessKit 的 Windows 适配器](accesskit_windows/)采用 MIT 或 Apache-2.0，由 `gpui-pre-windows` 使用。本地副本未包含依赖自带的 `CHANGELOG.md`。

`src/node.rs` 的 `properties!` 列表中加入 `NodeWrapper::accelerator_key` 和 `access_key`。节点的 `keyboard_shortcut` 与 `access_key` 分别映射为 UI 自动化的 `AcceleratorKey` 和 `AccessKey`，使屏幕阅读器可获得菜单快捷键及访问键，如 Alt+Enter 与 R。见问题 795。此包不由 `cargo xtask gpui-patches` 管理，维护时应与 crates.io 同版本原包手动比较。

## xim-ctext 0.3.0

[COMPOUND_TEXT 解码器](xim-ctext/)采用 MIT 许可，是 X11 输入法客户端 zed-xim 的依赖。`src/lib.rs` 中的 `compound_text_to_utf8` 增强了对混合编码的兼容。

- 默认识别 ASCII 和 ISO 8859-1，支持 ISO 8859 的 96 字符集合、两侧的 GB 2312、JIS X 0208、KS C 5601、UTF-8 片段、`big5-0` 等具名扩展片段及方向序列。无法识别的内容替换为 U+FFFD。没有转义的普通 UTF-8 仍按 UTF-8 处理。
- 原实现只能读单一 UTF-8 或 JIS X 0208 片段。Xlib 在不同地区会把中文写成扩展片段或 GB 2312，拉丁字母也可能直接用单字节。旧版 zed-xim 遇到解析错误会终止程序，因此本地补丁加入了基于 Xlib 实际输出的回归样例。
- 上游基线追踪的改进包括 xim-ctext 0.5 对 ISO 2022 字符集的处理、[扩展片段支持](https://github.com/Riey/xim-rs/pull/64)和[输入法错误传递](https://github.com/zed-industries/xim-rs/pull/4)。升级时核实 zed-xim 是否已同时包含这两方面的修复。该包也需与 crates.io 同版本原包手动比较。

## nucleo-matcher 0.3.1

本地保留 [nucleo-matcher 源码](nucleo-matcher/) 和 [MPL-2.0 许可](nucleo-matcher/LICENSE)。修正了 `src/exact.rs` 的 `substring_match_non_ascii` 漏掉最后一个匹配位置的问题。例如，现在能用 `.png` 找到 `4_🌷_x.png`。待上游发布包含此修复的版本后可移除此副本。见上游问题 1648。

## gpui-pre 0.3.14

[GPUI 核心副本](gpui-pre/)来自 Zed，采用 Apache-2.0。以下为本地保留的差异。

### 文本方向、换行和字体

- **截断文件名**　`src/text_system/line_wrapper.rs` 的 `trim_before_affix` 会保留仅剩的标点，避免以连字符开头的名称被截成单独的省略号。见上游问题 1345。

- **按字节位置拆分**　`src/text_system/line_layout.rs` 的 `LineLayout::split_at` 与 `line.rs` 的测试配合 Windows 的从右向左字形排列。视觉顺序中的字节索引可能递减，逐个检查字形索引可以避免拆分时溢出。源自 [Zed 67281](https://github.com/zed-industries/zed/pull/67281)。见问题 277。
- **双向文字换行**　`LineLayout::is_visually_reordered`、`wrap_reordered` 和 `LineLayoutCache::layout_wrapped_line` 参考 [Zed 67197](https://github.com/zed-industries/zed/pull/67197)。按视觉顺序从左边量换行点，可能让阿拉伯语等文件名的结尾跑到第一行。修改后按阅读顺序与字形前进量选择断点，单行内保留原视觉次序，再首尾连接交给 `paint_line`，无需重新塑造字形。从左向右文字继续原流程。
- **换行边界**　可以放下一整行时先返回，避免无意义的检测。计算换行宽度时扣除行尾空白，以免居中后溢出一格。与 [Zed 67098](https://github.com/zed-industries/zed/pull/67098) 的方案不同，这组修改只处理发生视觉重排的文字，没有改变 `index_for_position`、`position_for_index` 对换行行的命中测试。
- **省略号位置**　`src/text_system/line_wrapper.rs` 的 `directional_affix` 供 `truncate_line`、`truncate_wrapped_line` 使用。截断从右向左文字时，如果保留侧相邻字母也是该方向，且被截内容相邻处没有从左向右字母，会在截断标记外侧放零宽方向标记 U+200F。这样长名称的省略号落在阅读末端。`letter_is_right_to_left` 按 Unicode 区段近似判断 R 和 AL 类。测试有 `the_affix_takes_the_direction_of_the_text_it_cuts` 和 Windows 的 `wrapped_rtl_names_fill_their_lines_and_end_with_the_ellipsis`。见问题 277。
- **界面语言与字形**　`src/platform.rs` 的 `PlatformTextSystem::set_locale` 默认返回 `false`。`src/text_system.rs` 的 `TextSystem::set_locale` 允许应用设置排版语言，以选择简繁中文、日文和韩文等语言的字形。切换后清除行布局和换行器的字宽缓存，提升字体代次，保留对象池的键。应用在 `crates/app/src/lib.rs` 的 `apply_language` 里传入 `win::text_locale`。

### 图像、视频和背景

- **格式裁剪**　`Cargo.toml` 给 `image` 启用 `bmp`、`gif`、`jpeg`、`png`、`rayon`、`tiff` 和 `webp`。未直接使用的 `dds`、`exr`、`ff`、`hdr`、`pnm`、`qoi`、`tga` 解码功能不在此处启用。`ico` 由工作区另行启用。枚举中的 `Pnm`、`Ico` 等值仍存在，缺少解码器时返回错误。锁文件涵盖各平台，macOS 依赖仍可能带入 `exr` 和 `qoi`。
- **Windows 共享视频纹理**　`src/elements/surface.rs` 的 `SurfaceSource::SharedTexture`、`SharedTexture` 和 `surface`，以及 `src/scene.rs` 的 `PaintSurface::texture` 和 `src/window.rs` 的 `Window::paint_shared_texture`，绘制另一进程通过 NT 句柄共享的 Direct3D 11 环形纹理。使用 BGRA 像素、带键互斥量和类似图片的适配规则，`ObjectFit::Contain` 保持比例。纹理环有独立编号，避免句柄值复用导致误用旧资源。
- **重新提交画面**　`SharedTexture::current` 在显示场景时读取。`Window::request_present` 设置 `needs_present` 并唤醒平台帧源，下一帧可以直接重新提交最近场景，无须为视频重新渲染所有视图。Windows 实现在 `gpui-pre-windows`。见问题 37。
- **Linux 与 FreeBSD 视频帧**　`SurfaceSource::SharedFrames`、`SharedFrames`、`FrameSource`、`Nv12Frame`、`YCbCrMatrix`、`PaintSurface::frames` 及 `Window::paint_shared_frames` 支持另一进程共享的 NV12 帧环。渲染器绘制时用 `FrameSource::read` 读取，按序号判断新帧，使用 `Window::request_present` 更新，实际绘制由 `gpui-pre-wgpu` 完成。该路径不改变 Windows 和 macOS 的视频实现。
- **隐藏指针**　`src/app.rs` 的 `App::hide_cursor_until_mouse_moves` 暴露平台原有的隐藏能力，快速预览全屏播放视频时指针可随控件隐藏。见问题 37。
- **亚克力背景**　`WindowBackgroundAppearance::AcrylicBackdrop` 补充 Windows 11 已有的 `MicaBackdrop` 和 `MicaAltBackdrop`，由 Windows 平台应用。其他平台只对 `Blurred` 做特殊处理。

### 控件输入与无障碍

- **拖动启动距离**　`Platform::drag_threshold`、`App::drag_threshold` 和 `src/elements/div.rs` 在判断 `on_drag` 时采用以按下位置为中心的横纵阈值矩形。Windows 读取 `SM_CXDRAG` 与 `SM_CYDRAG`，其他平台各轴默认 2 像素。应用框选和右键拖动也使用同一来源。`src/platform/test/platform.rs` 和 `TestAppContext::set_drag_threshold` 支持测试。
- **获取聚焦区域**　`InteractiveElement::on_focused_bounds` 和 `Interactivity::focused_bounds_listener` 在聚焦元素的 `Interactivity::prepaint` 中提供边界。设置页通过 `crates/ui/src/keynav.rs` 将 Tab 刚选中的控件滚到可见位置。见问题 322。
- **辅助技术的点击动作**　`src/elements/div.rs` 的 `a11y_click_listeners` 与 `Interactivity::paint` 直接执行目标的点击监听器，行为接近 `ClickEvent::Keyboard`。原来的坐标模拟可能点到覆盖在目标位置的其他控件，尤其是已经滚出屏幕的设置按钮。显式使用 `on_a11y_action` 的元素保持自己的处理方式。见问题 322。
- **目录树语义层级**　`StatefulInteractiveElement::a11y_key`、`a11y_parent` 与 `src/window/a11y.rs` 的 `A11yNodeBuilder::name_current`、`move_current_under`、`apply_moves` 允许把节点放到同一帧中先命名的父节点下。列表视觉布局不变，`crates/ui/src/a11y.rs` 的 `a11y_tree_row` 能把子目录归到父目录行，避免 NVDA 把所有目录都读成第一级。重排在 `finalize` 完成。见问题 322。
- **预览焦点**　`StatefulInteractiveElement::a11y_focus_override` 和 `A11y::set_focus_override` 允许窗口内部键盘焦点留在列表时，把快速预览报告成聚焦节点。该值优先于 `aria_active_descendant`，调试树也显示为活动后代。见问题 795。
- **访问键**　`StatefulInteractiveElement::aria_access_key` 通过 `AriaProperties::access_key` 和 `write_a11y_info` 记录访问键，配合 `aria_keyshortcuts` 与 Windows 的适配器把菜单下划线字母传给 UI 自动化。见问题 795。
- **窗口边界**　`draw_roots` 与 `A11y::set_root_bounds` 为根节点提供客户区矩形，让依赖窗口左下角位置的 NVDA 状态栏朗读有正确坐标。见问题 795。

### 窗口与跨应用拖放

- **关闭后的输入**　`src/window.rs` 中 `Window::new` 的输入回调忽略刚关闭的窗口收到的后续事件，例如中键关闭最后一个标签后松开按键，只保留调试记录。见问题 1283。
- **从键盘切换到拖放**　`Window::dispatch_event` 在外部拖动进入、移动和放下时将 `last_input_modality` 切换为鼠标操作，保证在键盘输入后立即拖入文件时也能找到放置目标。
- **初始最大化**　以 `WindowBounds::Maximized` 打开时，`Window::new` 设置 `WindowParams::maximized`，让 Windows 首次显示就使用最大化位置。其他平台可忽略这个选项。见问题 244。
- **延后显示**　`Window::new` 在 `a11y_init` 完成后调用默认无操作的 `PlatformWindow::show_deferred`，再读取激活、可见、最大化和全屏状态。这使此前隐藏窗口的平台能够先完成无障碍初始化。
- **弹窗重新定位**　`PlatformWindow::place_popup` 和 `Window::place_popup` 支持在内容布局后传入新尺寸和有效的 `geometry`。Wayland 合成器依此摆放不含阴影的菜单面板。`Window::new` 的帧回调发现窗口在绘制中关闭时直接结束，避免继续调度已经消失的窗口。
- **激活令牌**　`App::set_activation_token` 和默认无操作的 `Platform::set_activation_token` 将其他进程传来的激活信息交给平台。下一次打开或激活窗口时可据此请求焦点，详见 Linux 节。
- **向其他程序拖出**　`src/interactive.rs` 中的 `FileDragActions`、`FileDragOutcome`，以及 `PlatformWindow::start_file_drag_out` 和 `Window::start_file_drag_out`，在发起系统拖动时暂存应用内部拖动状态。拖回原窗口可以恢复。未实现此能力的平台默认不发起系统拖出。
- **接收外部拖放**　`Window::dispatch_event` 在外部文件拖入、移动或放下时把最近输入切为鼠标。外部拖动没有本窗口自己的鼠标移动事件，此举让刚用过键盘的用户也能正确命中目标。

### 测试平台

这些辅助能力依赖 `test-support`。

- `src/platform/test/window.rs` 的 `TestWindow` 保存 `a11y_init` 回调，提供 `simulate_a11y_activation`、`simulate_a11y_deactivation`、`simulate_a11y_action`。
- `src/app/test_context.rs` 的 `TestAppContext::simulate_window_a11y_activation`、`simulate_window_a11y_action` 和 `VisualTestContext::simulate_a11y_activation`、`simulate_a11y_action` 将事件处理到空闲。测试可通过 `Window::debug_a11y_tree_json` 读取交给屏幕阅读器的内容，参见 [a11y_tree.rs](../crates/app/src/tests/a11y_tree.rs) 和问题 322。
- 测试环境中的 `start_window_move` 改为计数。`TestWindow::window_moves`、`TestAppContext::window_moves`、`VisualTestContext::window_moves` 可以读取次数。
- `src/gestures.rs` 的 `advance_gesture_clock` 与 `now` 让测试固定并推进触控识别时间，减少机器负载对抬手速度和滑动惯性的影响。未接管时继续读取真实时间。

本地副本省略 `examples`、`tests`、`benches` 目录及其清单条目。每次升级都应核对上游是否已包含所需修复，并同步更新补丁记录。

[开发指南](../CONTRIBUTING.md) · [项目结构](../docs/architecture.md) · [个人版首页](../README.md)
