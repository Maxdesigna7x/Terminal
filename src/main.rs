mod icons;
mod vte;

use gtk4::{self as gtk, Orientation::Horizontal, gdk, glib, prelude::*};
use icons::button;
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use vte::{TabState, Terminal};

struct Tab {
    id: u64,
    term: Terminal,
    wrap: gtk::Box,
    chip: gtk::Box,
    dot: gtk::Box,
    num_label: gtk::Label,
    proc_label: gtk::Label,
    close_btn: gtk::Button,
    shell_pid: Rc<Cell<i32>>,
    state: Cell<TabState>,
    last_proc: RefCell<String>,
}

struct App {
    win: gtk::Window,
    tabs_box: gtk::Box,
    stack: gtk::Stack,
    tabs: RefCell<Vec<Rc<Tab>>>,
    active_id: Cell<u64>,
    next_id: Cell<u64>,
    loop_: glib::MainLoop,
}

impl App {
    fn active_tab(&self) -> Option<Rc<Tab>> {
        let id = self.active_id.get();
        self.tabs.borrow().iter().find(|t| t.id == id).cloned()
    }

    fn current_cwd(&self) -> Option<PathBuf> {
        let tab = self.active_tab()?;
        let shell_pid = tab.shell_pid.get();
        let pid = tab
            .term
            .pty_fd()
            .and_then(|fd| vte::inspect_pty_state(fd, shell_pid).1)
            .unwrap_or(shell_pid);
        vte::cwd_of(pid).or_else(|| vte::cwd_of(shell_pid))
    }

    fn renumber_tabs(&self) {
        for (idx, tab) in self.tabs.borrow().iter().enumerate() {
            tab.num_label.set_text(&format!("{:02}", idx + 1));
        }
    }

    fn select_tab(&self, id: u64) {
        self.active_id.set(id);
        let name = format!("t{id}");
        self.stack.set_visible_child_name(&name);
        for tab in self.tabs.borrow().iter() {
            let active = tab.id == id;
            tab.dot.set_visible(active);
            tab.proc_label.set_visible(active);
            tab.close_btn.set_visible(active);
            if active {
                tab.chip.add_css_class("active");
                tab.term.widget().grab_focus();
            } else {
                tab.chip.remove_css_class("active");
            }
        }
    }

    fn select_index(&self, index: usize) {
        let id = self.tabs.borrow().get(index).map(|t| t.id);
        if let Some(id) = id {
            self.select_tab(id);
        }
    }

    fn cycle_tab(&self, step: isize) {
        let tabs = self.tabs.borrow();
        if tabs.len() < 2 {
            return;
        }
        let cur = tabs
            .iter()
            .position(|t| t.id == self.active_id.get())
            .unwrap_or(0);
        let next = next_tab_index(cur, tabs.len(), step);
        let next_id = tabs[next].id;
        drop(tabs);
        self.select_tab(next_id);
    }

    fn add_tab(self: &Rc<Self>, cwd: Option<PathBuf>, command: &[std::ffi::OsString]) {
        let id = self.next_id.get();
        self.next_id.set(id + 1);

        let term = Terminal::new();
        term.widget().set_hexpand(true);
        term.widget().set_vexpand(true);

        let wrap = gtk::Box::new(gtk::Orientation::Vertical, 0);
        wrap.add_css_class("term-wrap");
        wrap.append(term.widget());

        let chip = gtk::Box::new(Horizontal, 7);
        chip.add_css_class("tab-chip");
        chip.set_valign(gtk::Align::Center);
        chip.set_tooltip_text(Some("Normal"));

        let dot = gtk::Box::new(Horizontal, 0);
        dot.add_css_class("tab-dot");
        dot.set_valign(gtk::Align::Center);
        chip.append(&dot);

        let num_label = gtk::Label::new(Some("01"));
        num_label.add_css_class("tab-num");
        chip.append(&num_label);

        let default_shell = std::env::var("SHELL")
            .ok()
            .and_then(|s| s.rsplit('/').next().map(str::to_owned))
            .unwrap_or_else(|| "bash".to_string());
        let proc_label = gtk::Label::new(Some(&default_shell));
        proc_label.add_css_class("tab-proc");
        chip.append(&proc_label);

        let close_btn = gtk::Button::builder()
            .focus_on_click(false)
            .tooltip_text("Cerrar pestaña")
            .child(&icons::icon("close-mini", 11))
            .build();
        close_btn.add_css_class("tab-close");
        close_btn.set_valign(gtk::Align::Center);
        let app_close = self.clone();
        close_btn.connect_clicked(move |_| app_close.close_tab(id));
        chip.append(&close_btn);

        // Left-click selects the tab.
        let left_click = gtk::GestureClick::new();
        left_click.set_button(1);
        let app_click = self.clone();
        left_click.connect_released(move |_, _, _, _| app_click.select_tab(id));
        chip.add_controller(left_click);

        // Middle-click anywhere on the chip also closes the tab.
        let mid = gtk::GestureClick::new();
        mid.set_button(2);
        let app_mid = self.clone();
        mid.connect_released(move |_, _, _, _| app_mid.close_tab(id));
        chip.add_controller(mid);

        let shell_pid = Rc::new(Cell::new(-1));
        let pid_slot = shell_pid.clone();
        term.spawn(cwd.as_deref(), command, move |pid| {
            pid_slot.set(pid);
        });

        let app_exit = self.clone();
        term.connect_child_exited(move || {
            app_exit.close_tab(id);
        });

        let name = format!("t{id}");
        self.stack.add_named(&wrap, Some(&name));
        self.tabs_box.append(&chip);

        let tab = Rc::new(Tab {
            id,
            term,
            wrap,
            chip,
            dot,
            num_label,
            proc_label,
            close_btn,
            shell_pid,
            state: Cell::new(TabState::Idle),
            last_proc: RefCell::new(default_shell),
        });
        self.tabs.borrow_mut().push(tab);
        self.renumber_tabs();
        self.select_tab(id);
    }

    fn close_tab(&self, id: u64) {
        let mut tabs = self.tabs.borrow_mut();
        let Some(pos) = tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let removed = tabs.remove(pos);
        self.tabs_box.remove(&removed.chip);
        self.stack.remove(&removed.wrap);

        if tabs.is_empty() {
            drop(tabs);
            self.win.close();
            return;
        }

        let need_select = self.active_id.get() == id;
        let fallback = tabs[pos.min(tabs.len() - 1)].id;
        drop(tabs);
        self.renumber_tabs();
        if need_select {
            self.select_tab(fallback);
        }
    }

    fn poll_states(&self) {
        for tab in self.tabs.borrow().iter() {
            let shell_pid = tab.shell_pid.get();
            let (next_state, fg_pid) = tab
                .term
                .pty_fd()
                .map(|fd| vte::inspect_pty_state(fd, shell_pid))
                .unwrap_or((TabState::Idle, None));
            if let Some(pid) = fg_pid.or((shell_pid > 0).then_some(shell_pid))
                && let Some(comm) = vte::comm_of(pid)
                && *tab.last_proc.borrow() != comm
            {
                tab.proc_label.set_text(&comm);
                *tab.last_proc.borrow_mut() = comm;
            }
            if tab.state.replace(next_state) != next_state {
                tab.chip.remove_css_class("running");
                tab.chip.remove_css_class("password");
                match next_state {
                    TabState::Idle => tab.chip.set_tooltip_text(Some("Normal")),
                    TabState::Running => {
                        tab.chip.add_css_class("running");
                        tab.chip.set_tooltip_text(Some("Ejecutando"));
                    }
                    TabState::Password => {
                        tab.chip.add_css_class("password");
                        tab.chip.set_tooltip_text(Some("Esperando contraseña"));
                    }
                }
            }
        }
    }
}

fn build(initial_dir: Option<PathBuf>, command: &[std::ffi::OsString]) -> Rc<App> {
    let win = gtk::Window::builder()
        .title("Terminal")
        .default_width(820)
        .default_height(520)
        .decorated(true)
        .build();

    let bar = gtk::CenterBox::new();
    bar.add_css_class("bar");

    let left = gtk::Box::new(Horizontal, 2);
    let add_btn = button("add", "Nueva pestaña (Ctrl+T)");
    let tabs_box = gtk::Box::new(Horizontal, 4);
    tabs_box.add_css_class("tabs");
    tabs_box.set_valign(gtk::Align::Center);
    left.append(&add_btn);
    left.append(&tabs_box);
    bar.set_start_widget(Some(&left));

    let right = gtk::Box::new(Horizontal, 2);
    let min_btn = button("min", "Minimizar");
    let max_btn = button("max", "Maximizar");
    let close_btn = button("close", "Cerrar");
    right.append(&min_btn);
    right.append(&max_btn);
    right.append(&close_btn);
    bar.set_end_widget(Some(&right));

    let handle = gtk::WindowHandle::new();
    handle.set_child(Some(&bar));
    win.set_titlebar(Some(&handle));

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::None);
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    win.set_child(Some(&stack));

    let loop_ = glib::MainLoop::new(None, false);
    let app = Rc::new(App {
        win: win.clone(),
        tabs_box,
        stack,
        tabs: RefCell::new(Vec::new()),
        active_id: Cell::new(0),
        next_id: Cell::new(1),
        loop_: loop_.clone(),
    });

    // Window controls
    let w = win.clone();
    min_btn.connect_clicked(move |_| w.minimize());
    let w = win.clone();
    max_btn.connect_clicked(move |_| {
        if w.is_maximized() {
            w.unmaximize();
        } else {
            w.maximize();
        }
    });
    let w = win.clone();
    close_btn.connect_clicked(move |_| w.close());

    let l = loop_.clone();
    win.connect_close_request(move |w| {
        w.set_visible(false);
        l.quit();
        glib::Propagation::Proceed
    });

    // Add tab button
    let a = app.clone();
    add_btn.connect_clicked(move |_| {
        let cwd = a.current_cwd();
        a.add_tab(cwd, &[]);
    });

    // Capture-phase shortcuts so Ctrl+C / Ctrl+V / Ctrl+Q override VTE defaults cleanly.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let a = app.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        use gdk::Key as K;
        let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
        let alt = mods.contains(gdk::ModifierType::ALT_MASK);

        if ctrl && !alt {
            match key {
                K::c | K::C => {
                    if let Some(tab) = a.active_tab() {
                        tab.term.copy();
                    }
                    return glib::Propagation::Stop;
                }
                K::v | K::V => {
                    if let Some(tab) = a.active_tab() {
                        tab.term.paste();
                    }
                    return glib::Propagation::Stop;
                }
                K::q | K::Q => {
                    if let Some(tab) = a.active_tab() {
                        tab.term.send_interrupt();
                    }
                    return glib::Propagation::Stop;
                }
                K::t | K::T => {
                    let cwd = a.current_cwd();
                    a.add_tab(cwd, &[]);
                    return glib::Propagation::Stop;
                }
                K::w | K::W => {
                    a.close_tab(a.active_id.get());
                    return glib::Propagation::Stop;
                }
                K::Tab | K::ISO_Left_Tab => {
                    a.cycle_tab(if shift { -1 } else { 1 });
                    return glib::Propagation::Stop;
                }
                K::plus | K::equal | K::KP_Add => {
                    if let Some(tab) = a.active_tab() {
                        tab.term.zoom_by(0.1);
                    }
                    return glib::Propagation::Stop;
                }
                K::minus | K::KP_Subtract => {
                    if let Some(tab) = a.active_tab() {
                        tab.term.zoom_by(-0.1);
                    }
                    return glib::Propagation::Stop;
                }
                K::_0 | K::KP_0 => {
                    if let Some(tab) = a.active_tab() {
                        tab.term.zoom_by(0.0);
                    }
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
        } else if alt && !ctrl {
            let idx = match key {
                K::_1 => Some(0),
                K::_2 => Some(1),
                K::_3 => Some(2),
                K::_4 => Some(3),
                K::_5 => Some(4),
                K::_6 => Some(5),
                K::_7 => Some(6),
                K::_8 => Some(7),
                K::_9 => Some(8),
                _ => None,
            };
            if let Some(i) = idx {
                a.select_index(i);
                return glib::Propagation::Stop;
            }
        }

        glib::Propagation::Proceed
    });
    win.add_controller(keys);

    // Lightweight 250ms PTY status poll (idle / running / password prompt).
    let weak = Rc::downgrade(&app);
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let Some(a) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        a.poll_states();
        glib::ControlFlow::Continue
    });

    app.add_tab(
        initial_dir.or_else(|| std::env::current_dir().ok()),
        command,
    );
    app
}

#[derive(Debug, PartialEq, Eq)]
struct LaunchArgs {
    bench: bool,
    initial_dir: Option<PathBuf>,
    command: Vec<std::ffi::OsString>,
}

fn next_tab_index(cur: usize, len: usize, step: isize) -> usize {
    if len == 0 {
        return 0;
    }
    ((cur as isize + step).rem_euclid(len as isize)) as usize
}

fn parse_args<I>(args: I) -> Result<LaunchArgs, &'static str>
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    let mut bench = false;
    let mut initial_dir: Option<PathBuf> = None;
    let mut command = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "-e" || arg == "--" || arg == "--execute" {
            command.extend(args);
            if command.is_empty() && arg != "--" {
                return Err("term: falta el comando");
            }
            break;
        } else if arg == "--bench" {
            bench = true;
        } else if arg == "--working-directory" || arg == "-d" {
            if let Some(dir) = args.next() {
                initial_dir = Some(PathBuf::from(dir));
            }
        } else if let Some(s) = arg
            .to_str()
            .and_then(|s| s.strip_prefix("--working-directory="))
        {
            initial_dir = Some(PathBuf::from(s));
        } else if initial_dir.is_none() {
            let p = PathBuf::from(&arg);
            if p.is_dir() {
                initial_dir = Some(p);
            }
        }
    }
    Ok(LaunchArgs {
        bench,
        initial_dir,
        command,
    })
}

fn main() {
    let t = Instant::now();
    let LaunchArgs {
        bench,
        initial_dir,
        command,
    } = match parse_args(std::env::args_os().skip(1)) {
        Ok(parsed) => parsed,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };

    // SAFETY: called before GTK or any threads are initialized.
    if std::env::var_os("GSK_RENDERER").is_none() {
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") }
    }
    glib::set_prgname(Some("term"));
    glib::set_application_name("Terminal");
    gtk::init().expect("Se requiere una sesión gráfica");

    let css = gtk::CssProvider::new();
    css.load_from_data(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let app = build(initial_dir, &command);
    if bench {
        let a = app.clone();
        app.win.connect_realize(move |w| {
            let a = a.clone();
            w.frame_clock().unwrap().connect_after_paint(move |_| {
                println!("{:.2}", t.elapsed().as_secs_f64() * 1000.);
                let a = a.clone();
                glib::idle_add_local_full(glib::Priority::HIGH, move || {
                    a.win.close();
                    glib::ControlFlow::Break
                });
            });
        });
    }

    app.win.present();
    app.loop_.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn os(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn parse_args_handles_working_directory_and_execute() {
        let parsed = parse_args(os(&[
            "--working-directory=/tmp",
            "-e",
            "bash",
            "-c",
            "echo hola mundo",
        ]))
        .expect("valid args");
        assert!(!parsed.bench);
        assert_eq!(parsed.initial_dir, Some(PathBuf::from("/tmp")));
        assert_eq!(parsed.command, os(&["bash", "-c", "echo hola mundo"]));
    }

    #[test]
    fn parse_args_handles_short_dir_bench_and_double_dash() {
        let parsed = parse_args(os(&["--bench", "-d", "/var/tmp", "--", "top", "-d", "1"]))
            .expect("valid args");
        assert!(parsed.bench);
        assert_eq!(parsed.initial_dir, Some(PathBuf::from("/var/tmp")));
        assert_eq!(parsed.command, os(&["top", "-d", "1"]));
    }

    #[test]
    fn parse_args_rejects_empty_execute_flag() {
        assert!(parse_args(os(&["-e"])).is_err());
        assert!(parse_args(os(&["--execute"])).is_err());
        let ok = parse_args(os(&["--"])).expect("bare -- is allowed");
        assert!(ok.command.is_empty());
    }

    #[test]
    fn next_tab_index_wraps_in_both_directions() {
        assert_eq!(next_tab_index(0, 3, 1), 1);
        assert_eq!(next_tab_index(2, 3, 1), 0);
        assert_eq!(next_tab_index(0, 3, -1), 2);
        assert_eq!(next_tab_index(0, 0, 1), 0);
    }

    #[test]
    fn embedded_css_is_non_empty_and_balanced() {
        let css = include_str!("style.css");
        assert!(!css.trim().is_empty());
        let opens = css.chars().filter(|&c| c == '{').count();
        let closes = css.chars().filter(|&c| c == '}').count();
        assert_eq!(opens, closes, "CSS braces must be balanced");
    }
}
