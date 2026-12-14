//! Wayland-EGL context wrapper implementing Slint's [`OpenGLInterface`] for the
//! FemtoVG OpenGL renderer.

use core::ffi::{CStr, c_void};
use core::ptr;
use std::error::Error;
use std::num::NonZeroU32;

use slint::platform::femtovg_renderer::OpenGLInterface;
use vespera_sys::egl;
use vespera_sys::wayland as wl;

const EGL_NO_DISPLAY: egl::EGLDisplay = ptr::null_mut();
const EGL_NO_SURFACE: egl::EGLSurface = ptr::null_mut();
const EGL_NO_CONTEXT: egl::EGLContext = ptr::null_mut();

pub struct WaylandEglContext {
    egl_window: *mut egl::wl_egl_window,
    egl_display: egl::EGLDisplay,
    egl_surface: egl::EGLSurface,
    egl_context: egl::EGLContext,
}

impl WaylandEglContext {
    /// Creates a `wl_egl_window`, initializes EGL on the given Wayland display,
    /// creates an OpenGL ES 2.0 (or fallback Desktop OpenGL) context with an
    /// 8-bit stencil buffer (required by FemtoVG), and makes it current.
    pub unsafe fn new(
        wl_display: *mut wl::wl_display,
        wl_surface: *mut wl::wl_surface,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let w = width.max(1) as i32;
        let h = height.max(1) as i32;

        let egl_window = unsafe { egl::wl_egl_window_create(wl_surface as *mut egl::wl_surface, w, h) };
        if egl_window.is_null() {
            return Err("EGL: wl_egl_window_create failed".into());
        }

        let egl_display = unsafe { egl::eglGetDisplay(wl_display as egl::EGLNativeDisplayType) };
        if egl_display == EGL_NO_DISPLAY {
            unsafe { egl::wl_egl_window_destroy(egl_window) };
            return Err(format!("EGL: eglGetDisplay failed (err=0x{:x})", unsafe { egl::eglGetError() }));
        }

        let mut major: egl::EGLint = 0;
        let mut minor: egl::EGLint = 0;
        if unsafe { egl::eglInitialize(egl_display, &mut major, &mut minor) } != egl::EGL_TRUE {
            let err = unsafe { egl::eglGetError() };
            unsafe { egl::wl_egl_window_destroy(egl_window) };
            return Err(format!("EGL: eglInitialize failed (err=0x{err:x})"));
        }

        // Prefer OpenGL ES 2.0 (FemtoVG's native GLSL #version 100 target),
        // falling back to Desktop OpenGL if GLES 2 is unavailable.
        let (config, egl_context) = match unsafe { Self::create_gles2_context(egl_display) } {
            Ok(pair) => pair,
            Err(gles_err) => match unsafe { Self::create_desktop_gl_context(egl_display) } {
                Ok(pair) => pair,
                Err(gl_err) => {
                    unsafe {
                        egl::eglTerminate(egl_display);
                        egl::wl_egl_window_destroy(egl_window);
                    }
                    return Err(format!(
                        "EGL: failed to create GLES2 ({gles_err}) or Desktop GL ({gl_err}) context"
                    ));
                }
            },
        };

        let egl_surface = unsafe {
            egl::eglCreateWindowSurface(
                egl_display,
                config,
                egl_window as egl::EGLNativeWindowType,
                ptr::null(),
            )
        };
        if egl_surface == EGL_NO_SURFACE {
            let err = unsafe { egl::eglGetError() };
            unsafe {
                egl::eglDestroyContext(egl_display, egl_context);
                egl::eglTerminate(egl_display);
                egl::wl_egl_window_destroy(egl_window);
            }
            return Err(format!("EGL: eglCreateWindowSurface failed (err=0x{err:x})"));
        }

        if unsafe { egl::eglMakeCurrent(egl_display, egl_surface, egl_surface, egl_context) }
            != egl::EGL_TRUE
        {
            let err = unsafe { egl::eglGetError() };
            unsafe {
                egl::eglDestroySurface(egl_display, egl_surface);
                egl::eglDestroyContext(egl_display, egl_context);
                egl::eglTerminate(egl_display);
                egl::wl_egl_window_destroy(egl_window);
            }
            return Err(format!("EGL: eglMakeCurrent failed (err=0x{err:x})"));
        }

        // Best-effort vsync; ignore if the driver does not support swap intervals.
        unsafe {
            egl::eglSwapInterval(egl_display, 1);
        }

        // Sanity-check GL proc resolution before handing off to FemtoVG.
        let create_shader = unsafe { egl::eglGetProcAddress(c"glCreateShader".as_ptr()) };
        if create_shader.is_none() {
            unsafe {
                egl::eglMakeCurrent(egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
                egl::eglDestroySurface(egl_display, egl_surface);
                egl::eglDestroyContext(egl_display, egl_context);
                egl::eglTerminate(egl_display);
                egl::wl_egl_window_destroy(egl_window);
            }
            return Err("EGL: eglGetProcAddress(\"glCreateShader\") returned NULL".into());
        }

        Ok(Self {
            egl_window,
            egl_display,
            egl_surface,
            egl_context,
        })
    }

    unsafe fn choose_config(
        egl_display: egl::EGLDisplay,
        renderable_type: u32,
        alpha_size: i32,
    ) -> Option<egl::EGLConfig> {
        let attribs: [egl::EGLint; 17] = [
            egl::EGL_SURFACE_TYPE as egl::EGLint,
            egl::EGL_WINDOW_BIT as egl::EGLint,
            egl::EGL_RENDERABLE_TYPE as egl::EGLint,
            renderable_type as egl::EGLint,
            egl::EGL_RED_SIZE as egl::EGLint,
            8,
            egl::EGL_GREEN_SIZE as egl::EGLint,
            8,
            egl::EGL_BLUE_SIZE as egl::EGLint,
            8,
            egl::EGL_ALPHA_SIZE as egl::EGLint,
            alpha_size,
            egl::EGL_STENCIL_SIZE as egl::EGLint,
            8,
            egl::EGL_DEPTH_SIZE as egl::EGLint,
            0,
            egl::EGL_NONE as egl::EGLint,
        ];

        let mut config: egl::EGLConfig = ptr::null_mut();
        let mut num_configs: egl::EGLint = 0;
        let ok = unsafe {
            egl::eglChooseConfig(egl_display, attribs.as_ptr(), &mut config, 1, &mut num_configs)
        };
        if ok == egl::EGL_TRUE && num_configs >= 1 && !config.is_null() {
            Some(config)
        } else {
            None
        }
    }

    unsafe fn create_gles2_context(
        egl_display: egl::EGLDisplay,
    ) -> Result<(egl::EGLConfig, egl::EGLContext), String> {
        if unsafe { egl::eglBindAPI(egl::EGL_OPENGL_ES_API) } != egl::EGL_TRUE {
            return Err(format!("eglBindAPI(GLES) err=0x{:x}", unsafe { egl::eglGetError() }));
        }

        let config = unsafe { Self::choose_config(egl_display, egl::EGL_OPENGL_ES2_BIT, 8) }
            .or_else(|| unsafe { Self::choose_config(egl_display, egl::EGL_OPENGL_ES2_BIT, 0) })
            .ok_or_else(|| format!("eglChooseConfig(GLES2) err=0x{:x}", unsafe { egl::eglGetError() }))?;

        let ctx_attribs: [egl::EGLint; 3] = [
            egl::EGL_CONTEXT_CLIENT_VERSION as egl::EGLint,
            2,
            egl::EGL_NONE as egl::EGLint,
        ];
        let ctx = unsafe {
            egl::eglCreateContext(egl_display, config, EGL_NO_CONTEXT, ctx_attribs.as_ptr())
        };
        if ctx == EGL_NO_CONTEXT {
            return Err(format!("eglCreateContext(GLES2) err=0x{:x}", unsafe { egl::eglGetError() }));
        }
        Ok((config, ctx))
    }

    unsafe fn create_desktop_gl_context(
        egl_display: egl::EGLDisplay,
    ) -> Result<(egl::EGLConfig, egl::EGLContext), String> {
        if unsafe { egl::eglBindAPI(egl::EGL_OPENGL_API) } != egl::EGL_TRUE {
            return Err(format!("eglBindAPI(GL) err=0x{:x}", unsafe { egl::eglGetError() }));
        }

        let config = unsafe { Self::choose_config(egl_display, egl::EGL_OPENGL_BIT, 8) }
            .or_else(|| unsafe { Self::choose_config(egl_display, egl::EGL_OPENGL_BIT, 0) })
            .ok_or_else(|| format!("eglChooseConfig(GL) err=0x{:x}", unsafe { egl::eglGetError() }))?;

        let ctx = unsafe { egl::eglCreateContext(egl_display, config, EGL_NO_CONTEXT, ptr::null()) };
        if ctx == EGL_NO_CONTEXT {
            return Err(format!("eglCreateContext(GL) err=0x{:x}", unsafe { egl::eglGetError() }));
        }
        Ok((config, ctx))
    }
}

unsafe impl OpenGLInterface for WaylandEglContext {
    fn ensure_current(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        if unsafe { egl::eglGetCurrentContext() } == self.egl_context {
            return Ok(());
        }
        let ok = unsafe {
            egl::eglMakeCurrent(
                self.egl_display,
                self.egl_surface,
                self.egl_surface,
                self.egl_context,
            )
        };
        if ok == egl::EGL_TRUE {
            Ok(())
        } else {
            let err = unsafe { egl::eglGetError() };
            Err(format!("EGL: eglMakeCurrent failed (err=0x{err:x})").into())
        }
    }

    fn swap_buffers(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        let ok = unsafe { egl::eglSwapBuffers(self.egl_display, self.egl_surface) };
        if ok == egl::EGL_TRUE {
            Ok(())
        } else {
            let err = unsafe { egl::eglGetError() };
            Err(format!("EGL: eglSwapBuffers failed (err=0x{err:x})").into())
        }
    }

    fn resize(
        &self,
        width: NonZeroU32,
        height: NonZeroU32,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        unsafe {
            egl::wl_egl_window_resize(
                self.egl_window,
                width.get() as i32,
                height.get() as i32,
                0,
                0,
            );
        }
        Ok(())
    }

    fn get_proc_address(&self, name: &CStr) -> *const c_void {
        unsafe { egl::eglGetProcAddress(name.as_ptr()) }
            .map_or(ptr::null(), |f| f as *const c_void)
    }
}

impl Drop for WaylandEglContext {
    fn drop(&mut self) {
        unsafe {
            if self.egl_display != EGL_NO_DISPLAY {
                egl::eglMakeCurrent(
                    self.egl_display,
                    EGL_NO_SURFACE,
                    EGL_NO_SURFACE,
                    EGL_NO_CONTEXT,
                );
                if self.egl_surface != EGL_NO_SURFACE {
                    egl::eglDestroySurface(self.egl_display, self.egl_surface);
                }
                if self.egl_context != EGL_NO_CONTEXT {
                    egl::eglDestroyContext(self.egl_display, self.egl_context);
                }
                egl::eglTerminate(self.egl_display);
            }
            if !self.egl_window.is_null() {
                egl::wl_egl_window_destroy(self.egl_window);
            }
        }
    }
}
