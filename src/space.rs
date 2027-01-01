//! 桌面空间 (Space) 切换：通过 CGEvent 模拟 macOS 的 Mission Control 快捷键。
//!
//! 默认快捷键（系统设置 → 键盘 → 快捷键 → 调度中心）：
//! - Control + ← / → ：左右移动空间（默认启用）
//! - Control + 数字 1..N：切换到第 N 个空间（默认未绑定，需用户自行启用）

use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, KeyCode};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

/// 切换到第 N 个空间（发送 Control + 数字键）。
pub fn switch_to_space(n: u32) -> Result<(), String> {
    if n == 0 || n > 9 {
        return Err("空间编号需在 1..9 之间".to_string());
    }
    let keycode = match n {
        1 => KeyCode::ANSI_1,
        2 => KeyCode::ANSI_2,
        3 => KeyCode::ANSI_3,
        4 => KeyCode::ANSI_4,
        5 => KeyCode::ANSI_5,
        6 => KeyCode::ANSI_6,
        7 => KeyCode::ANSI_7,
        8 => KeyCode::ANSI_8,
        9 => KeyCode::ANSI_9,
        _ => unreachable!(),
    };
    send_key_combo(keycode);
    Ok(())
}

/// 向左 / 向右移动一个空间（发送 Control + ← / →）。
pub fn switch_space(direction: &str) -> Result<(), String> {
    let keycode = match direction.to_lowercase().as_str() {
        "left" | "l" => KeyCode::LEFT_ARROW,
        "right" | "r" => KeyCode::RIGHT_ARROW,
        other => return Err(format!("无效方向: {other}（可用 left / right）")),
    };
    send_key_combo(keycode);
    Ok(())
}

fn send_key_combo(keycode: u16) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .unwrap_or_else(|_| panic!("无法创建事件源"));

    let down = CGEvent::new_keyboard_event(source.clone(), keycode, true).expect("创建按键事件失败");
    down.set_flags(CGEventFlags::CGEventFlagControl);
    down.post(CGEventTapLocation::HID);

    let up = CGEvent::new_keyboard_event(source, keycode, false).expect("创建按键事件失败");
    up.set_flags(CGEventFlags::CGEventFlagControl);
    up.post(CGEventTapLocation::HID);
}
