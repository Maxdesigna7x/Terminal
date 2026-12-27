use glib::translate::{FromGlibPtrNone, ToGlibPtr};
use gtk4::{self as gtk, gdk, glib, pango};
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_long, c_void};
use std::path::Path;

#[repr(C)]
struct GdkRgba {
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
}

type SpawnCallback = unsafe extern "C" fn(*mut c_void, i32, *mut c_void, *mut c_void);

unsafe extern "C" {
    fn vte_terminal_new() -> *mut gtk::ffi::GtkWidget;
    fn vte_terminal_spawn_async(
        terminal: *mut c_void,
        pty_flags: c_int,
        working_directory: *const c_char,
        argv: *const *const c_char,
        envv: *const *const c_char,
        spawn_flags: c_int,
        child_setup: *const c_void,
        child_setup_data: *mut c_void,
        child_setup_data_destroy: *const c_void,
        timeout: c_int,
        cancellable: *mut c_void,
        callback: Option<SpawnCallback>,
        user_data: *mut c_void,
    );
    fn vte_terminal_feed_child(terminal: *mut c_void, text: *const c_char, length: isize);
    fn vte_terminal_copy_clipboard_format(terminal: *mut c_void, format: c_int);
    fn vte_terminal_paste_clipboard(terminal: *mut c_void);
    fn vte_terminal_set_font(
        terminal: *mut c_void,
        font_desc: *const pango::ffi::PangoFontDescription,
    );
    fn vte_terminal_set_font_scale(terminal: *mut c_void, scale: c_double);
    fn vte_terminal_get_font_scale(terminal: *mut c_void) -> c_double;
    fn vte_terminal_set_audible_bell(terminal: *mut c_void, is_audible: c_int);
    fn vte_terminal_set_scroll_on_output(terminal: *mut c_void, scroll: c_int);
    fn vte_terminal_set_scroll_on_keystroke(terminal: *mut c_void, scroll: c_int);
    fn vte_terminal_set_scrollback_lines(terminal: *mut c_void, lines: c_long);
    fn vte_terminal_set_cursor_blink_mode(terminal: *mut c_void, mode: c_int);
    fn vte_terminal_set_colors(
        terminal: *mut c_void,
        foreground: *const GdkRgba,
        background: *const GdkRgba,
        palette: *const GdkRgba,
        palette_size: usize,
    );
    fn vte_terminal_set_color_cursor(terminal: *mut c_void, cursor_background: *const GdkRgba);
    fn vte_terminal_get_has_selection(terminal: *mut c_void) -> c_int;
    fn vte_terminal_get_pty(terminal: *mut c_void) -> *mut c_void;
    fn vte_pty_get_fd(pty: *mut c_void) -> c_int;
}

const VTE_FORMAT_TEXT: c_int = 1;
const VTE_CURSOR_BLINK_OFF: c_int = 2;
const G_SPAWN_SEARCH_PATH: c_int = 1 << 2;

#[derive(Clone)]
pub struct Terminal {
    widget: gtk::Widget,
}

fn rgba(r: u8, g: u8, b: u8) -> GdkRgba {
    GdkRgba {
        red: r as f32 / 255.0,
        green: g as f32 / 255.0,
        blue: b as f32 / 255.0,
        alpha: 1.0,
    }
}

unsafe extern "C" fn on_spawn(
    _terminal: *mut c_void,
    pid: i32,
    _error: *mut c_void,
    user_data: *mut c_void,
) {
    if user_data.is_null() {
        return;
    }
    let cb = unsafe { Box::from_raw(user_data as *mut Box<dyn FnOnce(i32)>) };
    cb(pid);
}

impl Terminal {
    pub fn new() -> Self {
        let ptr = unsafe { vte_terminal_new() };
        let widget = unsafe { gtk::Widget::from_glib_none(ptr) };
        let term = Self { widget };
        term.apply_theme();
        term
    }

    pub fn widget(&self) -> &gtk::Widget {
        &self.widget
    }

    fn raw(&self) -> *mut c_void {
        use glib::object::ObjectType;
        self.widget.as_ptr() as *mut c_void
    }

    fn apply_theme(&self) {
        let fg = rgba(0xf0, 0xf0, 0xf0);
        let bg = rgba(0x18, 0x18, 0x18);
        let cursor = rgba(0xff, 0xff, 0xff);
        let palette = [
            rgba(0x28, 0x28, 0x2a), // black
            rgba(0xe0, 0x6c, 0x75), // red
            rgba(0x98, 0xc3, 0x79), // green
            rgba(0xe5, 0xc0, 0x7b), // yellow
            rgba(0x61, 0xaf, 0xef), // blue
            rgba(0xc6, 0x78, 0xdd), // magenta
            rgba(0x56, 0xb6, 0xc2), // cyan
            rgba(0xd4, 0xd4, 0xd8), // white
            rgba(0x5c, 0x63, 0x70), // bright black
            rgba(0xf4, 0x70, 0x67), // bright red
            rgba(0xa8, 0xd8, 0x86), // bright green
            rgba(0xf0, 0xd1, 0x8a), // bright yellow
            rgba(0x79, 0xc0, 0xff), // bright blue
            rgba(0xd2, 0xa8, 0xff), // bright magenta
            rgba(0x76, 0xd6, 0xe2), // bright cyan
            rgba(0xff, 0xff, 0xff), // bright white
        ];

        let font = pango::FontDescription::from_string("Adwaita Mono 11");
        unsafe {
            vte_terminal_set_colors(self.raw(), &fg, &bg, palette.as_ptr(), palette.len());
            vte_terminal_set_color_cursor(self.raw(), &cursor);
            vte_terminal_set_font(self.raw(), font.to_glib_none().0);
            vte_terminal_set_audible_bell(self.raw(), 0);
            vte_terminal_set_scroll_on_output(self.raw(), 0);
            vte_terminal_set_scroll_on_keystroke(self.raw(), 1);
            vte_terminal_set_scrollback_lines(self.raw(), 10_000);
            vte_terminal_set_cursor_blink_mode(self.raw(), VTE_CURSOR_BLINK_OFF);
        }
    }

    pub fn spawn(
        &self,
        cwd: Option<&Path>,
        command: &[std::ffi::OsString],
        on_pid: impl FnOnce(i32) + 'static,
    ) {
        use std::os::unix::ffi::OsStrExt;
        let fallback = [std::env::var_os("SHELL").unwrap_or_else(|| "/bin/bash".into())];
        let args = if command.is_empty() {
            &fallback[..]
        } else {
            command
        };
        let strings: Vec<_> = args
            .iter()
            .map(|s| CString::new(s.as_bytes()).expect("invalid argument"))
            .collect();
        let mut argv: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
        argv.push(std::ptr::null());
        let cwd_c = cwd
            .and_then(|p| p.to_str())
            .and_then(|s| CString::new(s).ok());
        let cwd_ptr = cwd_c
            .as_ref()
            .map(|c| c.as_ptr())
            .unwrap_or(std::ptr::null());

        let boxed: Box<Box<dyn FnOnce(i32)>> = Box::new(Box::new(on_pid));
        let user_data = Box::into_raw(boxed) as *mut c_void;

        unsafe {
            vte_terminal_spawn_async(
                self.raw(),
                0,
                cwd_ptr,
                argv.as_ptr(),
                std::ptr::null(),
                G_SPAWN_SEARCH_PATH,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                -1,
                std::ptr::null_mut(),
                Some(on_spawn),
                user_data,
            );
        }
    }

    pub fn copy(&self) {
        unsafe {
            vte_terminal_copy_clipboard_format(self.raw(), VTE_FORMAT_TEXT);
        }
    }

    pub fn paste(&self) {
        unsafe {
            vte_terminal_paste_clipboard(self.raw());
        }
    }

    pub fn send_interrupt(&self) {
        let etx = [0x03u8];
        unsafe {
            vte_terminal_feed_child(self.raw(), etx.as_ptr() as *const c_char, 1);
        }
    }

    #[allow(dead_code)]
    pub fn has_selection(&self) -> bool {
        unsafe { vte_terminal_get_has_selection(self.raw()) != 0 }
    }

    pub fn zoom_by(&self, delta: f64) {
        unsafe {
            let cur = vte_terminal_get_font_scale(self.raw());
            let next = clamp_font_scale(cur, delta);
            vte_terminal_set_font_scale(self.raw(), next);
        }
    }

    pub fn pty_fd(&self) -> Option<c_int> {
        unsafe {
            let pty = vte_terminal_get_pty(self.raw());
            if pty.is_null() {
                return None;
            }
            let fd = vte_pty_get_fd(pty);
            if fd >= 0 { Some(fd) } else { None }
        }
    }

    pub fn connect_child_exited(&self, cb: impl Fn() + 'static) {
        use gtk::prelude::ObjectExt;
        self.widget.connect_local("child-exited", false, move |_| {
            cb();
            None
        });
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabState {
    Idle,
    Running,
    Password,
}

/// Inspect the PTY master fd to determine whether a foreground command is running
/// or waiting for password input (ICANON on, ECHO off).
pub fn inspect_pty_state(fd: c_int, shell_pid: i32) -> (TabState, Option<i32>) {
    if fd < 0 || shell_pid <= 0 {
        return (TabState::Idle, None);
    }

    let fg_pgid = unsafe { libc::tcgetpgrp(fd) };
    let running = fg_pgid > 0 && fg_pgid != shell_pid;

    let mut termios: libc::termios = unsafe { std::mem::zeroed() };
    let got_attr = unsafe { libc::tcgetattr(fd, &mut termios) == 0 };
    if got_attr {
        let echo_off = (termios.c_lflag & libc::ECHO) == 0;
        let canonical = (termios.c_lflag & libc::ICANON) != 0;
        if running && echo_off && canonical {
            return (TabState::Password, Some(fg_pgid));
        }
    }

    if running {
        (TabState::Running, Some(fg_pgid))
    } else {
        (TabState::Idle, Some(shell_pid))
    }
}

pub fn comm_of(pid: i32) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let raw = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let name = raw.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.chars().take(14).collect())
    }
}

pub fn cwd_of(pid: i32) -> Option<std::path::PathBuf> {
    if pid <= 0 {
        return None;
    }
    let path = CString::new(format!("/proc/{pid}/cwd")).ok()?;
    let mut buf = [0u8; 4096];
    let n = unsafe {
        libc::readlink(
            path.as_ptr(),
            buf.as_mut_ptr() as *mut c_char,
            buf.len() - 1,
        )
    };
    if n <= 0 {
        return None;
    }
    buf[n as usize] = 0;
    let s = unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) }
        .to_str()
        .ok()?;
    Some(std::path::PathBuf::from(s))
}

pub(crate) fn clamp_font_scale(cur: f64, delta: f64) -> f64 {
    if delta == 0.0 {
        1.0
    } else {
        (cur + delta).clamp(0.6, 2.5)
    }
}

// Keep gdk imported cleanly in case needed later
#[allow(dead_code)]
fn _gdk_anchor(_: &gdk::Display) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn rgba_normalizes_channels_with_opaque_alpha() {
        let c = rgba(0xff, 0x00, 0x80);
        assert!((c.red - 1.0).abs() < 1e-6);
        assert!((c.green - 0.0).abs() < 1e-6);
        assert!((c.blue - (128.0 / 255.0)).abs() < 1e-6);
        assert!((c.alpha - 1.0).abs() < 1e-6);
    }

    #[test]
    fn clamp_font_scale_resets_and_enforces_bounds() {
        assert_eq!(clamp_font_scale(1.4, 0.0), 1.0);
        assert!((clamp_font_scale(1.0, 0.1) - 1.1).abs() < 1e-9);
        assert_eq!(clamp_font_scale(0.6, -0.5), 0.6);
        assert_eq!(clamp_font_scale(2.5, 0.5), 2.5);
    }

    #[test]
    fn inspect_pty_state_handles_invalid_inputs_safely() {
        assert_eq!(inspect_pty_state(-1, 100), (TabState::Idle, None));
        assert_eq!(inspect_pty_state(0, -1), (TabState::Idle, None));
        assert_eq!(inspect_pty_state(0, 0), (TabState::Idle, None));
    }

    #[test]
    fn comm_and_cwd_of_current_process_succeed_and_reject_invalid_pids() {
        let self_pid = std::process::id() as i32;
        let comm = comm_of(self_pid).expect("current process has /proc/pid/comm");
        assert!(!comm.is_empty());
        assert!(comm.chars().count() <= 14);

        let cwd = cwd_of(self_pid).expect("current process has /proc/pid/cwd");
        assert_eq!(cwd, std::env::current_dir().expect("current_dir"));

        assert_eq!(comm_of(-1), None);
        assert_eq!(comm_of(0), None);
        assert_eq!(cwd_of(-1), None);
        assert_eq!(cwd_of(0), None);
    }

    /// Headless micro-benchmark of the 250 ms PTY poll helpers (`comm_of` + `cwd_of`).
    #[test]
    #[ignore]
    fn bench_poll_helpers() {
        let pid = std::process::id() as i32;
        let iters = 2_000u32;

        let t0 = Instant::now();
        for _ in 0..iters {
            let _ = std::hint::black_box(comm_of(pid));
        }
        let comm_us = t0.elapsed().as_secs_f64() * 1e6 / f64::from(iters);

        let t0 = Instant::now();
        for _ in 0..iters {
            let _ = std::hint::black_box(cwd_of(pid));
        }
        let cwd_us = t0.elapsed().as_secs_f64() * 1e6 / f64::from(iters);

        println!("comm_of(self) avg ({iters} iters): {comm_us:.2} us");
        println!("cwd_of(self)  avg ({iters} iters): {cwd_us:.2} us");
    }
}
