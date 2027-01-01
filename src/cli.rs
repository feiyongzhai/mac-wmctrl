//! 命令行参数解析（仿 wmctrl 风格）。

/// 窗口状态操作类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateOp {
    Add,
    Remove,
    Toggle,
}

/// 可切换的窗口状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateProp {
    Minimized,
    Fullscreen,
    Zoom,
}

/// 解析后的命令行选项。
#[derive(Debug, Default)]
pub struct Cli {
    pub list: bool,
    pub list_all: bool,
    pub show_geometry: bool,
    pub show_pid: bool,
    pub list_apps: bool,
    pub activate: Option<String>,
    pub close: Option<String>,
    pub target: Option<String>,
    pub geometry: Option<(f64, f64, f64, f64)>,
    pub state: Option<(StateOp, StateProp)>,
    pub space: Option<String>,
    pub help: bool,
    pub version: bool,
}

impl Cli {
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
        let args: Vec<String> = args.into_iter().collect();
        let mut cli = Cli::default();
        let mut i = 0;

        // 需要后跟一个参数值的选项。
        let next_value = |i: &mut usize, args: &[String], opt: &str| -> Result<String, String> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("选项 {opt} 需要一个参数"))
        };

        while i < args.len() {
            let arg = args[i].clone();
            match arg.as_str() {
                "-l" | "--list" => cli.list = true,
                "-w" | "--all" => cli.list_all = true,
                "-G" | "--geometry-list" => cli.show_geometry = true,
                "-p" => cli.show_pid = true,
                // 兼容 Linux wmctrl：-i 表示窗口标识按数值解析，这里本就是 0x… 形式，忽略。
                "-i" => {}
                "--list-apps" => cli.list_apps = true,
                "-a" | "--activate" => {
                    cli.activate = Some(next_value(&mut i, &args, &arg)?);
                }
                "-c" | "--close" => {
                    cli.close = Some(next_value(&mut i, &args, &arg)?);
                }
                "-r" | "--target" => {
                    cli.target = Some(next_value(&mut i, &args, &arg)?);
                }
                "-e" | "--geometry" => {
                    let v = next_value(&mut i, &args, &arg)?;
                    cli.geometry = Some(parse_geometry(&v)?);
                }
                "-b" | "--state" => {
                    let v = next_value(&mut i, &args, &arg)?;
                    cli.state = Some(parse_state(&v)?);
                }
                "-s" | "--space" => {
                    cli.space = Some(next_value(&mut i, &args, &arg)?);
                }
                "-h" | "--help" => cli.help = true,
                "-v" | "--version" => cli.version = true,
                other => return Err(format!("未知选项: {other}")),
            }
            i += 1;
        }
        Ok(cli)
    }
}

/// 解析几何参数，兼容 wmctrl 的 `gravity,X,Y,W,H` 与简化的 `X,Y,W,H`。
fn parse_geometry(s: &str) -> Result<(f64, f64, f64, f64), String> {
    let parts: Vec<&str> = s.split(',').map(|p| p.trim()).collect();
    let nums: Vec<f64> = match parts.len() {
        4 => parts,
        5 => parts[1..].to_vec(), // 忽略 gravity 前缀
        _ => return Err(format!("无效的几何参数: {s}（应为 X,Y,W,H）")),
    }
    .iter()
    .map(|p| {
        p.parse::<f64>()
            .map_err(|_| format!("无效的几何数值: {p}"))
    })
    .collect::<Result<_, _>>()?;

    Ok((nums[0], nums[1], nums[2], nums[3]))
}

/// 解析状态参数：`add|remove|toggle,PROP`。
fn parse_state(s: &str) -> Result<(StateOp, StateProp), String> {
    let (op, prop) = s
        .split_once(',')
        .ok_or_else(|| format!("无效的状态参数: {s}（应为 add|remove|toggle,PROP）"))?;
    let op = match op.trim().to_lowercase().as_str() {
        "add" => StateOp::Add,
        "remove" => StateOp::Remove,
        "toggle" => StateOp::Toggle,
        other => return Err(format!("无效的状态操作: {other}")),
    };
    let prop = match prop.trim().to_lowercase().as_str() {
        "minimized" | "minimize" => StateProp::Minimized,
        "fullscreen" => StateProp::Fullscreen,
        "zoom" | "maximized" | "maximize" => StateProp::Zoom,
        other => return Err(format!("无效的状态属性: {other}")),
    };
    Ok((op, prop))
}

pub const HELP: &str = "\
wmctrl —— macOS 窗口管理工具（仿 Linux wmctrl）

用法: wmctrl [选项]

列出:
  -l, --list             列出当前空间窗口
  -p                      列出窗口时附带 PID 列（配合 -l）
  -w, --all              列出所有窗口（配合 -l，含非当前空间的）
  -G                     列出窗口时显示几何信息（配合 -l）
  --list-apps            列出所有应用（去重）

窗口操作:
  -a, --activate <WIN>   激活窗口
  -c, --close <WIN>      关闭窗口
  -r, --target <WIN>     指定目标窗口（配合 -e / -b）
  -e, --geometry <G>     移动并调整窗口，G 形如 X,Y,W,H（或 gravity,X,Y,W,H）
  -b, --state <S>        窗口状态，S 形如 add|remove|toggle,PROP
                         PROP: minimized / fullscreen / zoom(maximized)

桌面空间:
  -s, --space <N|left|right>  切换到第 N 个空间，或左右移动空间

其它:
  -h, --help             显示帮助
  -v, --version          显示版本

窗口标识 <WIN> 支持:
  标题子串（忽略大小写）  例如: wmctrl -a Safari
  应用名子串              例如: wmctrl -c 'Visual Studio'
  0x十六进制窗口ID         例如: wmctrl -c 0x0000002d
  pid:N 进程ID            例如: wmctrl -a pid:1234
  :active: 当前最前窗口   例如: wmctrl -r :active: -b toggle,maximized

提示:
  - 列出窗口标题、移动/缩放/关闭窗口需要「辅助功能」权限；
  - 若标题为空，请在 系统设置 → 隐私与安全性 → 屏幕与系统音频录制 中授权；
  - 切换到第 N 个空间依赖快捷键 Control+数字，请在 系统设置 → 键盘 → 快捷键 →
    调度中心 中为「切换到桌面 N」绑定 Control+N。
";
