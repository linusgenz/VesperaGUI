//! Thin unsafe wrappers around libwayland-client's `wl_proxy_marshal_flags`
//! for core Wayland and `xdg-shell` client requests.
//!
//! Wayland's C headers declare these helpers as `static inline` functions,
//! which `bindgen` does not emit into the FFI bindings. Calling
//! `wl_proxy_marshal_flags` directly avoids needing a C cross-compiler during
//! Cargo builds.

use core::ffi::{c_char, c_void};
use core::ptr;
use vespera_sys::wayland as wl;

#[inline]
pub unsafe fn wl_display_get_registry(display: *mut wl::wl_display) -> *mut wl::wl_registry {
    unsafe {
        wl::wl_proxy_marshal_flags(
            display as *mut wl::wl_proxy,
            wl::WL_DISPLAY_GET_REGISTRY,
            &wl::wl_registry_interface,
            wl::wl_proxy_get_version(display as *mut wl::wl_proxy),
            0,
            ptr::null_mut::<c_void>(),
        ) as *mut wl::wl_registry
    }
}

#[inline]
pub unsafe fn wl_registry_bind(
    registry: *mut wl::wl_registry,
    name: u32,
    interface: *const wl::wl_interface,
    version: u32,
) -> *mut c_void {
    unsafe {
        wl::wl_proxy_marshal_flags(
            registry as *mut wl::wl_proxy,
            wl::WL_REGISTRY_BIND,
            interface,
            version,
            0,
            name,
            (*interface).name,
            version,
            ptr::null_mut::<c_void>(),
        ) as *mut c_void
    }
}

#[inline]
pub unsafe fn wl_compositor_create_surface(
    compositor: *mut wl::wl_compositor,
) -> *mut wl::wl_surface {
    unsafe {
        wl::wl_proxy_marshal_flags(
            compositor as *mut wl::wl_proxy,
            wl::WL_COMPOSITOR_CREATE_SURFACE,
            &wl::wl_surface_interface,
            wl::wl_proxy_get_version(compositor as *mut wl::wl_proxy),
            0,
            ptr::null_mut::<c_void>(),
        ) as *mut wl::wl_surface
    }
}

#[inline]
pub unsafe fn wl_surface_commit(surface: *mut wl::wl_surface) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            surface as *mut wl::wl_proxy,
            wl::WL_SURFACE_COMMIT,
            ptr::null(),
            wl::wl_proxy_get_version(surface as *mut wl::wl_proxy),
            0,
        );
    }
}

#[inline]
pub unsafe fn wl_surface_destroy(surface: *mut wl::wl_surface) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            surface as *mut wl::wl_proxy,
            wl::WL_SURFACE_DESTROY,
            ptr::null(),
            wl::wl_proxy_get_version(surface as *mut wl::wl_proxy),
            wl::WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

#[inline]
pub unsafe fn wl_seat_get_pointer(seat: *mut wl::wl_seat) -> *mut wl::wl_pointer {
    unsafe {
        wl::wl_proxy_marshal_flags(
            seat as *mut wl::wl_proxy,
            wl::WL_SEAT_GET_POINTER,
            &wl::wl_pointer_interface,
            wl::wl_proxy_get_version(seat as *mut wl::wl_proxy),
            0,
            ptr::null_mut::<c_void>(),
        ) as *mut wl::wl_pointer
    }
}

#[inline]
pub unsafe fn wl_seat_get_keyboard(seat: *mut wl::wl_seat) -> *mut wl::wl_keyboard {
    unsafe {
        wl::wl_proxy_marshal_flags(
            seat as *mut wl::wl_proxy,
            wl::WL_SEAT_GET_KEYBOARD,
            &wl::wl_keyboard_interface,
            wl::wl_proxy_get_version(seat as *mut wl::wl_proxy),
            0,
            ptr::null_mut::<c_void>(),
        ) as *mut wl::wl_keyboard
    }
}

#[inline]
pub unsafe fn wl_pointer_release(pointer: *mut wl::wl_pointer) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            pointer as *mut wl::wl_proxy,
            wl::WL_POINTER_RELEASE,
            ptr::null(),
            wl::wl_proxy_get_version(pointer as *mut wl::wl_proxy),
            wl::WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

#[inline]
pub unsafe fn wl_keyboard_release(keyboard: *mut wl::wl_keyboard) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            keyboard as *mut wl::wl_proxy,
            wl::WL_KEYBOARD_RELEASE,
            ptr::null(),
            wl::wl_proxy_get_version(keyboard as *mut wl::wl_proxy),
            wl::WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

#[inline]
pub unsafe fn xdg_wm_base_pong(wm_base: *mut wl::xdg_wm_base, serial: u32) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            wm_base as *mut wl::wl_proxy,
            wl::XDG_WM_BASE_PONG,
            ptr::null(),
            wl::wl_proxy_get_version(wm_base as *mut wl::wl_proxy),
            0,
            serial,
        );
    }
}

#[inline]
pub unsafe fn xdg_wm_base_get_xdg_surface(
    wm_base: *mut wl::xdg_wm_base,
    surface: *mut wl::wl_surface,
) -> *mut wl::xdg_surface {
    unsafe {
        wl::wl_proxy_marshal_flags(
            wm_base as *mut wl::wl_proxy,
            wl::XDG_WM_BASE_GET_XDG_SURFACE,
            &wl::xdg_surface_interface,
            wl::wl_proxy_get_version(wm_base as *mut wl::wl_proxy),
            0,
            ptr::null_mut::<c_void>(),
            surface,
        ) as *mut wl::xdg_surface
    }
}

#[inline]
pub unsafe fn xdg_wm_base_destroy(wm_base: *mut wl::xdg_wm_base) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            wm_base as *mut wl::wl_proxy,
            wl::XDG_WM_BASE_DESTROY,
            ptr::null(),
            wl::wl_proxy_get_version(wm_base as *mut wl::wl_proxy),
            wl::WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

#[inline]
pub unsafe fn xdg_surface_get_toplevel(
    xdg_surface: *mut wl::xdg_surface,
) -> *mut wl::xdg_toplevel {
    unsafe {
        wl::wl_proxy_marshal_flags(
            xdg_surface as *mut wl::wl_proxy,
            wl::XDG_SURFACE_GET_TOPLEVEL,
            &wl::xdg_toplevel_interface,
            wl::wl_proxy_get_version(xdg_surface as *mut wl::wl_proxy),
            0,
            ptr::null_mut::<c_void>(),
        ) as *mut wl::xdg_toplevel
    }
}

#[inline]
pub unsafe fn xdg_surface_ack_configure(xdg_surface: *mut wl::xdg_surface, serial: u32) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            xdg_surface as *mut wl::wl_proxy,
            wl::XDG_SURFACE_ACK_CONFIGURE,
            ptr::null(),
            wl::wl_proxy_get_version(xdg_surface as *mut wl::wl_proxy),
            0,
            serial,
        );
    }
}

#[inline]
pub unsafe fn xdg_surface_destroy(xdg_surface: *mut wl::xdg_surface) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            xdg_surface as *mut wl::wl_proxy,
            wl::XDG_SURFACE_DESTROY,
            ptr::null(),
            wl::wl_proxy_get_version(xdg_surface as *mut wl::wl_proxy),
            wl::WL_MARSHAL_FLAG_DESTROY,
        );
    }
}

#[inline]
pub unsafe fn xdg_toplevel_set_title(toplevel: *mut wl::xdg_toplevel, title: *const c_char) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            toplevel as *mut wl::wl_proxy,
            wl::XDG_TOPLEVEL_SET_TITLE,
            ptr::null(),
            wl::wl_proxy_get_version(toplevel as *mut wl::wl_proxy),
            0,
            title,
        );
    }
}

#[inline]
pub unsafe fn xdg_toplevel_set_app_id(toplevel: *mut wl::xdg_toplevel, app_id: *const c_char) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            toplevel as *mut wl::wl_proxy,
            wl::XDG_TOPLEVEL_SET_APP_ID,
            ptr::null(),
            wl::wl_proxy_get_version(toplevel as *mut wl::wl_proxy),
            0,
            app_id,
        );
    }
}

#[inline]
pub unsafe fn xdg_toplevel_destroy(toplevel: *mut wl::xdg_toplevel) {
    unsafe {
        wl::wl_proxy_marshal_flags(
            toplevel as *mut wl::wl_proxy,
            wl::XDG_TOPLEVEL_DESTROY,
            ptr::null(),
            wl::wl_proxy_get_version(toplevel as *mut wl::wl_proxy),
            wl::WL_MARSHAL_FLAG_DESTROY,
        );
    }
}
