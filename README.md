# wmctrl

一个用 Rust 编写的、macOS 平台上的窗口管理命令行工具，仿 Linux 上的
[`wmctrl`](https://linux.die.net/man/1/wmctrl)。

它通过 macOS 的辅助功能 API（AXUIElement）与 CoreGraphics 窗口服务来
列举、激活、关闭、移动、缩放窗口，以及切换桌面空间。

## 功能

| 命令 | 说明 |
| --- | --- |
| `wmctrl -l` | 列出当前空间的窗口 |
| `wmctrl -l -p` | 列出窗口并附带 PID 列（兼容 counsel-wmctrl） |
| `wmctrl -l -w` | 列出所有窗口（含最小化/其它空间的） |
| `wmctrl -l -G` | 列出窗口并附带几何信息 |
| `wmctrl --list-apps` | 列出所有应用（去重） |
| `wmctrl -i -a <WIN>` | 激活窗口（`-i` 兼容 Linux wmctrl，可忽略） |
| `wmctrl -c <WIN>` | 关闭窗口 |
| `wmctrl -r <WIN> -e X,Y,W,H` | 移动并调整窗口大小 |
| `wmctrl -r <WIN> -b add\|remove\|toggle,PROP` | 修改窗口状态（`minimized` / `fullscreen` / `zoom`） |
| `wmctrl -s N` | 切换到第 N 个空间 |
| `wmctrl -s left\|right` | 左右移动一个空间 |

## 编译与安装

```sh
cargo build --release
install -m 755 target/release/wmctrl /usr/local/bin/wmctrl
```

## 权限要求

- **辅助功能（Accessibility）**：激活、移动、缩放、关闭窗口以及切换空间
  需要此项权限。首次运行会失败，请前往
  **系统设置 → 隐私与安全性 → 辅助功能**，勾选运行 `wmctrl` 的终端应用，
  然后重试。
- **屏幕录制（Screen Recording）**：读取窗口标题需要此项权限（macOS 10.15+）。
  若 `wmctrl -l` 的标题列为空，请前往
  **系统设置 → 隐私与安全性 → 屏幕与系统音频录制** 授权。

> 即使没有屏幕录制权限，`wmctrl -l` 仍能列出窗口 ID、PID 和应用名；
> 缺少辅助功能权限时，仅列举类操作可用。

## 窗口标识 `<WIN>`

| 形式 | 含义 | 示例 |
| --- | --- | --- |
| 标题子串 | 忽略大小写的标题匹配 | `wmctrl -a Safari` |
| 应用名子串 | 忽略大小写 | `wmctrl -c 'Visual Studio'` |
| `0x…` | 十六进制窗口 ID | `wmctrl -c 0x0000002d` |
| `pid:N` | 进程 ID | `wmctrl -a pid:1234` |
| `:active:` | 当前最前窗口 | `wmctrl -r :active: -b toggle,zoom` |

## 示例

```sh
# 列出窗口
wmctrl -l
wmctrl -l -G

# 激活 Ghostty
wmctrl -a Ghostty

# 将目标窗口移动到 (100, 100)，尺寸 800×600
wmctrl -r Safari -e 100,100,800,600

# 最大化 / 还原
wmctrl -r :active: -b toggle,zoom

# 最小化 / 恢复
wmctrl -r 'Visual Studio' -b add,minimized
wmctrl -r 'Visual Studio' -b remove,minimized

# 切换到第 3 个空间 / 向右移动一个空间
wmctrl -s 3
wmctrl -s right
```

## 关于空间切换

macOS 没有公开的「跳到第 N 个空间」API，`wmctrl -s N` 通过模拟
`Control + 数字键` 实现，依赖系统快捷键绑定。请在
**系统设置 → 键盘 → 快捷键 → 调度中心** 中为「切换到桌面 N」绑定
`Control+N`。「左右移动空间」默认快捷键 `Control+←/→` 通常已启用。

## 与 Linux wmctrl 的差异

- 窗口 ID 是会话级的 `CGWindowID`，会随窗口重建而变化（非持久 ID）。
- 输出格式兼容 Linux `wmctrl`：`wmctrl -l` 为
  `0xID 桌面号 主机名 标题`，加 `-p` 后为
  `0xID 桌面号 PID 主机名 标题`（macOS 没有桌面号，固定输出 `-1`）。
  其中标题列为 `应用名: 窗口标题`，便于在 counsel 候选里辨识应用，
  因此 Emacs 的 `counsel-wmctrl` 可以直接使用。
- 桌面操作（切换/移动窗口到指定桌面）受 macOS 私有 API 限制，仅提供
  基于快捷键模拟的空间切换。
