use super::Result;
use gtk::{
    cairo::{RectangleInt, Region},
    gdk,
    prelude::*,
};
use libloading::Library;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle, WindowHandle,
};
use std::{ffi::c_void, ptr::NonNull};
use window_vibrancy::{RoundedRect, apply_wayland_blur, clear_wayland_blur};

type Window = *mut gtk::ffi::GtkWindow;
type Set = unsafe extern "C" fn(Window, i32);
type Edge = unsafe extern "C" fn(Window, i32, i32);
const TOP: i32 = 2;
const LEFT: i32 = 0;

pub struct Layer {
    _library: Library,
    init: unsafe extern "C" fn(Window),
    layer: Set,
    keyboard: Set,
    anchor: Edge,
    margin: Edge,
}
impl Layer {
    pub fn load() -> Result<Self> {
        // GTK3 C ABI from gtk-layer-shell.h. Keep the library loaded for all GTK callbacks.
        unsafe {
            let lib = Library::new("libgtk-layer-shell.so.0")?;
            let version =
                lib.get::<unsafe extern "C" fn() -> u32>(b"gtk_layer_get_protocol_version")?();
            println!("layer-shell protocol={version}");
            if version < 4 {
                return Err("layer-shell ON_DEMAND unavailable".into());
            }
            Ok(Self {
                init: *lib.get(b"gtk_layer_init_for_window")?,
                layer: *lib.get(b"gtk_layer_set_layer")?,
                keyboard: *lib.get(b"gtk_layer_set_keyboard_mode")?,
                anchor: *lib.get(b"gtk_layer_set_anchor")?,
                margin: *lib.get(b"gtk_layer_set_margin")?,
                _library: lib,
            })
        }
    }
    pub fn prepare(&self, w: &gtk::Window, pin: bool, top: i32) {
        assert!(!w.is_mapped() && !w.is_realized());
        println!(
            "{} pre-map request={:?}",
            w.title().unwrap_or_default(),
            w.size_request()
        );
        w.connect_map(|w| {
            println!(
                "{} mapped {}x{}",
                w.title().unwrap_or_default(),
                w.allocated_width(),
                w.allocated_height()
            )
        });
        w.connect_draw(|w, _| {
            println!("{} draw", w.title().unwrap_or_default());
            gtk::glib::Propagation::Proceed
        });
        // Called on the GTK thread before parenting Wry or mapping the window.
        unsafe {
            (self.init)(w.as_ptr());
            (self.layer)(w.as_ptr(), 3); // OVERLAY
            (self.anchor)(w.as_ptr(), TOP, 1);
            (self.margin)(w.as_ptr(), TOP, top);
            if pin {
                (self.anchor)(w.as_ptr(), LEFT, 1);
                (self.margin)(w.as_ptr(), LEFT, 100);
            }
        }
        self.keyboard(w, false);
    }
    pub fn keyboard(&self, w: &gtk::Window, active: bool) {
        let mode = if active { 2 } else { 0 };
        unsafe { (self.keyboard)(w.as_ptr(), mode) };
        println!("{} keyboard={mode}", w.title().unwrap_or_default());
    }
    pub fn shift(&self, w: &gtk::Window, right: bool) {
        unsafe { (self.margin)(w.as_ptr(), LEFT, if right { 440 } else { 100 }) }
    }
}

pub fn pill(width: i32, height: i32) -> Region {
    let radius = f64::from(height) / 2.;
    let rows: Vec<_> = (0..height)
        .map(|y| {
            let dy = f64::from(y) + 0.5 - radius;
            let inset = (radius - (radius * radius - dy * dy).sqrt()).round() as i32;
            RectangleInt::new(inset, y, width - 2 * inset, 1)
        })
        .collect();
    Region::create_rectangles(&rows)
}

#[test]
fn corners_pass_through() {
    let region = pill(600, 60);
    assert!(region.contains_point(300, 1));
    assert!(region.contains_point(0, 30));
    assert!(!region.contains_point(4, 4));
    assert!(!region.contains_point(595, 55));
}

// Only used synchronously on mapped GDK Wayland windows on the GTK thread.
struct Surface(gdk::Window);
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_wayland_window_get_wl_surface(w: *mut gdk::ffi::GdkWindow) -> *mut c_void;
    fn gdk_wayland_display_get_wl_display(d: *mut gdk::ffi::GdkDisplay) -> *mut c_void;
}
impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        unsafe {
            let ptr = NonNull::new(gdk_wayland_display_get_wl_display(
                self.0.display().as_ptr(),
            ))
            .ok_or(HandleError::Unavailable)?;
            Ok(DisplayHandle::borrow_raw(
                WaylandDisplayHandle::new(ptr).into(),
            ))
        }
    }
}
impl HasWindowHandle for Surface {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        unsafe {
            let ptr = NonNull::new(gdk_wayland_window_get_wl_surface(self.0.as_ptr()))
                .ok_or(HandleError::Unavailable)?;
            Ok(WindowHandle::borrow_raw(
                WaylandWindowHandle::new(ptr).into(),
            ))
        }
    }
}

pub fn blur(w: &gtk::Window, enable: bool) -> bool {
    let Some(window) = w.window() else {
        return false;
    };
    let surface = Surface(window);
    let width = w.allocated_width() as u32;
    let height = w.allocated_height() as u32;
    let result = if enable {
        apply_wayland_blur(
            &surface,
            Some(RoundedRect {
                width,
                height,
                radius: height / 2,
            }),
        )
    } else {
        clear_wayland_blur(&surface)
    };
    println!("blur={enable} {width}x{height} {result:?}");
    enable && result.is_ok()
}
