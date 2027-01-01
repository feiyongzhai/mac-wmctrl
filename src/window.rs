//! 窗口枚举与查找：基于 CGWindowList 列出窗口，并用 AX 补充标题、定位具体窗口。

use core_foundation::base::TCFType;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::{CFNumber, CFNumberRef};
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowName,
    kCGWindowNumber, kCGWindowOwnerName, kCGWindowOwnerPID, kCGWindowListExcludeDesktopElements,
    kCGWindowListOptionOnScreenOnly,
};

use crate::ax::{self, AXUIElement};

/// 一个窗口的描述信息。
#[derive(Debug, Clone)]
pub struct Window {
    /// CGWindowID（窗口号）。
    pub id: u32,
    /// 所属进程 PID。
    pub pid: i32,
    /// 应用名。
    pub app: String,
    /// 窗口标题。
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Window {
    /// 窗口是否与给定字符串匹配（标题或应用名，子串、忽略大小写）。
    pub fn matches(&self, needle: &str) -> bool {
        let n = needle.to_lowercase();
        self.title.to_lowercase().contains(&n) || self.app.to_lowercase().contains(&n)
    }

    /// 窗口是否有意义的几何信息。
    pub fn has_geometry(&self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }
}

/// 列出当前屏幕上的窗口（仅普通窗口层）。
pub fn list_windows(on_screen_only: bool) -> Vec<Window> {
    let mut option = kCGWindowListExcludeDesktopElements;
    if on_screen_only {
        option |= kCGWindowListOptionOnScreenOnly;
    }
    let Some(arr) = copy_window_info(option, kCGNullWindowID) else {
        return Vec::new();
    };
    let mut windows = Vec::new();
    for i in 0..arr.len() {
        let Some(item) = arr.get(i) else { continue };
        let ptr = *item as CFDictionaryRef;
        let dict = unsafe { CFDictionary::wrap_under_get_rule(ptr) };
        // 只保留普通窗口层。
        if let Some(layer) = dict_i64(&dict, unsafe { kCGWindowLayer } as *const _) {
            if layer != 0 {
                continue;
            }
        }
        let Some(id) = dict_i64(&dict, unsafe { kCGWindowNumber } as *const _) else {
            continue;
        };
        let Some(pid) = dict_i64(&dict, unsafe { kCGWindowOwnerPID } as *const _) else {
            continue;
        };
        let app = dict_string(&dict, unsafe { kCGWindowOwnerName } as *const _).unwrap_or_default();
        let title = dict_string(&dict, unsafe { kCGWindowName } as *const _).unwrap_or_default();
        let (x, y, width, height) = dict_bounds(&dict);
        // 过滤掉不可见的占位窗口。
        if width <= 1.0 || height <= 1.0 {
            continue;
        }
        windows.push(Window {
            id: id as u32,
            pid: pid as i32,
            app,
            title,
            x,
            y,
            width,
            height,
        });
    }
    windows
}

/// 对标题为空的窗口，尝试通过 AX API 补齐标题。
pub fn enrich_titles(windows: &mut [Window]) {
    if !ax::AXUIElement::is_trusted() {
        return;
    }
    // 按 pid 缓存 AX 窗口列表。
    let mut cache: std::collections::HashMap<i32, Vec<AXUIElement>> =
        std::collections::HashMap::new();
    for w in windows.iter_mut() {
        if !w.title.is_empty() {
            continue;
        }
        let ax_windows = cache.entry(w.pid).or_insert_with(|| {
            AXUIElement::application(w.pid)
                .map(|app| app.windows())
                .unwrap_or_default()
        });
        for axw in ax_windows.iter() {
            let (Some(axp), Some(_axs)) = (axw.position(), axw.size()) else {
                continue;
            };
            if close_enough(axp.x, w.x, 4.0) && close_enough(axp.y, w.y, 4.0) {
                if let Some(t) = axw.title() {
                    if !t.is_empty() {
                        w.title = t;
                        break;
                    }
                }
            }
        }
    }
}

/// 解析窗口标识并返回匹配的窗口。
///
/// 支持的标识：
/// - `0x...` / `0X...`：十六进制 CGWindowID
/// - `pid:N` / `pid N`：进程 ID
/// - `:active:`：当前最前窗口
/// - 其它：按标题或应用名子串匹配（忽略大小写）
///
/// 先在当前空间窗口内查找，找不到再回退到全部窗口（含最小化/其它空间的）。
pub fn resolve_window(spec: &str) -> Result<Window, String> {
    let on_screen = list_windows(true);
    if let Some(w) = try_match(spec, &on_screen)? {
        return Ok(w);
    }
    let all = list_windows(false);
    try_match(spec, &all)?.ok_or_else(|| format!("未找到匹配“{spec}”的窗口"))
}

/// 在候选列表中匹配窗口标识；格式错误返回 Err，未匹配返回 Ok(None)。
fn try_match(spec: &str, windows: &[Window]) -> Result<Option<Window>, String> {
    if windows.is_empty() {
        return Ok(None);
    }
    let lower = spec.to_lowercase();

    // 窗口 ID
    if let Some(hex) = lower.strip_prefix("0x") {
        let id = u32::from_str_radix(hex, 16)
            .map_err(|_| format!("无效的窗口 ID: {spec}"))?;
        return Ok(windows.iter().find(|w| w.id == id).cloned());
    }

    // PID
    if let Some(rest) = lower.strip_prefix("pid:") {
        let pid: i32 = rest
            .trim()
            .parse()
            .map_err(|_| format!("无效的 PID: {spec}"))?;
        return Ok(windows.iter().find(|w| w.pid == pid).cloned());
    }

    // 当前活动窗口
    if lower == ":active:" {
        return Ok(windows.iter().find(|w| w.has_geometry()).cloned());
    }

    // 标题 / 应用名匹配
    Ok(windows.iter().find(|w| w.matches(spec)).cloned())
}

/// 找到某窗口对应的 AX 元素（用于移动/缩放/关闭等操作）。
pub fn ax_element_for(window: &Window) -> Result<AXUIElement, String> {
    let app = AXUIElement::application(window.pid)
        .map_err(|e| format!("无法访问进程 {} 的 AX 元素: {e}", window.pid))?;
    let ax_windows = app.windows();
    if ax_windows.is_empty() {
        return Err(format!("进程 {} 未暴露可操作的窗口", window.pid));
    }
    // 1) 优先按标题精确/包含匹配。
    if !window.title.is_empty() {
        for axw in &ax_windows {
            if let Some(t) = axw.title() {
                if t == window.title {
                    return Ok(axw.clone());
                }
            }
        }
        for axw in &ax_windows {
            if let Some(t) = axw.title() {
                if !t.is_empty() && (t.contains(&window.title) || window.title.contains(&t)) {
                    return Ok(axw.clone());
                }
            }
        }
    }
    // 2) 回退：按位置/尺寸匹配。
    for axw in &ax_windows {
        let (Some(p), Some(s)) = (axw.position(), axw.size()) else {
            continue;
        };
        if close_enough(p.x, window.x, 8.0)
            && close_enough(p.y, window.y, 8.0)
            && close_enough(s.width, window.width, 8.0)
            && close_enough(s.height, window.height, 8.0)
        {
            return Ok(axw.clone());
        }
    }
    // 3) 最后回退：若应用只有一个窗口，直接返回它。
    if ax_windows.len() == 1 {
        return Ok(ax_windows[0].clone());
    }
    Err(format!("无法在进程 {} 中定位目标窗口", window.pid))
}

fn close_enough(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// 从无类型字典读取整数。
fn dict_i64(dict: &CFDictionary, key: *const std::ffi::c_void) -> Option<i64> {
    let v = dict.find(key)?;
    let n = unsafe { CFNumber::wrap_under_get_rule(*v as CFNumberRef) };
    n.to_i64()
}

/// 从无类型字典读取字符串。
fn dict_string(dict: &CFDictionary, key: *const std::ffi::c_void) -> Option<String> {
    let v = dict.find(key)?;
    let s = unsafe { CFString::wrap_under_get_rule(*v as CFStringRef) };
    Some(s.to_string())
}

/// 读取窗口 bounds 字典 {X, Y, Width, Height}。
fn dict_bounds(dict: &CFDictionary) -> (f64, f64, f64, f64) {
    let Some(v) = dict.find(unsafe { kCGWindowBounds } as *const _) else {
        return (0.0, 0.0, 0.0, 0.0);
    };
    let bounds: CFDictionary = unsafe { CFDictionary::wrap_under_get_rule(*v as CFDictionaryRef) };
    let get = |key: &str| -> f64 {
        let k = CFString::new(key);
        bounds
            .find(k.as_CFTypeRef() as *const std::ffi::c_void)
            .and_then(|v| {
                let n = unsafe { CFNumber::wrap_under_get_rule(*v as CFNumberRef) };
                n.to_f64()
            })
            .unwrap_or(0.0)
    };
    (get("X"), get("Y"), get("Width"), get("Height"))
}
