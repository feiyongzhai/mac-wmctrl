//! AXUIElement (macOS Accessibility API) 的 FFI 封装。
//!
//! 提供窗口的读取、移动、缩放、聚焦、关闭等操作。
//! 使用这些能力需要为终端进程授予「辅助功能」(Accessibility) 权限。
//!
//! 注意：kAX* 属性名在 macOS SDK 中是通过 `CFSTR(...)` 宏定义的，
//! 并非可链接的全局符号，因此这里在运行时用 CFString 构造。

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::geometry::{CGPoint, CGSize};
use std::os::raw::c_void;

#[repr(C)]
pub struct __AXUIElement {
    _unused: [u8; 0],
}
pub type AXUIElementRef = *mut __AXUIElement;

#[repr(C)]
pub struct __AXValue {
    _unused: [u8; 0],
}
pub type AXValueRef = *const __AXValue;

/// AXError 返回码。
#[allow(dead_code)]
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AXError {
    Success = 0,
    Failure = -25200,
    IllegalArgument = -25201,
    InvalidUIElement = -25202,
    InvalidUIElementObserver = -25203,
    CannotComplete = -25204,
    AttributeUnsupported = -25205,
    ActionUnsupported = -25206,
    NotificationUnsupported = -25207,
    NotImplemented = -25208,
    NotificationAlreadyRegistered = -25209,
    NotificationNotRegistered = -25210,
    APIDisabled = -25211,
    NoValue = -25212,
    ParameterizedAttributeUnsupported = -25213,
    NotEnoughPrecision = -25214,
}

impl AXError {
    pub fn describe(self) -> &'static str {
        match self {
            AXError::Success => "成功",
            AXError::Failure => "失败",
            AXError::IllegalArgument => "非法参数",
            AXError::InvalidUIElement => "无效的 UI 元素",
            AXError::InvalidUIElementObserver => "无效的 UI 元素观察者",
            AXError::CannotComplete => "无法完成操作",
            AXError::AttributeUnsupported => "不支持的属性",
            AXError::ActionUnsupported => "不支持的操作",
            AXError::NotificationUnsupported => "不支持的通知",
            AXError::NotImplemented => "未实现",
            AXError::NotificationAlreadyRegistered => "通知已注册",
            AXError::NotificationNotRegistered => "通知未注册",
            AXError::APIDisabled => "辅助功能 API 被禁用（需授予权限）",
            AXError::NoValue => "无值",
            AXError::ParameterizedAttributeUnsupported => "不支持的参数化属性",
            AXError::NotEnoughPrecision => "精度不足",
        }
    }
}

impl std::fmt::Display for AXError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.describe(), *self as i32)
    }
}

impl std::error::Error for AXError {}

/// AXValue 类型标识。
#[allow(dead_code)]
#[repr(i32)]
#[derive(Debug, Clone, Copy)]
pub enum AXValueType {
    Illegal = 0,
    CGPoint = 1,
    CGSize = 2,
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> i32;
    fn AXIsProcessTrusted() -> bool;

    fn AXValueCreate(value_type: i32, value_ptr: *const c_void) -> AXValueRef;
    fn AXValueGetValue(value: AXValueRef, value_type: i32, value_ptr: *mut c_void) -> bool;
}

/// 属性名字符串常量（对应 CFSTR("AX...")）。
mod attr {
    pub const WINDOWS: &str = "AXWindows";
    pub const TITLE: &str = "AXTitle";
    pub const POSITION: &str = "AXPosition";
    pub const SIZE: &str = "AXSize";
    pub const MAIN: &str = "AXMain";
    pub const FOCUSED: &str = "AXFocused";
    pub const FRONTMOST: &str = "AXFrontmost";
    pub const MINIMIZED: &str = "AXMinimized";
    pub const FULLSCREEN: &str = "AXFullScreen";
    pub const CLOSE_BUTTON: &str = "AXCloseButton";
    pub const ZOOM_BUTTON: &str = "AXZoomButton";
    pub const PRESS: &str = "AXPress";
    pub const RAISE: &str = "AXRaise";
}

/// AXUIElement 的安全封装，负责 CFRetain/CFRelease 生命周期。
pub struct AXUIElement(AXUIElementRef);

impl AXUIElement {
    /// 为指定进程创建 AX 元素。
    pub fn application(pid: i32) -> Result<Self, AXError> {
        let elem = unsafe { AXUIElementCreateApplication(pid) };
        if elem.is_null() {
            Err(AXError::Failure)
        } else {
            Ok(AXUIElement(elem))
        }
    }

    /// 当前进程是否已被授予辅助功能权限。
    pub fn is_trusted() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    /// 读取属性值（copy rule，返回的 CFType 拥有所有权）。
    fn attribute_str(&self, name: &'static str) -> Result<CFType, AXError> {
        let attr = CFString::from_static_string(name);
        let mut value: CFTypeRef = std::ptr::null();
        let err =
            unsafe { AXUIElementCopyAttributeValue(self.0, attr.as_CFTypeRef() as CFStringRef, &mut value) };
        if err == 0 && !value.is_null() {
            Ok(unsafe { CFType::wrap_under_create_rule(value) })
        } else {
            Err(unsafe { std::mem::transmute::<i32, AXError>(err) })
        }
    }

    /// 设置属性值。
    fn set_attribute_str(&self, name: &'static str, value: CFTypeRef) -> Result<(), AXError> {
        let attr = CFString::from_static_string(name);
        let err =
            unsafe { AXUIElementSetAttributeValue(self.0, attr.as_CFTypeRef() as CFStringRef, value) };
        if err == 0 {
            Ok(())
        } else {
            Err(unsafe { std::mem::transmute::<i32, AXError>(err) })
        }
    }

    /// 执行一个操作。
    fn perform_action_str(&self, name: &'static str) -> Result<(), AXError> {
        let action = CFString::from_static_string(name);
        let err =
            unsafe { AXUIElementPerformAction(self.0, action.as_CFTypeRef() as CFStringRef) };
        if err == 0 {
            Ok(())
        } else {
            Err(unsafe { std::mem::transmute::<i32, AXError>(err) })
        }
    }

    /// 该元素下的窗口列表。
    pub fn windows(&self) -> Vec<AXUIElement> {
        let Ok(value) = self.attribute_str(attr::WINDOWS) else {
            return Vec::new();
        };
        let arr = unsafe {
            core_foundation::array::CFArray::<CFType>::wrap_under_get_rule(
                value.as_CFTypeRef() as core_foundation::array::CFArrayRef,
            )
        };
        arr.get_all_values()
            .into_iter()
            .filter_map(|p| {
                let r = p as AXUIElementRef;
                if r.is_null() {
                    return None;
                }
                unsafe { core_foundation::base::CFRetain(r as CFTypeRef) };
                Some(AXUIElement(r))
            })
            .collect()
    }

    /// 标题。
    pub fn title(&self) -> Option<String> {
        self.attribute_str(attr::TITLE)
            .ok()
            .and_then(|t| t.downcast::<CFString>())
            .map(|s| s.to_string())
    }

    /// 窗口位置（AX 坐标，原点在屏幕左上角）。
    pub fn position(&self) -> Option<CGPoint> {
        let value = self.attribute_str(attr::POSITION).ok()?;
        let mut point = CGPoint { x: 0.0, y: 0.0 };
        let ok = unsafe {
            AXValueGetValue(
                value.as_CFTypeRef() as AXValueRef,
                AXValueType::CGPoint as i32,
                &mut point as *mut CGPoint as *mut c_void,
            )
        };
        ok.then_some(point)
    }

    pub fn set_position(&self, point: CGPoint) -> Result<(), AXError> {
        let value = make_point_value(point);
        self.set_attribute_str(attr::POSITION, value.as_CFTypeRef())
    }

    pub fn size(&self) -> Option<CGSize> {
        let value = self.attribute_str(attr::SIZE).ok()?;
        let mut size = CGSize {
            width: 0.0,
            height: 0.0,
        };
        let ok = unsafe {
            AXValueGetValue(
                value.as_CFTypeRef() as AXValueRef,
                AXValueType::CGSize as i32,
                &mut size as *mut CGSize as *mut c_void,
            )
        };
        ok.then_some(size)
    }

    pub fn set_size(&self, size: CGSize) -> Result<(), AXError> {
        let value = make_size_value(size);
        self.set_attribute_str(attr::SIZE, value.as_CFTypeRef())
    }

    pub fn is_minimized(&self) -> Option<bool> {
        self.attribute_str(attr::MINIMIZED)
            .ok()
            .and_then(|t| t.downcast::<CFBoolean>())
            .map(|b| b == CFBoolean::true_value())
    }

    pub fn set_minimized(&self, minimized: bool) -> Result<(), AXError> {
        let v = if minimized {
            CFBoolean::true_value()
        } else {
            CFBoolean::false_value()
        };
        self.set_attribute_str(attr::MINIMIZED, v.as_CFTypeRef())
    }

    pub fn is_fullscreen(&self) -> Option<bool> {
        self.attribute_str(attr::FULLSCREEN)
            .ok()
            .and_then(|t| t.downcast::<CFBoolean>())
            .map(|b| b == CFBoolean::true_value())
    }

    pub fn set_fullscreen(&self, value: bool) -> Result<(), AXError> {
        let v = if value {
            CFBoolean::true_value()
        } else {
            CFBoolean::false_value()
        };
        self.set_attribute_str(attr::FULLSCREEN, v.as_CFTypeRef())
    }

    /// 激活应用 / 置前窗口。
    pub fn set_frontmost(&self, value: bool) -> Result<(), AXError> {
        let v = if value {
            CFBoolean::true_value()
        } else {
            CFBoolean::false_value()
        };
        self.set_attribute_str(attr::FRONTMOST, v.as_CFTypeRef())
    }

    pub fn set_main(&self, value: bool) -> Result<(), AXError> {
        let v = if value {
            CFBoolean::true_value()
        } else {
            CFBoolean::false_value()
        };
        self.set_attribute_str(attr::MAIN, v.as_CFTypeRef())
    }

    pub fn set_focused(&self, value: bool) -> Result<(), AXError> {
        let v = if value {
            CFBoolean::true_value()
        } else {
            CFBoolean::false_value()
        };
        self.set_attribute_str(attr::FOCUSED, v.as_CFTypeRef())
    }

    pub fn raise(&self) -> Result<(), AXError> {
        self.perform_action_str(attr::RAISE)
    }

    /// 关闭窗口（通过按下关闭按钮）。
    pub fn close(&self) -> Result<(), AXError> {
        let value = self.attribute_str(attr::CLOSE_BUTTON)?;
        let ptr = value.as_CFTypeRef() as AXUIElementRef;
        // 将 copy-rule 返回值的所有权转移给新包装，避免双重释放。
        std::mem::forget(value);
        let button = AXUIElement(ptr);
        button.perform_action_str(attr::PRESS)
    }

    /// 切换缩放（最大化）——按下缩放按钮。
    pub fn toggle_zoom(&self) -> Result<(), AXError> {
        let value = self.attribute_str(attr::ZOOM_BUTTON)?;
        let ptr = value.as_CFTypeRef() as AXUIElementRef;
        std::mem::forget(value);
        let button = AXUIElement(ptr);
        button.perform_action_str(attr::PRESS)
    }
}

impl Drop for AXUIElement {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { core_foundation::base::CFRelease(self.0 as CFTypeRef) };
        }
    }
}

impl Clone for AXUIElement {
    fn clone(&self) -> Self {
        if !self.0.is_null() {
            unsafe { core_foundation::base::CFRetain(self.0 as CFTypeRef) };
        }
        AXUIElement(self.0)
    }
}

/// 构造 CGPoint 类型的 AXValue。
fn make_point_value(point: CGPoint) -> CFType {
    let mut p = point;
    let r = unsafe {
        AXValueCreate(
            AXValueType::CGPoint as i32,
            &mut p as *mut CGPoint as *const c_void,
        )
    };
    unsafe { CFType::wrap_under_create_rule(r as CFTypeRef) }
}

/// 构造 CGSize 类型的 AXValue。
fn make_size_value(size: CGSize) -> CFType {
    let mut s = size;
    let r = unsafe {
        AXValueCreate(
            AXValueType::CGSize as i32,
            &mut s as *mut CGSize as *const c_void,
        )
    };
    unsafe { CFType::wrap_under_create_rule(r as CFTypeRef) }
}
