#![no_std]
#![allow(
    non_upper_case_globals,
    non_camel_case_types,
    non_snake_case,
    dead_code,
    clippy::all,
    improper_ctypes
)]

macro_rules! include_sys_mod {
    ($name:ident, $file:literal) => {
        pub mod $name {
            include!(concat!(env!("OUT_DIR"), "/", $file));
        }
    };
}

include_sys_mod!(fcntl, "fcntl.rs");
include_sys_mod!(unistd, "unistd.rs");
include_sys_mod!(mman, "mman.rs");
include_sys_mod!(shm, "shm.rs");
include_sys_mod!(stat, "stat.rs");
include_sys_mod!(poll, "poll.rs");
include_sys_mod!(time, "time.rs");
include_sys_mod!(errno, "errno.rs");
include_sys_mod!(dirent, "dirent.rs");
include_sys_mod!(futex, "futex.rs");
include_sys_mod!(unit, "unit.rs");
include_sys_mod!(realm, "realm.rs");
include_sys_mod!(channel, "channel.rs");
include_sys_mod!(vbus, "vbus.rs");
include_sys_mod!(mice, "mice.rs");
include_sys_mod!(kbd, "kbd.rs");

#[cfg(feature = "wayland")]
include_sys_mod!(wayland, "wayland.rs");

#[cfg(feature = "egl")]
include_sys_mod!(egl, "egl.rs");
