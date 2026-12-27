use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::core::GUID;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::autostart;
use crate::icons::Icons;
use crate::log;
use crate::power::{self, PowerPlan};
use crate::tray_ui::{self, TrayUi};

const TRAY_ID: &str = "power-tray";
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const DOUBLE_CLICK_SUPPRESS: Duration = Duration::from_millis(500);

enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

pub fn run() -> Result<()> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .context("create event loop")?;

    let tray_proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if matches!(
            event,
            TrayIconEvent::Click { .. } | TrayIconEvent::DoubleClick { .. }
        ) {
            let _ = tray_proxy.send_event(UserEvent::Tray(event));
        }
    }));

    let menu_proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        let _ = menu_proxy.send_event(UserEvent::Menu(event));
    })));

    let mut app = App::new()?;
    event_loop.run_app(&mut app).context("run event loop")
}

struct App {
    icons: Icons,
    tray: Option<TrayIcon>,
    ui: Option<TrayUi>,
    plans: Vec<PowerPlan>,
    active: Option<GUID>,
    autostart_enabled: bool,
    active_faulted: bool,
    suppress_left_up_until: Option<Instant>,
    next_poll: Instant,
}

impl App {
    fn new() -> Result<Self> {
        Ok(Self {
            icons: Icons::load()?,
            tray: None,
            ui: None,
            plans: Vec::new(),
            active: None,
            autostart_enabled: false,
            active_faulted: false,
            suppress_left_up_until: None,
            next_poll: Instant::now() + POLL_INTERVAL,
        })
    }

    fn start(&mut self) -> Result<()> {
        if self.tray.is_some() {
            return Ok(());
        }

        let plans = power::enumerate().context("enumerate Windows power plans")?;
        let active = match power::active() {
            Ok(guid) => Some(guid),
            Err(error) => {
                log::error("read active power plan", &error);
                None
            }
        };
        let autostart_enabled = autostart::is_enabled();
        let ui = TrayUi::build(&plans, active, autostart_enabled)?;
        let plan = find_plan(&plans, active);
        let tray = TrayIconBuilder::new()
            .with_id(TRAY_ID)
            .with_menu(Box::new(ui.menu.clone()))
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(false)
            .with_tooltip(tray_ui::tooltip(plan.map(|plan| plan.name.as_str())))
            .with_icon(self.icons.for_tier(plan.and_then(|plan| plan.tier)).clone())
            .build()
            .context("create tray icon")?;

        self.plans = plans;
        self.active = active;
        self.autostart_enabled = autostart_enabled;
        self.ui = Some(ui);
        self.tray = Some(tray);
        self.next_poll = Instant::now() + POLL_INTERVAL;
        Ok(())
    }

    fn sync_active(&mut self) {
        let guid = match power::active() {
            Ok(guid) => {
                self.active_faulted = false;
                guid
            }
            Err(error) => {
                if !self.active_faulted {
                    self.active_faulted = true;
                    log::error("read active power plan", &error);
                }
                return;
            }
        };
        if self.active == Some(guid) && self.plans.iter().any(|plan| plan.guid == guid) {
            return;
        }

        self.active = Some(guid);
        if self.plans.iter().any(|plan| plan.guid == guid) {
            if let Some(ui) = &self.ui {
                ui.set_active(Some(guid));
            }
            self.apply_visuals();
        } else {
            self.refresh_all();
        }
    }

    fn refresh_all(&mut self) {
        match power::enumerate() {
            Ok(plans) => self.plans = plans,
            Err(error) => log::error("enumerate power plans", &error),
        }
        match power::active() {
            Ok(guid) => {
                self.active_faulted = false;
                self.active = Some(guid);
            }
            Err(error) => log::error("read active power plan", &error),
        }
        self.autostart_enabled = autostart::is_enabled();
        if let Err(error) = self.rebuild_menu() {
            log::error("rebuild tray menu", &error);
        }
        self.apply_visuals();
    }

    fn open_menu(&mut self) {
        self.refresh_all();
        if let Some(tray) = &self.tray {
            tray.show_menu();
        }
    }

    fn rebuild_menu(&mut self) -> Result<()> {
        let ui = TrayUi::build(&self.plans, self.active, self.autostart_enabled)?;
        if let Some(tray) = &self.tray {
            tray.set_menu(Some(Box::new(ui.menu.clone())));
        }
        self.ui = Some(ui);
        Ok(())
    }

    fn apply_visuals(&self) {
        let Some(tray) = &self.tray else {
            return;
        };
        let plan = find_plan(&self.plans, self.active);
        if let Err(error) = tray.set_icon(Some(
            self.icons.for_tier(plan.and_then(|plan| plan.tier)).clone(),
        )) {
            log::error("update tray icon", &error);
        }
        if let Err(error) =
            tray.set_tooltip(Some(tray_ui::tooltip(plan.map(|plan| plan.name.as_str()))))
        {
            log::error("update tray tooltip", &error);
        }
    }

    fn cycle(&mut self) {
        let active = match power::active() {
            Ok(guid) => Some(guid),
            Err(error) => {
                log::error("read active power plan", &error);
                self.active
            }
        };
        let Some(target) = power::cycle_target(&self.plans, active) else {
            return;
        };
        if let Err(error) = power::set_active(&target) {
            log::error("set active power plan", &error);
        }
        self.sync_active();
    }

    fn select_plan(&mut self, id: &str) {
        let Some(guid) = self.ui.as_ref().and_then(|ui| ui.plan_for(id)) else {
            return;
        };
        if let Err(error) = power::set_active(&guid) {
            log::error("set active power plan", &error);
        }
        self.sync_active();
    }

    fn toggle_autostart(&mut self) {
        let target = !self.autostart_enabled;
        match autostart::set_enabled(target) {
            Ok(()) => {
                self.autostart_enabled = target;
                if let Some(ui) = &self.ui {
                    ui.autostart_item.set_checked(target);
                }
            }
            Err(error) => log::error("update autostart entry", &error),
        }
    }

    fn on_menu_event(&mut self, event_loop: &ActiveEventLoop, event: MenuEvent) {
        match event.id().as_ref() {
            tray_ui::MENU_QUIT => event_loop.exit(),
            tray_ui::MENU_AUTOSTART => self.toggle_autostart(),
            id => self.select_plan(id),
        }
    }

    fn on_tray_event(&mut self, event: TrayIconEvent) {
        match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => {
                if self
                    .suppress_left_up_until
                    .take()
                    .is_some_and(|until| Instant::now() < until)
                {
                    return;
                }
                self.cycle();
            }
            TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                self.suppress_left_up_until = Some(Instant::now() + DOUBLE_CLICK_SUPPRESS);
            }
            TrayIconEvent::Click {
                button: MouseButton::Right,
                button_state: MouseButtonState::Up,
                ..
            } => self.open_menu(),
            _ => {}
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.start() {
            crate::report_startup_failure(&error);
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        _event: WindowEvent,
    ) {
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Tray(event) => self.on_tray_event(event),
            UserEvent::Menu(event) => self.on_menu_event(event_loop, event),
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.tray.is_none() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let now = Instant::now();
        if now >= self.next_poll {
            self.sync_active();
            self.next_poll = now + POLL_INTERVAL;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_poll));
    }
}

fn find_plan(plans: &[PowerPlan], active: Option<GUID>) -> Option<&PowerPlan> {
    let active = active?;
    plans.iter().find(|plan| plan.guid == active)
}
