//! El icono junto al reloj de Windows o en la barra de menús de macOS, y los atajos globales. Los dos sistemas exigen que
//! vivan en el hilo principal, así que quien vigila el portapapeles les avisa con `Event`.
use crate::{config, history, shortcuts};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use std::{env, thread};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::WindowId;

pub enum Event {
    /// Hay una copia nueva; con el error, si no se pudo guardar.
    Copied(Option<String>),
    /// Los atajos de la configuración han cambiado.
    Shortcuts(String),
    Open,
    Toggle,
    Quit,
}

struct App {
    history: PathBuf,
    tray: Option<TrayIcon>,
    hotkeys: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    copy_error: Option<String>,
    shortcut_error: Option<String>,
    error: Option<Box<dyn Error>>,
}

/// Pone el icono y atiende hasta que se elige «Dejar de vigilar». `watch` vigila el portapapeles en otro hilo.
pub fn run(history: &Path, watch: impl FnOnce(EventLoopProxy<Event>) + Send + 'static) -> Result<(), Box<dyn Error>> {
    let mut builder = EventLoop::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory); // sin icono en el Dock
    }
    let events = builder.build()?;
    let proxy = events.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = proxy.send_event(if event.id == "quit" { Event::Quit } else { Event::Open });
    })));
    let proxy = events.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {
        // En macOS lo normal es que el clic abra el menú.
        if cfg!(windows)
            && matches!(event, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. })
        {
            let _ = proxy.send_event(Event::Open);
        }
    }));
    let proxy = events.create_proxy();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            let _ = proxy.send_event(Event::Toggle);
        }
    }));
    let proxy = events.create_proxy();
    thread::spawn(move || watch(proxy));
    let proxy = events.create_proxy();
    thread::spawn(move || watch_shortcuts(proxy));

    let mut app = App {
        history: history.into(),
        tray: None,
        hotkeys: None,
        registered: Vec::new(),
        copy_error: None,
        shortcut_error: None,
        error: None,
    };
    events.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

/// La ventana, que es otro proceso, los cambia en la configuración: se mira cada segundo.
fn watch_shortcuts(events: EventLoopProxy<Event>) {
    let mut last = String::new();
    loop {
        // Si no se puede leer, siguen los que había; la ventana ya avisa del error.
        if let Ok(config) = config::load()
            && config.shortcuts != last
        {
            last = config.shortcuts;
            if events.send_event(Event::Shortcuts(last.clone())).is_err() {
                return;
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}

impl App {
    fn show(&mut self) -> Result<(), Box<dyn Error>> {
        let picture: &[u8] = if cfg!(target_os = "macos") {
            include_bytes!("../assets/clipo-symbolic.png")
        } else {
            include_bytes!("../assets/clipo.png")
        };
        let picture = image::load_from_memory(picture)?.into_rgba8();
        let (width, height) = picture.dimensions();
        let icon = Icon::from_rgba(picture.into_raw(), width, height)?;
        let builder = TrayIconBuilder::new().with_tooltip("clipo: vigilando el portapapeles");
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon); // macOS lo recolorea según la barra
        #[cfg(windows)]
        let builder = builder.with_icon(icon).with_menu_on_left_click(false);
        self.tray = Some(builder.build()?);
        self.hotkeys = Some(GlobalHotKeyManager::new()?);
        self.refresh()
    }

    fn refresh(&self) -> Result<(), Box<dyn Error>> {
        let Some(tray) = &self.tray else { return Ok(()) };
        let menu = Menu::new();
        let count = match history::count(&self.history) {
            Ok(1) => "Vigilando · 1 copia".into(),
            Ok(count) => format!("Vigilando · {count} copias"),
            Err(e) => format!("No pude leer el historial: {e}"),
        };
        menu.append(&MenuItem::new(count, false, None))?;
        for error in self.copy_error.iter().chain(&self.shortcut_error) {
            menu.append(&MenuItem::new(error, false, None))?;
        }
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&MenuItem::with_id("open", "Abrir clipo", true, None))?;
        menu.append(&MenuItem::with_id("quit", "Dejar de vigilar", true, None))?;
        tray.set_menu(Some(Box::new(menu)));
        Ok(())
    }

    /// Cambia los atajos. Uno que ya use otro programa no impide poner los demás.
    fn register(&mut self, text: &str) {
        let Some(hotkeys) = &self.hotkeys else { return };
        for old in self.registered.drain(..) {
            let _ = hotkeys.unregister(old);
        }
        self.shortcut_error = None;
        match shortcuts::parse(text) {
            Ok(wanted) => {
                for shortcut in wanted {
                    match hotkeys.register(shortcut) {
                        Ok(()) => self.registered.push(shortcut),
                        Err(e) => self.shortcut_error = Some(format!("No pude poner el atajo {shortcut}: {e}")),
                    }
                }
            }
            Err(e) => self.shortcut_error = Some(e.to_string()),
        }
    }

    fn open_window(&mut self, args: &[&str]) {
        match env::current_exe().and_then(|exe| Command::new(exe).args(args).spawn()) {
            // Se espera aparte para no dejar un zombi.
            Ok(mut window) => drop(thread::spawn(move || window.wait())),
            Err(e) => self.copy_error = Some(format!("No pude abrir la ventana: {e}")),
        }
    }
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.tray.is_none()
            && let Err(e) = self.show()
        {
            self.error = Some(e);
            events.exit();
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: Event) {
        match event {
            Event::Copied(error) => self.copy_error = error,
            Event::Shortcuts(text) => self.register(&text),
            Event::Open => return self.open_window(&[]),
            Event::Toggle => return self.open_window(&["toggle"]),
            Event::Quit => return events.exit(),
        }
        if let Err(e) = self.refresh() {
            eprintln!("clipo: no pude actualizar el menú: {e}");
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
