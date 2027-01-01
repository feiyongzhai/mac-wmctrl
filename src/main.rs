mod ax;
mod cli;
mod space;
mod window;

use ax::AXUIElement;
use cli::{Cli, StateOp, StateProp};
use core_graphics::geometry::{CGPoint, CGSize};
use std::collections::BTreeSet;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    // 管道被下游关闭时恢复默认 SIGPIPE 行为，避免 println! 触发 broken pipe panic。
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match Cli::parse(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("错误: {e}");
            eprintln!("尝试 `wmctrl --help` 查看用法。");
            std::process::exit(2);
        }
    };

    if cli.help {
        print!("{}", cli::HELP);
        return;
    }
    if cli.version {
        println!("wmctrl {VERSION}");
        return;
    }

    if let Err(e) = run(&cli) {
        eprintln!("错误: {e}");
        std::process::exit(1);
    }
}

fn run(cli: &Cli) -> Result<(), String> {
    if cli.list || cli.list_all || cli.show_geometry {
        cmd_list(cli.list_all, cli.show_geometry, cli.show_pid)?;
    }
    if cli.list_apps {
        cmd_list_apps()?;
    }
    if let Some(spec) = &cli.activate {
        cmd_activate(spec)?;
    }
    if let Some(spec) = &cli.close {
        cmd_close(spec)?;
    }
    if let Some(g) = cli.geometry {
        let target = cli
            .target
            .as_deref()
            .ok_or("选项 -e 需要配合 -r <WIN> 指定目标窗口")?;
        cmd_geometry(target, g)?;
    }
    if let Some((op, prop)) = &cli.state {
        let target = cli
            .target
            .as_deref()
            .ok_or("选项 -b 需要配合 -r <WIN> 指定目标窗口")?;
        cmd_state(target, *op, *prop)?;
    }
    if let Some(spec) = &cli.space {
        cmd_space(spec)?;
    }
    Ok(())
}

fn check_trusted() -> Result<(), String> {
    if AXUIElement::is_trusted() {
        Ok(())
    } else {
        Err("当前进程未获得「辅助功能」权限。请到 系统设置 → 隐私与安全性 → 辅助功能 中授权，然后重试。".to_string())
    }
}

fn cmd_list(all: bool, show_geometry: bool, show_pid: bool) -> Result<(), String> {
    let mut windows = window::list_windows(!all);
    window::enrich_titles(&mut windows);
    if windows.is_empty() {
        println!("（未发现窗口）");
        return Ok(());
    }
    let host = hostname();
    for w in &windows {
        // 兼容 Linux wmctrl 输出格式：
        //   0xID  desktop  [PID]  hostname  APPNAME: title
        // counsel-wmctrl 的正则依赖这 5 列结构，标题列以「应用名: 标题」
        // 的形式输出，便于在 counsel 候选里辨识所属应用。
        print!("0x{:08x} -1 ", w.id);
        if show_pid {
            print!("{:>6} ", w.pid);
        }
        print!("{} {}: {}", host, w.app, w.title);
        if show_geometry {
            print!(
                "  [{}x{}+{}+{}]",
                w.width as i64, w.height as i64, w.x as i64, w.y as i64
            );
        }
        println!();
    }
    Ok(())
}

/// 取主机名（Linux wmctrl 输出中的 hostname 列）。
fn hostname() -> String {
    let mut buf = [0u8; 256];
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    if rc != 0 {
        return "localhost".to_string();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    let s = String::from_utf8_lossy(&buf[..end]).to_string();
    if s.is_empty() {
        "localhost".to_string()
    } else {
        s
    }
}

fn cmd_list_apps() -> Result<(), String> {
    let windows = window::list_windows(true);
    let mut apps: BTreeSet<(i32, String)> = BTreeSet::new();
    for w in windows {
        apps.insert((w.pid, w.app));
    }
    if apps.is_empty() {
        println!("（未发现应用）");
        return Ok(());
    }
    println!("{:>6}  {}", "PID", "应用");
    for (pid, name) in apps {
        println!("{pid:>6}  {name}");
    }
    Ok(())
}

fn cmd_activate(spec: &str) -> Result<(), String> {
    check_trusted()?;
    let w = window::resolve_window(spec)?;
    let app = AXUIElement::application(w.pid)
        .map_err(|e| format!("无法访问进程 {} ({}): {e}", w.pid, w.app))?;
    app.set_frontmost(true)
        .map_err(|e| format!("激活应用 {} 失败: {e}", w.app))?;

    if let Ok(axw) = window::ax_element_for(&w) {
        let _ = axw.raise();
        let _ = axw.set_main(true);
        let _ = axw.set_focused(true);
    }
    println!("已激活: [{}] {}", w.app, w.title);
    Ok(())
}

fn cmd_close(spec: &str) -> Result<(), String> {
    check_trusted()?;
    let w = window::resolve_window(spec)?;
    let axw = window::ax_element_for(&w)?;
    axw.close().map_err(|e| format!("关闭窗口失败: {e}"))?;
    println!("已关闭: [{}] {}", w.app, w.title);
    Ok(())
}

fn cmd_geometry(target: &str, (x, y, w, h): (f64, f64, f64, f64)) -> Result<(), String> {
    check_trusted()?;
    if w <= 0.0 || h <= 0.0 {
        return Err("宽度和高度必须为正数".to_string());
    }
    let win = window::resolve_window(target)?;
    let axw = window::ax_element_for(&win)?;
    axw.set_position(CGPoint { x, y })
        .map_err(|e| format!("移动窗口失败: {e}"))?;
    axw.set_size(CGSize {
        width: w,
        height: h,
    })
    .map_err(|e| format!("调整窗口大小失败: {e}"))?;
    println!(
        "已移动/缩放: [{}] {} → {}+{} {}x{}",
        win.app, win.title, x, y, w, h
    );
    Ok(())
}

fn cmd_state(target: &str, op: StateOp, prop: StateProp) -> Result<(), String> {
    check_trusted()?;
    let win = window::resolve_window(target)?;
    let axw = window::ax_element_for(&win)?;

    match prop {
        StateProp::Minimized => {
            let current = axw.is_minimized().unwrap_or(false);
            let set = match op {
                StateOp::Add => true,
                StateOp::Remove => false,
                StateOp::Toggle => !current,
            };
            axw.set_minimized(set)
                .map_err(|e| format!("设置最小化失败: {e}"))?;
            println!("{}: 最小化 = {}", win.title, set);
        }
        StateProp::Fullscreen => {
            let current = axw.is_fullscreen().unwrap_or(false);
            let set = match op {
                StateOp::Add => true,
                StateOp::Remove => false,
                StateOp::Toggle => !current,
            };
            axw.set_fullscreen(set)
                .map_err(|e| format!("设置全屏失败: {e}"))?;
            println!("{}: 全屏 = {}", win.title, set);
        }
        StateProp::Zoom => {
            axw.toggle_zoom().map_err(|e| format!("切换缩放失败: {e}"))?;
            println!("{}: 已切换缩放状态", win.title);
        }
    }
    Ok(())
}

fn cmd_space(spec: &str) -> Result<(), String> {
    check_trusted()?;
    if let Ok(n) = spec.parse::<u32>() {
        space::switch_to_space(n)?;
        println!("已切换到空间 {n}");
    } else {
        space::switch_space(spec)?;
        println!("已向 {spec} 移动一个空间");
    }
    Ok(())
}
