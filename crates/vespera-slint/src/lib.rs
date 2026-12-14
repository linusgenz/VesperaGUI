mod egl_context;
mod keymap;
mod wl_client;

use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr;
use std::cell::{Cell, RefCell};
use std::ffi::CString;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::fontique_010::fontique;
use slint::platform::femtovg_renderer::FemtoVGRenderer;
use slint::platform::{Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PhysicalSize, PlatformError, WindowSize};
use vespera_sys::wayland as wl;
use vespera_sys::{poll, unistd};

use crate::egl_context::WaylandEglContext;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

const MOD_SHIFT: u32 = 1 << 0;
const MOD_LOCK: u32 = 1 << 1;

/// Configuration for the primary VesperaOS Wayland window.
#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub title: String,
    pub app_id: String,
    pub width: u32,
    pub height: u32,
}

impl WindowConfig {
    pub fn new(
        title: impl Into<String>,
        app_id: impl Into<String>,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            title: title.into(),
            app_id: app_id.into(),
            width,
            height,
        }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Vespera App".to_string(),
            app_id: "dev.vespera.app".to_string(),
            width: 800,
            height: 600,
        }
    }
}

/// Register the default UI font (`Inter.ttf`) into Slint's fontique collection.
pub fn register_default_fonts() {
    let font_bytes: Vec<u8> = include_bytes!("../assets/Inter.ttf").to_vec();
    let blob = fontique::Blob::new(Arc::new(font_bytes));

    let mut collection = slint::fontique_010::shared_collection();
    let registered = collection.register_fonts(blob, None);
    if let Some(&(family_id, _)) = registered.first() {
        for generic in fontique::GenericFamily::all() {
            collection.set_generic_families(*generic, std::iter::once(family_id));
        }
    }
}

/// One-call setup for a VesperaOS Slint application: sets up the Wayland +
/// OpenGL (FemtoVG) platform backend and registers default fonts.
pub fn init(config: WindowConfig) -> Result<(), PlatformError> {
    let platform = VesperaPlatform::with_config(config);
    slint::platform::set_platform(Box::new(platform))
        .map_err(|e| PlatformError::Other(format!("Failed to set Slint platform: {e}")))?;
    register_default_fonts();
    Ok(())
}

// ---------------------------------------------------------------------------
// Slint WindowAdapter backed by FemtoVG OpenGL renderer
// ---------------------------------------------------------------------------

struct VesperaWindowAdapter {
    window: slint::Window,
    renderer: FemtoVGRenderer,
    size: Cell<PhysicalSize>,
    needs_redraw: Cell<bool>,
}

impl VesperaWindowAdapter {
    fn new(renderer: FemtoVGRenderer, initial_size: PhysicalSize) -> Rc<Self> {
        Rc::new_cyclic(|weak: &Weak<Self>| Self {
            window: slint::Window::new(weak.clone()),
            renderer,
            size: Cell::new(initial_size),
            needs_redraw: Cell::new(true),
        })
    }

    fn set_physical_size(&self, size: PhysicalSize) {
        self.size.set(size);
        let sf = self.window.scale_factor();
        let logical = size.to_logical(sf);
        self.window.dispatch_event(WindowEvent::Resized { size: logical });
        self.needs_redraw.set(true);
    }

    fn has_pending_redraw(&self) -> bool {
        self.needs_redraw.get()
    }

    fn render_if_needed(&self) {
        let needs = self.needs_redraw.replace(false);
        if needs || self.window.has_active_animations() {
            if let Err(err) = self.renderer.render() {
                eprintln!("[vespera-slint] FemtoVG render failed: {err}");
            }
        }
    }
}

impl WindowAdapter for VesperaWindowAdapter {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn size(&self) -> PhysicalSize {
        self.size.get()
    }

    fn set_size(&self, size: WindowSize) {
        let sf = self.window.scale_factor();
        self.set_physical_size(size.to_physical(sf));
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn request_redraw(&self) {
        self.needs_redraw.set(true);
    }
}

// ---------------------------------------------------------------------------
// Wayland client state (heap-pinned, single UI thread)
// ---------------------------------------------------------------------------

struct WaylandState {
    display: *mut wl::wl_display,
    registry: *mut wl::wl_registry,
    compositor: *mut wl::wl_compositor,
    wm_base: *mut wl::xdg_wm_base,
    seat: *mut wl::wl_seat,
    pointer: *mut wl::wl_pointer,
    keyboard: *mut wl::wl_keyboard,

    surface: *mut wl::wl_surface,
    xdg_surface: *mut wl::xdg_surface,
    xdg_toplevel: *mut wl::xdg_toplevel,

    slint_window: Option<Rc<VesperaWindowAdapter>>,

    width: u32,
    height: u32,
    pending_width: u32,
    pending_height: u32,
    configured: bool,
    running: bool,

    pointer_pos: LogicalPosition,
    mods_depressed: u32,
    mods_locked: u32,
}

impl WaylandState {
    fn new(display: *mut wl::wl_display, width: u32, height: u32) -> Box<Self> {
        Box::new(Self {
            display,
            registry: ptr::null_mut(),
            compositor: ptr::null_mut(),
            wm_base: ptr::null_mut(),
            seat: ptr::null_mut(),
            pointer: ptr::null_mut(),
            keyboard: ptr::null_mut(),
            surface: ptr::null_mut(),
            xdg_surface: ptr::null_mut(),
            xdg_toplevel: ptr::null_mut(),
            slint_window: None,
            width,
            height,
            pending_width: 0,
            pending_height: 0,
            configured: false,
            running: true,
            pointer_pos: LogicalPosition::new(0.0, 0.0),
            mods_depressed: 0,
            mods_locked: 0,
        })
    }

    fn render_and_commit(&mut self) {
        if !self.configured || self.surface.is_null() {
            return;
        }
        let Some(win) = self.slint_window.clone() else {
            return;
        };

        win.render_if_needed();
    }
}

impl Drop for WaylandState {
    fn drop(&mut self) {
        // Drop the Slint window adapter (and its FemtoVG canvas + EGL context +
        // wl_egl_window) BEFORE destroying the underlying wl_surface and wl_display.
        self.slint_window = None;
        unsafe {
            if !self.xdg_toplevel.is_null() {
                wl_client::xdg_toplevel_destroy(self.xdg_toplevel);
            }
            if !self.xdg_surface.is_null() {
                wl_client::xdg_surface_destroy(self.xdg_surface);
            }
            if !self.surface.is_null() {
                wl_client::wl_surface_destroy(self.surface);
            }
            if !self.pointer.is_null() {
                wl_client::wl_pointer_release(self.pointer);
            }
            if !self.keyboard.is_null() {
                wl_client::wl_keyboard_release(self.keyboard);
            }
            if !self.seat.is_null() {
                wl::wl_proxy_destroy(self.seat as *mut wl::wl_proxy);
            }
            if !self.wm_base.is_null() {
                wl_client::xdg_wm_base_destroy(self.wm_base);
            }
            if !self.compositor.is_null() {
                wl::wl_proxy_destroy(self.compositor as *mut wl::wl_proxy);
            }
            if !self.registry.is_null() {
                wl::wl_proxy_destroy(self.registry as *mut wl::wl_proxy);
            }
            if !self.display.is_null() {
                wl::wl_display_disconnect(self.display);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Wayland C listener callbacks
// ---------------------------------------------------------------------------

unsafe extern "C" fn on_wm_base_ping(
    _data: *mut c_void,
    wm_base: *mut wl::xdg_wm_base,
    serial: u32,
) {
    unsafe { wl_client::xdg_wm_base_pong(wm_base, serial) };
}

static WM_BASE_LISTENER: wl::xdg_wm_base_listener = wl::xdg_wm_base_listener {
    ping: Some(on_wm_base_ping),
};

unsafe extern "C" fn on_xdg_surface_configure(
    data: *mut c_void,
    xdg_surface: *mut wl::xdg_surface,
    serial: u32,
) {
    unsafe { wl_client::xdg_surface_ack_configure(xdg_surface, serial) };
    let state = unsafe { &mut *(data as *mut WaylandState) };

    let mut size_changed = false;
    if state.pending_width > 0 && state.pending_height > 0 {
        if state.pending_width != state.width || state.pending_height != state.height {
            state.width = state.pending_width;
            state.height = state.pending_height;
            size_changed = true;
        }
        state.pending_width = 0;
        state.pending_height = 0;
    }

    let first = !state.configured;
    state.configured = true;

    if let Some(win) = state.slint_window.as_ref() {
        if size_changed || first {
            win.set_physical_size(PhysicalSize::new(state.width, state.height));
        }
    }
}

static XDG_SURFACE_LISTENER: wl::xdg_surface_listener = wl::xdg_surface_listener {
    configure: Some(on_xdg_surface_configure),
};

unsafe extern "C" fn on_toplevel_configure(
    data: *mut c_void,
    _toplevel: *mut wl::xdg_toplevel,
    width: i32,
    height: i32,
    _states: *mut wl::wl_array,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    if width > 0 && height > 0 {
        state.pending_width = width as u32;
        state.pending_height = height as u32;
    }
}

unsafe extern "C" fn on_toplevel_close(data: *mut c_void, _toplevel: *mut wl::xdg_toplevel) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    state.running = false;
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::CloseRequested);
    }
}

unsafe extern "C" fn on_toplevel_configure_bounds(
    _data: *mut c_void,
    _toplevel: *mut wl::xdg_toplevel,
    _width: i32,
    _height: i32,
) {
}

unsafe extern "C" fn on_toplevel_wm_capabilities(
    _data: *mut c_void,
    _toplevel: *mut wl::xdg_toplevel,
    _caps: *mut wl::wl_array,
) {
}

static TOPLEVEL_LISTENER: wl::xdg_toplevel_listener = wl::xdg_toplevel_listener {
    configure: Some(on_toplevel_configure),
    close: Some(on_toplevel_close),
    configure_bounds: Some(on_toplevel_configure_bounds),
    wm_capabilities: Some(on_toplevel_wm_capabilities),
};

// --- Pointer ---

#[inline]
fn wl_fixed_to_f32(v: wl::wl_fixed_t) -> f32 {
    (v as f32) / 256.0
}

unsafe extern "C" fn on_pointer_enter(
    data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _serial: u32,
    _surface: *mut wl::wl_surface,
    sx: wl::wl_fixed_t,
    sy: wl::wl_fixed_t,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    let pos = LogicalPosition::new(wl_fixed_to_f32(sx), wl_fixed_to_f32(sy));
    state.pointer_pos = pos;
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::PointerMoved { position: pos });
    }
}

unsafe extern "C" fn on_pointer_leave(
    data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _serial: u32,
    _surface: *mut wl::wl_surface,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::PointerExited);
    }
}

unsafe extern "C" fn on_pointer_motion(
    data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _time: u32,
    sx: wl::wl_fixed_t,
    sy: wl::wl_fixed_t,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    let pos = LogicalPosition::new(wl_fixed_to_f32(sx), wl_fixed_to_f32(sy));
    state.pointer_pos = pos;
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::PointerMoved { position: pos });
    }
}

unsafe extern "C" fn on_pointer_button(
    data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _serial: u32,
    _time: u32,
    button: u32,
    btn_state: u32,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    let btn = match button {
        BTN_LEFT => PointerEventButton::Left,
        BTN_RIGHT => PointerEventButton::Right,
        BTN_MIDDLE => PointerEventButton::Middle,
        _ => PointerEventButton::Other,
    };
    let position = state.pointer_pos;
    if let Some(win) = state.slint_window.as_ref() {
        if btn_state == wl::wl_pointer_button_state_WL_POINTER_BUTTON_STATE_PRESSED {
            win.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button: btn });
        } else {
            win.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button: btn });
        }
    }
}

unsafe extern "C" fn on_pointer_axis(
    data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _time: u32,
    axis: u32,
    value: wl::wl_fixed_t,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    let delta = wl_fixed_to_f32(value) * 3.0;
    let (dx, dy) = if axis == wl::wl_pointer_axis_WL_POINTER_AXIS_HORIZONTAL_SCROLL {
        (-delta, 0.0)
    } else {
        (0.0, -delta)
    };
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::PointerScrolled {
            position: state.pointer_pos,
            delta_x: dx,
            delta_y: dy,
        });
    }
}

unsafe extern "C" fn on_pointer_frame(_data: *mut c_void, _pointer: *mut wl::wl_pointer) {}
unsafe extern "C" fn on_pointer_axis_source(
    _data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _src: u32,
) {
}
unsafe extern "C" fn on_pointer_axis_stop(
    _data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _time: u32,
    _axis: u32,
) {
}
unsafe extern "C" fn on_pointer_axis_discrete(
    _data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _axis: u32,
    _discrete: i32,
) {
}
unsafe extern "C" fn on_pointer_axis_value120(
    _data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _axis: u32,
    _val120: i32,
) {
}
unsafe extern "C" fn on_pointer_axis_relative_direction(
    _data: *mut c_void,
    _pointer: *mut wl::wl_pointer,
    _axis: u32,
    _dir: u32,
) {
}

static POINTER_LISTENER: wl::wl_pointer_listener = wl::wl_pointer_listener {
    enter: Some(on_pointer_enter),
    leave: Some(on_pointer_leave),
    motion: Some(on_pointer_motion),
    button: Some(on_pointer_button),
    axis: Some(on_pointer_axis),
    frame: Some(on_pointer_frame),
    axis_source: Some(on_pointer_axis_source),
    axis_stop: Some(on_pointer_axis_stop),
    axis_discrete: Some(on_pointer_axis_discrete),
    axis_value120: Some(on_pointer_axis_value120),
    axis_relative_direction: Some(on_pointer_axis_relative_direction),
    warp: None,
};

// --- Keyboard ---

unsafe extern "C" fn on_keyboard_keymap(
    _data: *mut c_void,
    _kbd: *mut wl::wl_keyboard,
    _format: u32,
    fd: i32,
    _size: u32,
) {
    if fd >= 0 {
        unsafe { unistd::close(fd) };
    }
}

unsafe extern "C" fn on_keyboard_enter(
    data: *mut c_void,
    _kbd: *mut wl::wl_keyboard,
    _serial: u32,
    _surface: *mut wl::wl_surface,
    _keys: *mut wl::wl_array,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
    }
}

unsafe extern "C" fn on_keyboard_leave(
    data: *mut c_void,
    _kbd: *mut wl::wl_keyboard,
    _serial: u32,
    _surface: *mut wl::wl_surface,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    if let Some(win) = state.slint_window.as_ref() {
        win.window().dispatch_event(WindowEvent::WindowActiveChanged(false));
    }
}

unsafe extern "C" fn on_keyboard_key(
    data: *mut c_void,
    _kbd: *mut wl::wl_keyboard,
    _serial: u32,
    _time: u32,
    key: u32,
    key_state: u32,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    let shift = (state.mods_depressed & MOD_SHIFT) != 0;
    let caps = (state.mods_locked & MOD_LOCK) != 0;

    if let Some(text) = keymap::evdev_to_slint_key(key, shift, caps) {
        if let Some(win) = state.slint_window.as_ref() {
            if key_state == wl::wl_keyboard_key_state_WL_KEYBOARD_KEY_STATE_PRESSED {
                win.window().dispatch_event(WindowEvent::KeyPressed { text });
            } else {
                win.window().dispatch_event(WindowEvent::KeyReleased { text });
            }
        }
    }
}

unsafe extern "C" fn on_keyboard_modifiers(
    data: *mut c_void,
    _kbd: *mut wl::wl_keyboard,
    _serial: u32,
    mods_depressed: u32,
    _mods_latched: u32,
    mods_locked: u32,
    _group: u32,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    state.mods_depressed = mods_depressed;
    state.mods_locked = mods_locked;
}

unsafe extern "C" fn on_keyboard_repeat_info(
    _data: *mut c_void,
    _kbd: *mut wl::wl_keyboard,
    _rate: i32,
    _delay: i32,
) {
}

static KEYBOARD_LISTENER: wl::wl_keyboard_listener = wl::wl_keyboard_listener {
    keymap: Some(on_keyboard_keymap),
    enter: Some(on_keyboard_enter),
    leave: Some(on_keyboard_leave),
    key: Some(on_keyboard_key),
    modifiers: Some(on_keyboard_modifiers),
    repeat_info: Some(on_keyboard_repeat_info),
};

// --- Seat & Registry ---

unsafe extern "C" fn on_seat_capabilities(
    data: *mut c_void,
    seat: *mut wl::wl_seat,
    caps: u32,
) {
    let state = unsafe { &mut *(data as *mut WaylandState) };
    if (caps & wl::wl_seat_capability_WL_SEAT_CAPABILITY_POINTER) != 0 && state.pointer.is_null() {
        let ptr = unsafe { wl_client::wl_seat_get_pointer(seat) };
        if !ptr.is_null() {
            unsafe {
                wl::wl_proxy_add_listener(
                    ptr as *mut wl::wl_proxy,
                    &POINTER_LISTENER as *const wl::wl_pointer_listener
                        as *mut Option<unsafe extern "C" fn()>,
                    data,
                );
            }
            state.pointer = ptr;
        }
    }
    if (caps & wl::wl_seat_capability_WL_SEAT_CAPABILITY_KEYBOARD) != 0 && state.keyboard.is_null()
    {
        let kbd = unsafe { wl_client::wl_seat_get_keyboard(seat) };
        if !kbd.is_null() {
            unsafe {
                wl::wl_proxy_add_listener(
                    kbd as *mut wl::wl_proxy,
                    &KEYBOARD_LISTENER as *const wl::wl_keyboard_listener
                        as *mut Option<unsafe extern "C" fn()>,
                    data,
                );
            }
            state.keyboard = kbd;
        }
    }
}

unsafe extern "C" fn on_seat_name(
    _data: *mut c_void,
    _seat: *mut wl::wl_seat,
    _name: *const c_char,
) {
}

static SEAT_LISTENER: wl::wl_seat_listener = wl::wl_seat_listener {
    capabilities: Some(on_seat_capabilities),
    name: Some(on_seat_name),
};

unsafe extern "C" fn on_registry_global(
    data: *mut c_void,
    registry: *mut wl::wl_registry,
    name: u32,
    interface: *const c_char,
    version: u32,
) {
    if interface.is_null() {
        return;
    }
    let state = unsafe { &mut *(data as *mut WaylandState) };
    let iface = unsafe { CStr::from_ptr(interface) }.to_bytes();

    if iface == b"wl_compositor" {
        let v = version.min(4);
        state.compositor = unsafe {
            wl_client::wl_registry_bind(registry, name, &wl::wl_compositor_interface, v)
                as *mut wl::wl_compositor
        };
    } else if iface == b"xdg_wm_base" {
        let v = version.min(3);
        state.wm_base = unsafe {
            wl_client::wl_registry_bind(registry, name, &wl::xdg_wm_base_interface, v)
                as *mut wl::xdg_wm_base
        };
        if !state.wm_base.is_null() {
            unsafe {
                wl::wl_proxy_add_listener(
                    state.wm_base as *mut wl::wl_proxy,
                    &WM_BASE_LISTENER as *const wl::xdg_wm_base_listener
                        as *mut Option<unsafe extern "C" fn()>,
                    data,
                );
            }
        }
    } else if iface == b"wl_seat" {
        let v = version.min(5);
        state.seat = unsafe {
            wl_client::wl_registry_bind(registry, name, &wl::wl_seat_interface, v)
                as *mut wl::wl_seat
        };
        if !state.seat.is_null() {
            unsafe {
                wl::wl_proxy_add_listener(
                    state.seat as *mut wl::wl_proxy,
                    &SEAT_LISTENER as *const wl::wl_seat_listener
                        as *mut Option<unsafe extern "C" fn()>,
                    data,
                );
            }
        }
    }
}

unsafe extern "C" fn on_registry_global_remove(
    _data: *mut c_void,
    _registry: *mut wl::wl_registry,
    _name: u32,
) {
}

static REGISTRY_LISTENER: wl::wl_registry_listener = wl::wl_registry_listener {
    global: Some(on_registry_global),
    global_remove: Some(on_registry_global_remove),
};

// ---------------------------------------------------------------------------
// Slint Platform implementation
// ---------------------------------------------------------------------------

pub struct VesperaPlatform {
    start_time: Instant,
    config: RefCell<WindowConfig>,
    state: Cell<*mut WaylandState>,
}

impl VesperaPlatform {
    pub fn new() -> Self {
        Self::with_config(WindowConfig::default())
    }

    pub fn with_config(config: WindowConfig) -> Self {
        Self {
            start_time: Instant::now(),
            config: RefCell::new(config),
            state: Cell::new(ptr::null_mut()),
        }
    }

    pub fn set_next_window_size(&self, width: u32, height: u32) {
        let mut cfg = self.config.borrow_mut();
        cfg.width = width;
        cfg.height = height;
    }

    pub fn set_next_window_title(&self, title: impl Into<String>) {
        self.config.borrow_mut().title = title.into();
    }
}

impl Default for VesperaPlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VesperaPlatform {
    fn drop(&mut self) {
        let ptr = self.state.replace(ptr::null_mut());
        if !ptr.is_null() {
            unsafe {
                drop(Box::from_raw(ptr));
            }
        }
    }
}

impl Platform for VesperaPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let cfg = self.config.borrow().clone();

        let display = unsafe { wl::wl_display_connect(ptr::null()) };
        if display.is_null() {
            return Err(PlatformError::Other(
                "Wayland: wl_display_connect failed (is crepusculum running / WAYLAND_DISPLAY set?)".into(),
            ));
        }

        let state_box = WaylandState::new(display, cfg.width, cfg.height);
        let state_ptr = Box::into_raw(state_box);
        self.state.set(state_ptr);

        unsafe {
            let state = &mut *state_ptr;
            state.registry = wl_client::wl_display_get_registry(display);
            if state.registry.is_null() {
                return Err(PlatformError::Other("Wayland: wl_display_get_registry failed".into()));
            }
            wl::wl_proxy_add_listener(
                state.registry as *mut wl::wl_proxy,
                &REGISTRY_LISTENER as *const wl::wl_registry_listener
                    as *mut Option<unsafe extern "C" fn()>,
                state_ptr as *mut c_void,
            );

            // Roundtrip 1: discover globals (compositor, xdg_wm_base, seat).
            wl::wl_display_roundtrip(display);
            // Roundtrip 2: receive seat capabilities & bind pointer/keyboard.
            wl::wl_display_roundtrip(display);

            if state.compositor.is_null() || state.wm_base.is_null() {
                return Err(PlatformError::Other(
                    "Wayland: compositor missing required globals (wl_compositor/xdg_wm_base)".into(),
                ));
            }

            state.surface = wl_client::wl_compositor_create_surface(state.compositor);
            state.xdg_surface = wl_client::xdg_wm_base_get_xdg_surface(state.wm_base, state.surface);
            wl::wl_proxy_add_listener(
                state.xdg_surface as *mut wl::wl_proxy,
                &XDG_SURFACE_LISTENER as *const wl::xdg_surface_listener
                    as *mut Option<unsafe extern "C" fn()>,
                state_ptr as *mut c_void,
            );

            state.xdg_toplevel = wl_client::xdg_surface_get_toplevel(state.xdg_surface);
            wl::wl_proxy_add_listener(
                state.xdg_toplevel as *mut wl::wl_proxy,
                &TOPLEVEL_LISTENER as *const wl::xdg_toplevel_listener
                    as *mut Option<unsafe extern "C" fn()>,
                state_ptr as *mut c_void,
            );

            if let Ok(title_c) = CString::new(cfg.title.as_str()) {
                wl_client::xdg_toplevel_set_title(state.xdg_toplevel, title_c.as_ptr());
            }
            if let Ok(app_id_c) = CString::new(cfg.app_id.as_str()) {
                wl_client::xdg_toplevel_set_app_id(state.xdg_toplevel, app_id_c.as_ptr());
            }

            // Initial empty commit to complete xdg_surface::configure before creating EGL surface.
            wl_client::wl_surface_commit(state.surface);
            wl::wl_display_roundtrip(display);
            while !state.configured {
                if wl::wl_display_dispatch(display) < 0 {
                    return Err(PlatformError::Other(
                        "Wayland: disconnected before initial xdg_surface::configure".into(),
                    ));
                }
            }

            let egl_context =
                WaylandEglContext::new(display, state.surface, state.width, state.height)
                    .map_err(PlatformError::Other)?;

            let renderer = FemtoVGRenderer::new(egl_context)?;
            let slint_window =
                VesperaWindowAdapter::new(renderer, PhysicalSize::new(state.width, state.height));
            state.slint_window = Some(slint_window.clone());

            Ok(slint_window as Rc<dyn WindowAdapter>)
        }
    }

    fn duration_since_start(&self) -> Duration {
        self.start_time.elapsed()
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        let state_ptr = self.state.get();
        if state_ptr.is_null() {
            return Err(PlatformError::Other("Wayland platform not initialized".into()));
        }

        let display = unsafe { (*state_ptr).display };
        let wl_fd = unsafe { wl::wl_display_get_fd(display) };

        loop {
            unsafe {
                while wl::wl_display_dispatch_pending(display) > 0 {}

                if !(*state_ptr).running {
                    break;
                }

                slint::platform::update_timers_and_animations();
                (*state_ptr).render_and_commit();
                wl::wl_display_flush(display);

                if !(*state_ptr).running {
                    break;
                }

                while wl::wl_display_prepare_read(display) != 0 {
                    if wl::wl_display_dispatch_pending(display) < 0 {
                        (*state_ptr).running = false;
                        break;
                    }
                }
                if !(*state_ptr).running {
                    wl::wl_display_cancel_read(display);
                    break;
                }

                wl::wl_display_flush(display);

                let has_anims = (*state_ptr)
                    .slint_window
                    .as_ref()
                    .is_some_and(|w| w.window().has_active_animations());
                let pending_redraw = (*state_ptr)
                    .slint_window
                    .as_ref()
                    .is_some_and(|w| w.has_pending_redraw());

                let timer_ms: Option<c_int> = slint::platform::duration_until_next_timer_update()
                    .map(|d| d.as_millis().min(c_int::MAX as u128) as c_int);

                let timeout_ms: c_int = match (pending_redraw, has_anims, timer_ms) {
                    (true, _, _) => 0,
                    (false, true, Some(t)) => t.min(16),
                    (false, true, None) => 16,
                    (false, false, Some(t)) => t,
                    (false, false, None) => -1,
                };

                let mut pfd = poll::pollfd {
                    fd: wl_fd,
                    events: poll::POLLIN as i16,
                    revents: 0,
                };
                let pr = poll::poll(&mut pfd, 1, timeout_ms);
                if pr > 0 && (pfd.revents & (poll::POLLIN as i16)) != 0 {
                    if wl::wl_display_read_events(display) < 0 {
                        break;
                    }
                    if wl::wl_display_dispatch_pending(display) < 0 {
                        break;
                    }
                } else {
                    wl::wl_display_cancel_read(display);
                }
            }
        }

        Ok(())
    }
}
