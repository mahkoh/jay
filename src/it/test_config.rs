use crate::backend::InputDeviceId;
use crate::ifs::wl_seat::SeatId;
use crate::it::test_error::TestError;
use crate::it::test_error::TestResult;
use crate::tree::OutputNode;
use crate::utils::asyncevent::AsyncEvent;
use crate::utils::copyhashmap::CopyHashMap;
use crate::utils::errorfmt::ErrorFmt;
use crate::utils::markers::JayHash;
use crate::utils::ptr_ext::PtrExt;
use crate::utils::stack::Stack;
use bincode::Options;
use isnt::std_1::primitive::IsntConstPtrExt;
use jay_config::_private::ConfigEntry;
use jay_config::_private::PollableId;
use jay_config::_private::VERSION;
use jay_config::_private::WindowCriterionIpc;
use jay_config::_private::WindowThemeKind;
use jay_config::_private::bincode_ops;
use jay_config::_private::ipc::ClientMessage;
use jay_config::_private::ipc::Response;
use jay_config::_private::ipc::ServerMessage;
use jay_config::Axis;
use jay_config::Direction;
use jay_config::JcContainerTarget;
use jay_config::JcFlattenContainer;
use jay_config::JcRelativeAxis;
use jay_config::Workspace;
use jay_config::client::Client;
use jay_config::client::ClientMatcher;
use jay_config::input::InputDevice;
use jay_config::input::JcFallbackOutputMode;
use jay_config::input::JcWarpTarget;
use jay_config::input::LayerDirection;
use jay_config::input::Seat;
use jay_config::input::Timeline;
use jay_config::keyboard::Keymap;
use jay_config::keyboard::ModifiedKeySym;
use jay_config::logging::LogLevel;
use jay_config::theme::Color;
use jay_config::theme::JcBarPosition;
use jay_config::theme::JcContainerBorders;
use jay_config::theme::colors::Colorable;
use jay_config::theme::sized::BAR_SEPARATOR_WIDTH;
use jay_config::theme::sized::Resizable;
use jay_config::timer::Timer;
use jay_config::video::Connector;
use jay_config::video::DrmDevice;
use jay_config::video::Transform;
use jay_config::window::JcMonoStyle;
use jay_config::window::JcTileState;
use jay_config::window::Window;
use jay_config::window::WindowMatcher;
use jay_config::window::WindowType;
use jay_config::workspace::WorkspaceDisplayOrder;
use jay_config::xwayland::XScalingMode;
use std::cell::Cell;
use std::ops::Deref;
use std::ptr;
use std::rc::Rc;
use std::time::Duration;
use std::time::SystemTime;

pub static TEST_CONFIG_ENTRY: ConfigEntry = ConfigEntry {
    version: VERSION,
    init,
    unref,
    handle_msg,
};

thread_local! {
    static CONFIG: Cell<*const TestConfig> = const { Cell::new(ptr::null()) };
}

pub fn with_test_config<T, F>(f: F) -> T
where
    F: FnOnce(Rc<TestConfig>) -> T,
{
    let tc = Rc::new(TestConfig {
        srv: Cell::new(None),
        responses: Default::default(),
        invoked_shortcuts: Default::default(),
        graphics_initialized: Cell::new(false),
        window_matches: Default::default(),
        client_matches: Default::default(),
        expired_timers: Default::default(),
        timer_expired: Default::default(),
        ready_interests: Default::default(),
        interest_ready: Default::default(),
    });
    let old = CONFIG.get();
    CONFIG.set(tc.deref());
    let res = f(tc.clone());
    CONFIG.set(old);
    res
}

unsafe extern "C" fn init(
    srv_data: *const u8,
    srv_unref: unsafe extern "C" fn(data: *const u8),
    srv_handler: unsafe extern "C" fn(data: *const u8, msg: *const u8, size: usize),
    _msg: *const u8,
    _size: usize,
) -> *const u8 {
    let tc = CONFIG.get();
    assert!(tc.is_not_null());
    unsafe {
        Rc::increment_strong_count(tc);
        {
            let tc = tc.deref();
            tc.srv.set(Some(ServerData {
                srv_data,
                srv_unref,
                srv_handler,
            }));
        }
        tc.cast()
    }
}

unsafe extern "C" fn unref(data: *const u8) {
    unsafe {
        Rc::decrement_strong_count(data.cast::<TestConfig>());
    }
}

unsafe extern "C" fn handle_msg(data: *const u8, msg: *const u8, size: usize) {
    let tc = unsafe { data.cast::<TestConfig>().deref() };
    let msg = unsafe { std::slice::from_raw_parts(msg, size) };
    let res = bincode_ops().deserialize::<ServerMessage>(msg);
    let msg = match res {
        Ok(msg) => msg,
        Err(e) => {
            log::error!("could not deserialize message: {}", ErrorFmt(e));
            return;
        }
    };
    match msg {
        ServerMessage::Configure { .. } => {}
        ServerMessage::Response { response } => {
            tc.responses.push(response);
        }
        ServerMessage::InvokeShortcut { seat, mods, sym } => {
            tc.invoked_shortcuts
                .set((SeatId::from_raw(seat.0 as _), mods | sym), ());
        }
        ServerMessage::InvokeShortcut2 {
            seat,
            unmasked_mods,
            effective_mods,
            sym,
        } => {
            let _ = unmasked_mods;
            tc.invoked_shortcuts
                .set((SeatId::from_raw(seat.0 as _), effective_mods | sym), ());
        }
        ServerMessage::NewInputDevice { .. } => {}
        ServerMessage::DelInputDevice { .. } => {}
        ServerMessage::ConnectorConnect { .. } => {}
        ServerMessage::ConnectorDisconnect { .. } => {}
        ServerMessage::NewConnector { .. } => {}
        ServerMessage::DelConnector { .. } => {}
        ServerMessage::TimerExpired { timer } => {
            tc.expired_timers.push(timer);
            tc.timer_expired.trigger();
        }
        ServerMessage::GraphicsInitialized => tc.graphics_initialized.set(true),
        ServerMessage::Clear => tc.clear(),
        ServerMessage::NewDrmDev { .. } => {}
        ServerMessage::DelDrmDev { .. } => {}
        ServerMessage::Idle => {}
        ServerMessage::DevicesEnumerated => {}
        ServerMessage::InterestReady { id, writable, res } => {
            tc.ready_interests.push(ReadyInterest { id, writable, res });
            tc.interest_ready.trigger();
        }
        ServerMessage::Features { .. } => {}
        ServerMessage::SwitchEvent { .. } => {}
        ServerMessage::ClientMatcherMatched { matcher, client } => {
            tc.client_matches.set(ClientMatch { matcher, client }, ());
        }
        ServerMessage::ClientMatcherUnmatched { matcher, client } => {
            tc.client_matches.remove(&ClientMatch { matcher, client });
        }
        ServerMessage::WindowMatcherMatched { matcher, window } => {
            tc.window_matches.set(WindowMatch { matcher, window }, ());
        }
        ServerMessage::WindowMatcherUnmatched { matcher, window } => {
            tc.window_matches.remove(&WindowMatch { matcher, window });
        }
        ServerMessage::Locked { .. } => {}
    }
}

#[derive(Copy, Clone)]
struct ServerData {
    srv_data: *const u8,
    srv_unref: unsafe extern "C" fn(data: *const u8),
    srv_handler: unsafe extern "C" fn(data: *const u8, msg: *const u8, size: usize),
}

#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct WindowMatch {
    pub matcher: WindowMatcher,
    pub window: Window,
}

unsafe impl JayHash for WindowMatch {}

#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct ClientMatch {
    pub matcher: ClientMatcher,
    pub client: Client,
}

unsafe impl JayHash for ClientMatch {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadyInterest {
    pub id: PollableId,
    pub writable: bool,
    pub res: Result<(), String>,
}

pub struct TestConfig {
    srv: Cell<Option<ServerData>>,
    responses: Stack<Response>,
    pub invoked_shortcuts: CopyHashMap<(SeatId, ModifiedKeySym), ()>,
    pub graphics_initialized: Cell<bool>,
    pub window_matches: CopyHashMap<WindowMatch, ()>,
    pub client_matches: CopyHashMap<ClientMatch, ()>,
    pub expired_timers: Stack<Timer>,
    pub timer_expired: AsyncEvent,
    pub ready_interests: Stack<ReadyInterest>,
    pub interest_ready: AsyncEvent,
}

macro_rules! get_response {
    ($res:expr, $ty:ident { $($field:ident),+ }) => {
        let Response::$ty { $($field,)+ } = $res else {
            bail!("Server did not send a response to a {} request", stringify!($ty));
        };
    }
}

impl TestConfig {
    pub fn send(&self, msg: ClientMessage<'_>) -> Result<(), TestError> {
        self.send_(&msg)
    }

    fn send_(&self, msg: &ClientMessage<'_>) -> Result<(), TestError> {
        let mut buf = vec![];
        bincode_ops().serialize_into(&mut buf, msg).unwrap();
        self.send_raw(&buf)
    }

    pub fn send_raw(&self, buf: &[u8]) -> Result<(), TestError> {
        let Some(srv) = self.srv.get() else {
            bail!("srv not set");
        };
        unsafe {
            (srv.srv_handler)(srv.srv_data, buf.as_ptr(), buf.len());
        }
        Ok(())
    }

    pub fn has_pending_response(&self) -> bool {
        self.responses.len() > 0
    }

    pub fn send_with_reply(&self, msg: ClientMessage<'_>) -> Result<Response, TestError> {
        self.send_(&msg)?;
        match self.responses.pop() {
            Some(r) => Ok(r),
            _ => bail!("Compositor did not send a response to {:?}", msg),
        }
    }

    pub fn send_msg(&self, msg: ClientMessage<'_>) -> TestResult {
        self.send_(&msg)?;
        if let Some(r) = self.responses.pop() {
            bail!(
                "Compositor sent an unexpected response {:?} to {:?}",
                r,
                msg
            );
        }
        Ok(())
    }

    pub fn reply(&self, msg: ClientMessage<'_>) -> TestResult<Response> {
        self.send_with_reply(msg)
    }

    pub fn quit(&self) -> Result<(), TestError> {
        self.send(ClientMessage::Quit)
    }

    pub fn get_seat(&self, name: &str) -> Result<SeatId, TestError> {
        let reply = self.send_with_reply(ClientMessage::GetSeat { name })?;
        get_response!(reply, GetSeat { seat });
        Ok(SeatId::from_raw(seat.0 as _))
    }

    pub fn get_workspace(&self, name: &str) -> TestResult<Workspace> {
        let reply = self.send_with_reply(ClientMessage::GetWorkspace { name })?;
        get_response!(reply, GetWorkspace { workspace });
        Ok(workspace)
    }

    pub fn set_workspace_capture(&self, name: &str, capture: bool) -> TestResult {
        let workspace = self.get_workspace(name)?;
        self.send(ClientMessage::SetWorkspaceCapture { workspace, capture })
    }

    pub fn set_workspace_display_order(&self, order: WorkspaceDisplayOrder) -> TestResult {
        self.send(ClientMessage::SetWorkspaceDisplayOrder { order })
    }

    pub fn get_seat_keyboard_workspace(&self, seat: SeatId) -> TestResult<Workspace> {
        let reply = self.send_with_reply(ClientMessage::GetSeatKeyboardWorkspace {
            seat: Seat(seat.raw() as _),
        })?;
        get_response!(reply, GetSeatKeyboardWorkspace { workspace });
        Ok(workspace)
    }

    pub fn focus_parent(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::FocusSeatParent {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn move_(&self, seat: SeatId, direction: Direction) -> TestResult {
        self.send(ClientMessage::SeatMove {
            seat: Seat(seat.raw() as _),
            direction,
        })
    }

    pub fn focus_history(&self, seat: SeatId, timeline: Timeline) -> TestResult {
        self.send(ClientMessage::SeatFocusHistory {
            seat: Seat(seat.raw() as _),
            timeline,
        })
    }

    pub fn focus_tiles(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatFocusTiles {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn show_workspace(&self, seat: SeatId, name: &str) -> Result<(), TestError> {
        let reply = self.send_with_reply(ClientMessage::GetWorkspace { name })?;
        get_response!(reply, GetWorkspace { workspace });
        self.send(ClientMessage::ShowWorkspace {
            seat: Seat(seat.raw() as _),
            workspace,
        })
    }

    pub fn parse_keymap(&self, keymap: &str) -> Result<Keymap, TestError> {
        let reply = self.send_with_reply(ClientMessage::ParseKeymap { keymap })?;
        get_response!(reply, ParseKeymap { keymap });
        if keymap.is_invalid() {
            bail!("Could not parse the keymap");
        }
        Ok(keymap)
    }

    pub fn set_keymap(&self, seat: SeatId, keymap: Keymap) -> TestResult {
        self.send(ClientMessage::SeatSetKeymap {
            seat: Seat(seat.raw() as _),
            keymap,
        })
    }

    pub fn set_repeat_rate(&self, seat: SeatId, rate: i32, delay: i32) -> TestResult {
        self.send(ClientMessage::SeatSetRepeatRate {
            seat: Seat(seat.raw() as _),
            rate,
            delay,
        })
    }

    pub fn set_simple_im_enabled(&self, seat: SeatId, enabled: bool) -> TestResult {
        self.send(ClientMessage::SeatSetSimpleImEnabled {
            seat: Seat(seat.raw() as _),
            enabled,
        })
    }

    pub fn reload_simple_im(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatReloadSimpleIm {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn enable_unicode_input(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatEnableUnicodeInput {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn create_split(&self, seat: SeatId, axis: Axis) -> TestResult {
        self.send(ClientMessage::CreateSeatSplit {
            seat: Seat(seat.raw() as _),
            axis,
        })
    }

    pub fn create_split_relative(&self, seat: SeatId, axis: JcRelativeAxis) -> TestResult {
        self.send(ClientMessage::CreateSeatSplitRelative {
            seat: Seat(seat.raw() as _),
            axis,
        })
    }

    pub fn set_split_relative(
        &self,
        seat: SeatId,
        target: JcContainerTarget,
        axis: JcRelativeAxis,
    ) -> TestResult {
        self.send(ClientMessage::SetSeatContainerSplitRelative {
            seat: Seat(seat.raw() as _),
            target,
            axis,
        })
    }

    pub fn get_split(&self, seat: SeatId) -> TestResult<Axis> {
        let reply = self.send_with_reply(ClientMessage::GetSeatSplit {
            seat: Seat(seat.raw() as _),
        })?;
        get_response!(reply, GetSplit { axis });
        Ok(axis)
    }

    pub fn get_container_mono_style(
        &self,
        seat: SeatId,
        target: JcContainerTarget,
    ) -> TestResult<JcMonoStyle> {
        let reply = self.send_with_reply(ClientMessage::GetSeatContainerMonoStyle {
            seat: Seat(seat.raw() as _),
            target,
        })?;
        get_response!(reply, GetMonoStyle { style });
        Ok(style)
    }

    pub fn seat_move(&self, seat: SeatId, direction: Direction) -> TestResult {
        self.send(ClientMessage::SeatMove {
            seat: Seat(seat.raw() as _),
            direction,
        })
    }

    pub fn set_color(&self, colorable: Colorable, color: Color) -> TestResult {
        self.send(ClientMessage::SetColor { colorable, color })
    }

    pub fn set_container_borders(&self, borders: JcContainerBorders) -> TestResult {
        self.send(ClientMessage::SetContainerBorders { borders })
    }

    pub fn set_mono(&self, seat: SeatId, mono: bool) -> TestResult {
        self.send(ClientMessage::SetSeatMono {
            seat: Seat(seat.raw() as _),
            mono,
        })
    }

    pub fn set_container_mono_style(
        &self,
        seat: SeatId,
        target: JcContainerTarget,
        style: JcMonoStyle,
    ) -> TestResult {
        self.send(ClientMessage::SetSeatContainerMonoStyle {
            seat: Seat(seat.raw() as _),
            target,
            style,
        })
    }

    pub fn set_default_mono_style(&self, style: JcMonoStyle) -> TestResult {
        self.send(ClientMessage::SetDefaultMonoStyle { style })
    }

    pub fn add_shortcut<T: Into<ModifiedKeySym>>(
        &self,
        seat: SeatId,
        key: T,
    ) -> Result<(), TestError> {
        let key = key.into();
        self.send(ClientMessage::AddShortcut {
            seat: Seat(seat.raw() as _),
            mods: key.mods,
            sym: key.sym,
        })
    }

    pub fn trigger_global_shortcut(
        &self,
        app_id: &str,
        shortcut_id: &str,
        pressed: bool,
    ) -> TestResult {
        self.send(ClientMessage::TriggerGlobalShortcut {
            app_id,
            shortcut_id,
            pressed,
        })
    }

    pub fn set_global_shortcut_hint(
        &self,
        app_id: &str,
        shortcut_id: &str,
        trigger_description: &str,
    ) -> TestResult {
        self.send(ClientMessage::SetGlobalShortcutHint {
            app_id,
            shortcut_id,
            trigger_description,
        })
    }

    pub fn clear_global_shortcut_hints(&self) -> TestResult {
        self.send(ClientMessage::ClearGlobalShortcutHints)
    }

    pub fn set_input_device_seat(&self, id: InputDeviceId, seat: SeatId) -> Result<(), TestError> {
        self.send(ClientMessage::SetSeat {
            device: InputDevice(id.raw() as _),
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn focus(&self, seat: SeatId, direction: Direction) -> TestResult {
        self.send(ClientMessage::SeatFocus {
            seat: Seat(seat.raw() as _),
            direction,
        })
    }

    pub fn set_window_management_enabled(&self, seat: SeatId, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetWindowManagementEnabled {
            seat: Seat(seat.raw() as _),
            enabled,
        })
    }

    pub fn warp_mouse_to_focus(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatWarpMouseToFocus {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn warp_mouse_to_focus_target(&self, seat: SeatId, target: JcWarpTarget) -> TestResult {
        self.send(ClientMessage::SeatWarpMouseToFocusTarget {
            seat: Seat(seat.raw() as _),
            target,
        })
    }

    pub fn set_fallback_output_mode(&self, seat: SeatId, mode: JcFallbackOutputMode) -> TestResult {
        self.send(ClientMessage::SetFallbackOutputMode {
            seat: Seat(seat.raw() as _),
            mode,
        })
    }

    pub fn set_fullscreen(&self, seat: SeatId, fs: bool) -> TestResult {
        self.send(ClientMessage::SetSeatFullscreen {
            seat: Seat(seat.raw() as _),
            fullscreen: fs,
        })
    }

    #[expect(unused)]
    pub fn set_idle(&self, timeout: Duration) -> TestResult {
        self.send(ClientMessage::SetIdle { timeout })
    }

    #[expect(unused)]
    pub fn set_idle_grace_period(&self, period: Duration) -> TestResult {
        self.send(ClientMessage::SetIdleGracePeriod { period })
    }

    pub fn set_floating(&self, seat: SeatId, floating: bool) -> TestResult {
        self.send(ClientMessage::SetSeatFloating {
            seat: Seat(seat.raw() as _),
            floating,
        })
    }

    fn clear(&self) {
        unsafe {
            if let Some(srv) = self.srv.take() {
                (srv.srv_unref)(srv.srv_data);
            }
        }
    }

    pub fn set_scale(&self, output: &OutputNode, scale: f64) -> TestResult {
        self.send(ClientMessage::ConnectorSetScale {
            connector: Connector(output.global.connector.connector.id().raw() as _),
            scale,
        })
    }

    pub fn set_output_transform(&self, output: &OutputNode, transform: Transform) -> TestResult {
        self.send(ClientMessage::ConnectorSetTransform {
            connector: Connector(output.global.connector.connector.id().raw() as _),
            transform,
        })
    }

    pub fn set_brightness(&self, output: &OutputNode, brightness: Option<f64>) -> TestResult {
        self.send(ClientMessage::ConnectorSetBrightness {
            connector: Connector(output.global.connector.connector.id().raw() as _),
            brightness,
        })
    }

    pub fn set_size(&self, sized: Resizable, size: i32) -> TestResult {
        self.send(ClientMessage::SetSize { sized, size })
    }

    pub fn set_bar_separator_width(&self, width: i32) -> TestResult {
        self.set_size(BAR_SEPARATOR_WIDTH, width)
    }

    pub fn set_bar_position(&self, position: JcBarPosition) -> TestResult {
        self.send(ClientMessage::SetBarPosition { position })
    }

    pub fn set_show_bar(&self, show: bool) -> TestResult {
        self.send(ClientMessage::SetShowBar { show })
    }

    pub fn get_show_bar(&self) -> Result<bool, TestError> {
        let reply = self.send_with_reply(ClientMessage::GetShowBar)?;
        get_response!(reply, GetShowBar { show });
        Ok(show)
    }

    pub fn set_show_titles(&self, show: bool) -> TestResult {
        self.send(ClientMessage::SetShowTitles { show })
    }

    pub fn get_keyboard_window(&self, seat: SeatId) -> TestResult<Window> {
        let reply = self.send_with_reply(ClientMessage::GetSeatKeyboardWindow {
            seat: Seat(seat.raw() as _),
        })?;
        get_response!(reply, GetSeatKeyboardWindow { window });
        Ok(window)
    }

    pub fn get_window_parent(&self, window: Window) -> TestResult<Window> {
        let reply = self.send_with_reply(ClientMessage::GetWindowParent { window })?;
        get_response!(reply, GetWindowParent { window });
        Ok(window)
    }

    pub fn get_window_type(&self, window: Window) -> TestResult<WindowType> {
        let reply = self.send_with_reply(ClientMessage::GetWindowType { window })?;
        get_response!(reply, GetWindowType { kind });
        Ok(kind)
    }

    pub fn set_window_workspace(&self, window: Window, name: &str) -> TestResult {
        let reply = self.send_with_reply(ClientMessage::GetWorkspace { name })?;
        get_response!(reply, GetWorkspace { workspace });
        self.send(ClientMessage::SetWindowWorkspace { window, workspace })
    }

    pub fn close(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatClose {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn get_window_float_pinned(&self, window: Window) -> TestResult<bool> {
        let reply = self.send_with_reply(ClientMessage::GetWindowFloatPinned { window })?;
        get_response!(reply, GetWindowFloatPinned { pinned });
        Ok(pinned)
    }

    pub fn set_window_float_pinned(&self, window: Window, pinned: bool) -> TestResult {
        self.send(ClientMessage::SetWindowFloatPinned { window, pinned })
    }

    pub fn reset_window_theme(&self, window: Window, kind: WindowThemeKind) -> TestResult {
        self.send(ClientMessage::ResetWindowTheme { window, kind })
    }

    pub fn set_window_theme_color(
        &self,
        window: Window,
        kind: WindowThemeKind,
        colorable: Colorable,
        color: Option<Color>,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowThemeColor {
            window,
            kind,
            colorable,
            color,
        })
    }

    pub fn get_window_theme_color(
        &self,
        window: Window,
        kind: WindowThemeKind,
        colorable: Colorable,
    ) -> TestResult<Option<Color>> {
        let reply = self.send_with_reply(ClientMessage::GetWindowThemeColor {
            window,
            kind,
            colorable,
        })?;
        get_response!(reply, GetWindowThemeColor { color });
        Ok(color)
    }

    pub fn set_window_theme_size(
        &self,
        window: Window,
        kind: WindowThemeKind,
        sized: Resizable,
        size: Option<i32>,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowThemeSize {
            window,
            kind,
            sized,
            size,
        })
    }

    pub fn get_window_theme_size(
        &self,
        window: Window,
        kind: WindowThemeKind,
        sized: Resizable,
    ) -> TestResult<Option<i32>> {
        let reply = self.send_with_reply(ClientMessage::GetWindowThemeSize {
            window,
            kind,
            sized,
        })?;
        get_response!(reply, GetWindowThemeSize { size });
        Ok(size)
    }

    pub fn set_window_theme_show_titles(
        &self,
        window: Window,
        kind: WindowThemeKind,
        show: Option<bool>,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowThemeShowTitles { window, kind, show })
    }

    pub fn get_window_theme_show_titles(
        &self,
        window: Window,
        kind: WindowThemeKind,
    ) -> TestResult<Option<bool>> {
        let reply =
            self.send_with_reply(ClientMessage::GetWindowThemeShowTitles { window, kind })?;
        get_response!(reply, GetWindowThemeShowTitles { show });
        Ok(show)
    }

    pub fn set_window_theme_window_icons_grayscale(
        &self,
        window: Window,
        kind: WindowThemeKind,
        grayscale: Option<bool>,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowThemeWindowIconsGrayscale {
            window,
            kind,
            grayscale,
        })
    }

    pub fn set_window_theme_title_font(
        &self,
        window: Window,
        kind: WindowThemeKind,
        font: Option<&str>,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowThemeTitleFont { window, kind, font })
    }

    pub fn set_window_theme_container_borders(
        &self,
        window: Window,
        kind: WindowThemeKind,
        borders: Option<JcContainerBorders>,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowThemeContainerBorders {
            window,
            kind,
            borders,
        })
    }

    pub fn seat_close(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatClose {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn set_flatten_container(&self, mode: JcFlattenContainer) -> TestResult {
        self.send(ClientMessage::SetFlattenContainer { mode })
    }

    pub fn seat_focus_history(&self, seat: SeatId, timeline: Timeline) -> TestResult {
        self.send(ClientMessage::SeatFocusHistory {
            seat: Seat(seat.raw() as _),
            timeline,
        })
    }

    pub fn seat_focus_layer_rel(&self, seat: SeatId, direction: LayerDirection) -> TestResult {
        self.send(ClientMessage::SeatFocusLayerRel {
            seat: Seat(seat.raw() as _),
            direction,
        })
    }

    pub fn seat_focus_tiles(&self, seat: SeatId) -> TestResult {
        self.send(ClientMessage::SeatFocusTiles {
            seat: Seat(seat.raw() as _),
        })
    }

    pub fn get_window_theme_container_borders(
        &self,
        window: Window,
        kind: WindowThemeKind,
    ) -> TestResult<Option<JcContainerBorders>> {
        let reply =
            self.send_with_reply(ClientMessage::GetWindowThemeContainerBorders { window, kind })?;
        get_response!(reply, GetWindowThemeContainerBorders { borders });
        Ok(borders)
    }

    pub fn set_workspace_initial_connector(
        &self,
        name: &str,
        connector: Option<Connector>,
    ) -> TestResult {
        let workspace = self.get_workspace(name)?;
        self.send(ClientMessage::SetWorkspaceInitialConnector {
            workspace,
            connector,
        })
    }

    pub fn create_window_matcher(
        &self,
        criterion: WindowCriterionIpc,
    ) -> TestResult<WindowMatcher> {
        let reply = self.send_with_reply(ClientMessage::CreateWindowMatcher { criterion })?;
        get_response!(reply, CreateWindowMatcher { matcher });
        Ok(matcher)
    }

    pub fn enable_window_matcher_events(&self, matcher: WindowMatcher) -> TestResult {
        self.send(ClientMessage::EnableWindowMatcherEvents { matcher })
    }

    pub fn matched_clients(&self, matcher: ClientMatcher) -> Vec<Client> {
        let mut clients: Vec<_> = self
            .client_matches
            .lock()
            .keys()
            .filter(|m| m.matcher == matcher)
            .map(|m| m.client)
            .collect();
        clients.sort_by_key(|c| c.0);
        clients
    }

    pub fn get_overlay(&self, name: &str) -> TestResult<Workspace> {
        let reply = self.send_with_reply(ClientMessage::GetOverlay { name })?;
        get_response!(reply, GetWorkspace { workspace });
        Ok(workspace)
    }

    pub fn show_workspace_id(&self, seat: SeatId, workspace: Workspace) -> TestResult {
        self.send(ClientMessage::ShowWorkspace {
            seat: Seat(seat.raw() as _),
            workspace,
        })
    }

    pub fn set_xwayland_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetXWaylandEnabled { enabled })
    }

    pub fn set_x_scaling_mode(&self, mode: XScalingMode) -> TestResult {
        self.send(ClientMessage::SetXScalingMode { mode })
    }

    pub fn set_color_management_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetColorManagementEnabled { enabled })
    }

    pub fn set_session_management_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetSessionManagementEnabled { enabled })
    }

    pub fn set_middle_click_paste_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetMiddleClickPasteEnabled { enabled })
    }

    pub fn set_explicit_sync_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetExplicitSyncEnabled { enabled })
    }

    pub fn set_log_level(&self, level: LogLevel) -> TestResult {
        self.send(ClientMessage::SetLogLevel { level })
    }

    pub fn clean_logs_older_than(&self, time: SystemTime) -> TestResult {
        self.send(ClientMessage::CleanLogsOlderThan { time })
    }

    pub fn reset_colors(&self) -> TestResult {
        self.send(ClientMessage::ResetColors)
    }

    pub fn reset_sizes(&self) -> TestResult {
        self.send(ClientMessage::ResetSizes)
    }

    pub fn reset_font(&self) -> TestResult {
        self.send(ClientMessage::ResetFont)
    }

    pub fn set_font(&self, font: &str) -> TestResult {
        self.send(ClientMessage::SetFont { font })
    }

    pub fn set_bar_font(&self, font: &str) -> TestResult {
        self.send(ClientMessage::SetBarFont { font })
    }

    pub fn set_title_font(&self, font: &str) -> TestResult {
        self.send(ClientMessage::SetTitleFont { font })
    }

    pub fn set_egui_fonts(
        &self,
        proportional: Option<Vec<&str>>,
        monospace: Option<Vec<&str>>,
    ) -> TestResult {
        self.send(ClientMessage::SetEguiFonts {
            proportional,
            monospace,
        })
    }

    pub fn set_ei_socket_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetEiSocketEnabled { enabled })
    }

    pub fn set_visualize_compositing(&self, visualize: bool) -> TestResult {
        self.send(ClientMessage::SetVisualizeCompositing { visualize })
    }

    pub fn set_split_reuses_container(&self, reuse: bool) -> TestResult {
        self.send(ClientMessage::SetSplitReusesContainer { reuse })
    }

    pub fn set_ui_drag_enabled(&self, enabled: bool) -> TestResult {
        self.send(ClientMessage::SetUiDragEnabled { enabled })
    }

    pub fn get_timer(&self, name: &str) -> TestResult<Timer> {
        let reply = self.send_with_reply(ClientMessage::GetTimer { name })?;
        get_response!(reply, GetTimer { timer });
        Ok(timer)
    }

    pub fn program_timer(
        &self,
        timer: Timer,
        initial: Option<Duration>,
        periodic: Option<Duration>,
    ) -> TestResult {
        self.send(ClientMessage::ProgramTimer {
            timer,
            initial,
            periodic,
        })
    }

    pub fn set_use_hardware_cursor(&self, seat: SeatId, use_hardware_cursor: bool) -> TestResult {
        self.send(ClientMessage::SetUseHardwareCursor {
            seat: Seat(seat.raw() as _),
            use_hardware_cursor,
        })
    }

    pub fn make_render_device(&self, device: DrmDevice) -> TestResult {
        self.send(ClientMessage::MakeRenderDevice { device })
    }

    pub fn set_direct_scanout_enabled(
        &self,
        device: Option<DrmDevice>,
        enabled: bool,
    ) -> TestResult {
        self.send(ClientMessage::SetDirectScanoutEnabled { device, enabled })
    }

    pub fn set_flip_margin(&self, device: DrmDevice, margin: Duration) -> TestResult {
        self.send(ClientMessage::SetFlipMargin { device, margin })
    }

    pub fn set_plane_color_pipelines_enabled(
        &self,
        device: DrmDevice,
        enabled: bool,
    ) -> TestResult {
        self.send(ClientMessage::SetPlaneColorPipelinesEnabled { device, enabled })
    }

    pub fn set_window_matcher_initial_tile_state(
        &self,
        matcher: WindowMatcher,
        tile_state: JcTileState,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowMatcherInitialTileState {
            matcher,
            tile_state,
        })
    }

    pub fn set_window_matcher_initial_floating_size(
        &self,
        matcher: WindowMatcher,
        width: i32,
        height: i32,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowMatcherInitialFloatingSize {
            matcher,
            width,
            height,
        })
    }

    pub fn set_window_matcher_initial_floating_position(
        &self,
        matcher: WindowMatcher,
        x: i32,
        y: i32,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowMatcherInitialFloatingPosition { matcher, x, y })
    }

    pub fn set_window_matcher_auto_focus(
        &self,
        matcher: WindowMatcher,
        auto_focus: bool,
    ) -> TestResult {
        self.send(ClientMessage::SetWindowMatcherAutoFocus {
            matcher,
            auto_focus,
        })
    }

    pub fn matched_windows(&self, matcher: WindowMatcher) -> Vec<Window> {
        let mut windows: Vec<_> = self
            .window_matches
            .lock()
            .keys()
            .filter(|m| m.matcher == matcher)
            .map(|m| m.window)
            .collect();
        windows.sort_by_key(|w| w.0);
        windows
    }
}

impl Drop for TestConfig {
    fn drop(&mut self) {
        self.clear();
    }
}
