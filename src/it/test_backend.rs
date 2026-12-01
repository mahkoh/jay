use crate::async_engine::SpawnedFuture;
use crate::backend::AxisSource;
use crate::backend::Backend;
use crate::backend::BackendConnectorState;
use crate::backend::BackendDrmDevice;
use crate::backend::BackendEvent;
use crate::backend::ButtonState;
use crate::backend::Connector;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorId;
use crate::backend::ConnectorKernelId;
use crate::backend::DrmDeviceId;
use crate::backend::DrmEvent;
use crate::backend::InputDevice;
use crate::backend::InputDeviceAccelProfile;
use crate::backend::InputDeviceCapability;
use crate::backend::InputDeviceClickMethod;
use crate::backend::InputDeviceGroupId;
use crate::backend::InputDeviceId;
use crate::backend::InputDeviceScrollMethod;
use crate::backend::InputEvent;
use crate::backend::KeyState;
use crate::backend::Leds;
use crate::backend::Mode;
use crate::backend::MonitorInfo;
use crate::backend::ScanoutFormats;
use crate::backend::ScrollAxis;
use crate::backend::TransformMatrix;
use crate::backend::transaction::BackendAppliedConnectorTransaction;
use crate::backend::transaction::BackendConnectorTransaction;
use crate::backend::transaction::BackendConnectorTransactionError;
use crate::backend::transaction::BackendConnectorTransactionType;
use crate::backend::transaction::BackendConnectorTransactionTypeDyn;
use crate::backend::transaction::BackendPreparedConnectorTransaction;
use crate::cmm::cmm_primaries::Primaries;
use crate::compositor::TestBackendArgs;
use crate::compositor::TestFuture;
use crate::evdev::input_event_codes::InputEventCode;
use crate::fixed::Fixed;
use crate::format::XRGB8888;
use crate::gfx_api::GfxApi;
use crate::gfx_api::GfxError;
use crate::ifs::wl_output::OutputId;
use crate::ifs::wl_seat::tablet::PadButtonState;
use crate::ifs::wl_seat::tablet::TabletInit;
use crate::ifs::wl_seat::tablet::TabletPadGroupInit;
use crate::ifs::wl_seat::tablet::TabletPadInit;
use crate::ifs::wl_seat::tablet::TabletRingEventSource;
use crate::ifs::wl_seat::tablet::TabletStripEventSource;
use crate::ifs::wl_seat::tablet::TabletTool2dChange;
use crate::ifs::wl_seat::tablet::TabletToolCapability;
use crate::ifs::wl_seat::tablet::TabletToolChanges;
use crate::ifs::wl_seat::tablet::TabletToolInit;
use crate::ifs::wl_seat::tablet::TabletToolPositionChange;
use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::ifs::wl_seat::tablet::ToolButtonState;
use crate::it::test_error::TestResult;
use crate::it::test_gfx_api::TestGfxCtx;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::state::State;
use crate::tree::TreeTimeline::LiveTL;
use crate::udmabuf::Udmabuf;
use crate::udmabuf::UdmabufError;
use crate::utils::bhash::BHashMap;
use crate::utils::clonecell::CloneCell;
use crate::utils::copyhashmap::CopyHashMap;
use crate::utils::liveness::Liveness;
use crate::utils::numcell::NumCell;
use crate::utils::on_change::OnChange;
use crate::utils::syncqueue::SyncQueue;
use crate::video::Modifier;
use crate::video::drm::ConnectorType;
use crate::video::drm::DrmError;
use crate::video::drm::DrmVersion;
use jay_proc::GetLiveness;
use linearize::StaticCopyMap;
use std::any::Any;
use std::cell::Cell;
use std::cell::RefCell;
use std::ffi::CStr;
use std::pin::Pin;
use std::rc::Rc;
use thiserror::Error;
use uapi::c::dev_t;

#[derive(Debug, Error)]
pub enum TestBackendError {
    #[error("Could not create a render context")]
    RenderContext(#[source] GfxError),
    #[error("Could not create a udmabuf allocator")]
    CreateUdmabuf(#[source] UdmabufError),
}

#[derive(Copy, Clone, Debug, Default)]
pub struct TestrunSetupOptions {
    pub need_syncobj: bool,
    pub render_node: Option<&'static CStr>,
    pub supports_invalid_modifier: bool,
    pub no_xrgb8888: bool,
    pub xrgb8888_write_modifiers: Option<&'static [Modifier]>,
    pub supports_alpha_modes: bool,
    pub slow_ram_access: bool,
    pub defer_shm_uploads: bool,
    pub render_sync_files: bool,
}

#[derive(GetLiveness)]
pub struct TestBackend {
    pub state: Rc<State>,
    test_future: TestFuture,
    pub default_drm_dev: Option<Rc<TestDrmDevice>>,
    pub default_monitor_info: MonitorInfo,
    pub default_connector: Rc<TestConnector>,
    pub default_mouse: Rc<TestBackendMouse>,
    pub default_kb: Rc<TestBackendKb>,
    render_context_installed: Cell<bool>,
    gfx_ctx: CloneCell<Option<Rc<TestGfxCtx>>>,
    liveness: Liveness,
}

impl TestBackend {
    pub fn new(state: &Rc<State>, args: TestBackendArgs) -> Self {
        let TestBackendArgs { future, config } = args;
        state.set_backend_idle(false);
        let mode = Mode {
            width: 800,
            height: 600,
            refresh_rate_millihz: 60_000,
        };
        let bcs = BackendConnectorState {
            serial: state.backend_connector_state_serials.next(),
            enabled: true,
            active: true,
            mode,
            non_desktop_override: None,
            vrr: false,
            tearing: false,
            format: XRGB8888,
            color_space: Default::default(),
            eotf: Default::default(),
            gamma_lut: Default::default(),
        };
        let default_drm_dev = config.needs_drm.then(|| {
            Rc::new(TestDrmDevice {
                id: state.drm_dev_ids.next(),
                dev_t: 1234,
                make_render_device_calls: Default::default(),
                direct_scanout_set: Default::default(),
                flip_margin_set: Default::default(),
                plane_color_pipelines_set: Default::default(),
            })
        });
        let default_connector = Rc::new(TestConnector {
            id: state.connector_ids.next(),
            drm_dev_id: default_drm_dev.as_ref().map(|v| v.id),
            kernel_id: ConnectorKernelId {
                ty: ConnectorType::VGA,
                idx: 1,
            },
            events: Default::default(),
            idle: Default::default(),
            damage_calls: NumCell::new(0),
            state: RefCell::new(bcs.clone()),
            scanout_formats: Default::default(),
            gamma_lut_size: Default::default(),
            fail_transactions: Default::default(),
        });
        let default_mouse = Rc::new(TestBackendMouse {
            common: TestInputDeviceCommon {
                id: state.input_device_ids.next(),
                removed: Cell::new(false),
                events: Default::default(),
                on_change: Default::default(),
                capabilities: {
                    let chm = CopyHashMap::new();
                    chm.set(InputDeviceCapability::Pointer, ());
                    chm
                },
                name: Rc::new("default-mouse".to_string()),
                state: state.clone(),
            },
            transform_matrix: Cell::new([[1.0, 0.0], [0.0, 1.0]]),
            accel_speed: Cell::new(1.0),
            accel_profile: Cell::new(InputDeviceAccelProfile::Flat),
            left_handed: Cell::new(false),
        });
        let default_kb = Rc::new(TestBackendKb {
            common: TestInputDeviceCommon {
                id: state.input_device_ids.next(),
                removed: Cell::new(false),
                events: Default::default(),
                on_change: Default::default(),
                capabilities: {
                    let chm = CopyHashMap::new();
                    chm.set(InputDeviceCapability::Keyboard, ());
                    chm
                },
                name: Rc::new("default-keyboard".to_string()),
                state: state.clone(),
            },
        });
        let default_monitor_info = MonitorInfo {
            modes: Some(vec![mode]),
            output_id: OutputId::new("", "jay", "TestConnector", default_connector.id.to_string()),
            width_mm: 80,
            height_mm: 60,
            non_desktop: false,
            non_desktop_effective: false,
            vrr_capable: false,
            eotfs: vec![],
            color_spaces: vec![],
            primaries: Primaries::SRGB,
            luminance: None,
            state: bcs,
        };
        Self {
            state: state.clone(),
            test_future: future,
            default_drm_dev,
            default_monitor_info,
            default_connector,
            default_mouse,
            default_kb,
            render_context_installed: Cell::new(false),
            gfx_ctx: Default::default(),
            liveness: Default::default(),
        }
    }

    pub fn install_render_context(&self, options: TestrunSetupOptions) -> TestResult {
        if self.render_context_installed.get() {
            return Ok(());
        }
        self.create_render_context(options)?;
        self.render_context_installed.set(true);
        Ok(())
    }

    pub fn reinstall_render_context(&self, options: TestrunSetupOptions) -> TestResult {
        self.create_render_context(options)?;
        self.render_context_installed.set(true);
        Ok(())
    }

    pub fn gfx_ctx(&self) -> Option<Rc<TestGfxCtx>> {
        self.gfx_ctx.get()
    }

    pub async fn install_default(&self) -> TestResult {
        self.install_default2(Default::default()).await
    }

    pub async fn install_default2(&self, options: TestrunSetupOptions) -> TestResult {
        if let Some(v) = &self.default_drm_dev {
            self.state
                .backend_events
                .push(BackendEvent::NewDrmDevice(v.clone()));
        }
        self.install_render_context(options)?;
        self.state
            .backend_events
            .push(BackendEvent::NewConnector(self.default_connector.clone()));
        self.default_connector
            .events
            .send_event(ConnectorEvent::Connected(self.default_monitor_info.clone()));
        self.state
            .backend_events
            .push(BackendEvent::NewInputDevice(self.default_kb.clone()));
        self.state
            .backend_events
            .push(BackendEvent::NewInputDevice(self.default_mouse.clone()));
        self.state.eng.idle().await;
        Ok(())
    }

    pub fn create_drm_device(&self, dev_t: dev_t) -> Rc<TestDrmDevice> {
        let dev = Rc::new(TestDrmDevice {
            id: self.state.drm_dev_ids.next(),
            dev_t,
            make_render_device_calls: Default::default(),
            direct_scanout_set: Default::default(),
            flip_margin_set: Default::default(),
            plane_color_pipelines_set: Default::default(),
        });
        self.state
            .backend_events
            .push(BackendEvent::NewDrmDevice(dev.clone()));
        dev
    }

    pub fn create_tablet(&self, name: &str) -> Rc<TestBackendTablet> {
        let tablet = Rc::new(TestBackendTablet {
            common: TestInputDeviceCommon {
                id: self.state.input_device_ids.next(),
                removed: Default::default(),
                events: Default::default(),
                on_change: Default::default(),
                capabilities: {
                    let chm = CopyHashMap::new();
                    chm.set(InputDeviceCapability::TabletTool, ());
                    chm
                },
                name: Rc::new(name.to_string()),
                state: self.state.clone(),
            },
            init: TabletInit {
                id: self.state.tablet_ids.next(),
                group: self.state.input_device_group_ids.next(),
                name: name.to_string(),
                pid: 0x1234,
                vid: 0x5678,
                bustype: Some(3),
                path: format!("/dev/input/{name}"),
            },
        });
        self.state
            .backend_events
            .push(BackendEvent::NewInputDevice(tablet.clone()));
        tablet
    }

    pub fn create_touchpad(
        &self,
        name: &str,
        scroll_methods: StaticCopyMap<InputDeviceScrollMethod, bool>,
    ) -> Rc<TestBackendTouchpad> {
        let touchpad = Rc::new(TestBackendTouchpad {
            common: TestInputDeviceCommon {
                id: self.state.input_device_ids.next(),
                removed: Default::default(),
                events: Default::default(),
                on_change: Default::default(),
                capabilities: {
                    let chm = CopyHashMap::new();
                    chm.set(InputDeviceCapability::Pointer, ());
                    chm.set(InputDeviceCapability::Gesture, ());
                    chm
                },
                name: Rc::new(name.to_string()),
                state: self.state.clone(),
            },
            scroll_methods,
            left_handed: Cell::new(false),
            accel_profile: Cell::new(InputDeviceAccelProfile::Flat),
            accel_speed: Cell::new(0.0),
            transform_matrix: Cell::new([[1.0, 0.0], [0.0, 1.0]]),
            calibration_matrix: Cell::new([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
            tap_enabled: Cell::new(false),
            drag_enabled: Cell::new(false),
            drag_lock_enabled: Cell::new(false),
            natural_scrolling_enabled: Cell::new(false),
            click_method: Cell::new(InputDeviceClickMethod::None),
            middle_button_emulation_enabled: Cell::new(false),
            scroll_method: Cell::new(InputDeviceScrollMethod::NoScroll),
            scroll_button: Cell::new(None),
            scroll_button_lock: Cell::new(false),
            disable_while_typing: Cell::new(false),
        });
        self.state
            .backend_events
            .push(BackendEvent::NewInputDevice(touchpad.clone()));
        touchpad
    }

    pub fn create_tablet_pad(
        &self,
        name: &str,
        group: InputDeviceGroupId,
    ) -> Rc<TestBackendTabletPad> {
        let pad = Rc::new(TestBackendTabletPad {
            common: TestInputDeviceCommon {
                id: self.state.input_device_ids.next(),
                removed: Default::default(),
                events: Default::default(),
                on_change: Default::default(),
                capabilities: {
                    let chm = CopyHashMap::new();
                    chm.set(InputDeviceCapability::TabletPad, ());
                    chm
                },
                name: Rc::new(name.to_string()),
                state: self.state.clone(),
            },
            init: TabletPadInit {
                id: self.state.tablet_pad_ids.next(),
                group,
                path: format!("/dev/input/{name}"),
                buttons: 4,
                strips: 2,
                rings: 2,
                dials: 2,
                groups: vec![
                    TabletPadGroupInit {
                        buttons: vec![0, 1],
                        rings: vec![0],
                        strips: vec![0],
                        dials: vec![0],
                        modes: 3,
                        mode: 0,
                    },
                    TabletPadGroupInit {
                        buttons: vec![2, 3],
                        rings: vec![1],
                        strips: vec![1],
                        dials: vec![1],
                        modes: 2,
                        mode: 1,
                    },
                ],
            },
        });
        self.state
            .backend_events
            .push(BackendEvent::NewInputDevice(pad.clone()));
        pad
    }

    pub fn create_input_device(
        &self,
        name: &str,
        capabilities: &[InputDeviceCapability],
        tablet_pad: Option<TabletPadInit>,
    ) -> Rc<TestBackendInputDevice> {
        let dev = Rc::new(TestBackendInputDevice {
            common: TestInputDeviceCommon {
                id: self.state.input_device_ids.next(),
                removed: Default::default(),
                events: Default::default(),
                on_change: Default::default(),
                capabilities: {
                    let chm = CopyHashMap::new();
                    for &cap in capabilities {
                        chm.set(cap, ());
                    }
                    chm
                },
                name: Rc::new(name.to_string()),
                state: self.state.clone(),
            },
            tablet_pad,
            enabled_leds: Cell::new(Leds::none()),
            accel_speed: Default::default(),
            tap_enabled: Default::default(),
            drag_enabled: Default::default(),
            drag_lock_enabled: Default::default(),
            natural_scrolling_enabled: Default::default(),
            click_method: Default::default(),
            middle_button_emulation_enabled: Default::default(),
            scroll_method: Default::default(),
            scroll_button: Default::default(),
            scroll_button_lock: Default::default(),
            disable_while_typing: Default::default(),
            calibration_matrix: Default::default(),
        });
        self.state
            .backend_events
            .push(BackendEvent::NewInputDevice(dev.clone()));
        dev
    }

    pub fn replace_render_context(
        &self,
        options: TestrunSetupOptions,
    ) -> TestResult<Rc<TestGfxCtx>> {
        let ctx = self.create_render_context(options)?;
        self.render_context_installed.set(true);
        Ok(ctx)
    }

    fn create_render_context(
        &self,
        options: TestrunSetupOptions,
    ) -> Result<Rc<TestGfxCtx>, TestBackendError> {
        let udmabuf = Udmabuf::new()
            .map(Rc::new)
            .map_err(TestBackendError::CreateUdmabuf)?;
        let ctx = match TestGfxCtx::new(
            &udmabuf,
            self.default_drm_dev.as_ref().map(|v| v.id),
            &options,
        ) {
            Ok(ctx) => ctx,
            Err(e) => return Err(TestBackendError::RenderContext(e)),
        };
        self.gfx_ctx.set(Some(ctx.clone()));
        self.state.set_render_ctx(Some(ctx.clone()));
        Ok(ctx)
    }
}

impl Backend for TestBackend {
    fn run(self: Rc<Self>) -> SpawnedFuture<Result<(), Box<dyn std::error::Error>>> {
        let future = (self.test_future)(&self.state);
        self.state.eng.spawn("", async move {
            let future: Pin<_> = future.into();
            future.await;
            Ok(())
        })
    }

    fn switch_to(&self, vtnr: u32) {
        let _ = vtnr;
    }

    fn supports_presentation_feedback(&self) -> bool {
        true
    }
}

pub struct TestConnector {
    pub id: ConnectorId,
    pub drm_dev_id: Option<DrmDeviceId>,
    pub kernel_id: ConnectorKernelId,
    pub events: OnChange<ConnectorEvent>,
    pub idle: TEEH<bool>,
    pub damage_calls: NumCell<u32>,
    pub state: RefCell<BackendConnectorState>,
    pub scanout_formats: CloneCell<Option<ScanoutFormats>>,
    pub gamma_lut_size: Cell<Option<u32>>,
    pub fail_transactions: Cell<bool>,
}

impl Connector for TestConnector {
    fn id(&self) -> ConnectorId {
        self.id
    }

    fn kernel_id(&self) -> ConnectorKernelId {
        self.kernel_id
    }

    fn event(&self) -> Option<ConnectorEvent> {
        self.events.events.pop()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.events.on_change.set(Some(cb));
    }

    fn damage(&self) {
        self.damage_calls.fetch_add(1);
    }

    fn drm_dev(&self) -> Option<DrmDeviceId> {
        self.drm_dev_id
    }

    fn effectively_locked(&self) -> bool {
        // todo
        true
    }

    fn state(&self) -> BackendConnectorState {
        self.state.borrow().clone()
    }

    fn transaction_type(&self) -> Box<dyn BackendConnectorTransactionTypeDyn> {
        Box::new(TestBackendTransactionType)
    }

    fn create_transaction(
        &self,
    ) -> Result<Box<dyn BackendConnectorTransaction>, BackendConnectorTransactionError> {
        if self.fail_transactions.get() {
            return Err(BackendConnectorTransactionError::TransactionsNotSupported(
                self.kernel_id,
            ));
        }
        Ok(Box::new(TestBackendTransaction::default()))
    }

    fn scanout_formats(&self) -> Option<ScanoutFormats> {
        self.scanout_formats.get()
    }

    fn gamma_lut_size(&self) -> Option<u32> {
        self.gamma_lut_size.get()
    }
}

#[derive(Hash, Eq, PartialEq)]
struct TestBackendTransactionType;
impl BackendConnectorTransactionType for TestBackendTransactionType {}

#[derive(Default)]
struct TestBackendTransaction {
    connectors: BHashMap<ConnectorId, (Rc<TestConnector>, BackendConnectorState)>,
}
impl BackendConnectorTransaction for TestBackendTransaction {
    fn add(
        &mut self,
        connector: &Rc<dyn Connector>,
        change: BackendConnectorState,
    ) -> Result<(), BackendConnectorTransactionError> {
        let c = (connector.clone() as Rc<dyn Any>)
            .downcast::<TestConnector>()
            .unwrap();
        self.connectors.insert(c.id(), (c, change));
        Ok(())
    }
    fn prepare(
        self: Box<Self>,
    ) -> Result<Box<dyn BackendPreparedConnectorTransaction>, BackendConnectorTransactionError>
    {
        Ok(self)
    }
}
impl BackendPreparedConnectorTransaction for TestBackendTransaction {
    fn apply(
        self: Box<Self>,
    ) -> Result<Box<dyn BackendAppliedConnectorTransaction>, BackendConnectorTransactionError> {
        for (c, s) in self.connectors.values() {
            *c.state.borrow_mut() = s.clone();
            c.idle.push(!s.active);
        }
        Ok(self)
    }
}
impl BackendAppliedConnectorTransaction for TestBackendTransaction {
    fn commit(self: Box<Self>) {
        // nothing
    }
    fn rollback(self: Box<Self>) -> Result<(), BackendConnectorTransactionError> {
        unimplemented!()
    }
}

pub struct TestMouseClick {
    mouse: Rc<TestBackendMouse>,
    button: u32,
}

impl Drop for TestMouseClick {
    fn drop(&mut self) {
        self.mouse.common.event(InputEvent::Button {
            time_usec: self.mouse.common.state.now_usec(),
            button: self.button,
            state: ButtonState::Released,
        });
    }
}

pub struct TestBackendMouse {
    pub common: TestInputDeviceCommon,
    pub transform_matrix: Cell<TransformMatrix>,
    pub accel_speed: Cell<f64>,
    pub accel_profile: Cell<InputDeviceAccelProfile>,
    pub left_handed: Cell<bool>,
}

impl TestBackendMouse {
    pub fn rel(&self, dx: f64, dy: f64) {
        self.common.event(InputEvent::Motion {
            time_usec: self.common.state.now_usec(),
            dx: Fixed::from_f64(dx * self.accel_speed.get()),
            dy: Fixed::from_f64(dy * self.accel_speed.get()),
            dx_unaccelerated: Fixed::from_f64(dx),
            dy_unaccelerated: Fixed::from_f64(dy),
        });
    }

    pub fn abs(&self, connector: &TestConnector, x: f64, y: f64) {
        self.common.event(InputEvent::ConnectorPosition {
            time_usec: self.common.state.now_usec(),
            connector: connector.id,
            x: Fixed::from_f64(x),
            y: Fixed::from_f64(y),
        });
    }

    pub fn click(self: &Rc<Self>, button: u32) -> TestMouseClick {
        self.common.event(InputEvent::Button {
            time_usec: self.common.state.now_usec(),
            button,
            state: ButtonState::Pressed,
        });
        TestMouseClick {
            mouse: self.clone(),
            button,
        }
    }

    pub fn scroll(&self, dy: i32) {
        self.common.event(InputEvent::AxisSource {
            source: AxisSource::Wheel,
        });
        self.common.event(InputEvent::Axis120 {
            dist: dy * 120,
            axis: ScrollAxis::Vertical,
            inverted: false,
        });
        self.common.event(InputEvent::AxisFrame {
            time_usec: self.common.state.now_usec(),
        });
    }

    pub fn scroll_px(&self, dy: i32) {
        self.scroll_px2(dy, false);
    }

    pub fn scroll_px2(&self, dy: i32, inverted: bool) {
        self.common.event(InputEvent::AxisSource {
            source: AxisSource::Finger,
        });
        self.common.event(InputEvent::AxisPx {
            dist: dy as f64,
            axis: ScrollAxis::Vertical,
            inverted,
        });
        self.common.event(InputEvent::AxisFrame {
            time_usec: self.common.state.now_usec(),
        });
    }

    pub fn swipe_begin(&self, finger_count: u32) {
        self.common.event(InputEvent::SwipeBegin {
            time_usec: self.common.state.now_usec(),
            finger_count,
        });
    }

    pub fn swipe_update(&self, dx: Fixed, dy: Fixed) {
        self.common.event(InputEvent::SwipeUpdate {
            time_usec: self.common.state.now_usec(),
            dx,
            dy,
            dx_unaccelerated: dx,
            dy_unaccelerated: dy,
        });
    }

    pub fn swipe_end(&self, cancelled: bool) {
        self.common.event(InputEvent::SwipeEnd {
            time_usec: self.common.state.now_usec(),
            cancelled,
        });
    }

    pub fn pinch_begin(&self, finger_count: u32) {
        self.common.event(InputEvent::PinchBegin {
            time_usec: self.common.state.now_usec(),
            finger_count,
        });
    }

    pub fn pinch_update(&self, dx: Fixed, dy: Fixed, scale: Fixed, rotation: Fixed) {
        self.common.event(InputEvent::PinchUpdate {
            time_usec: self.common.state.now_usec(),
            dx,
            dy,
            dx_unaccelerated: dx,
            dy_unaccelerated: dy,
            scale,
            rotation,
        });
    }

    pub fn pinch_end(&self, cancelled: bool) {
        self.common.event(InputEvent::PinchEnd {
            time_usec: self.common.state.now_usec(),
            cancelled,
        });
    }

    pub fn hold_begin(&self, finger_count: u32) {
        self.common.event(InputEvent::HoldBegin {
            time_usec: self.common.state.now_usec(),
            finger_count,
        });
    }

    pub fn hold_end(&self, cancelled: bool) {
        self.common.event(InputEvent::HoldEnd {
            time_usec: self.common.state.now_usec(),
            cancelled,
        });
    }
}

pub struct TestBackendKb {
    pub common: TestInputDeviceCommon,
}

pub struct PressedKey {
    kb: Rc<TestBackendKb>,
    key: u32,
}

impl Drop for PressedKey {
    fn drop(&mut self) {
        self.kb.common.event(InputEvent::Key {
            time_usec: self.kb.common.state.now_usec(),
            key: self.key,
            state: KeyState::Released,
        });
    }
}

impl TestBackendKb {
    pub fn press(self: &Rc<Self>, key: u32) -> PressedKey {
        self.common.event(InputEvent::Key {
            time_usec: self.common.state.now_usec(),
            key,
            state: KeyState::Pressed,
        });
        PressedKey {
            kb: self.clone(),
            key,
        }
    }
}

pub struct TestBackendTouchpad {
    pub common: TestInputDeviceCommon,
    pub scroll_methods: StaticCopyMap<InputDeviceScrollMethod, bool>,
    pub left_handed: Cell<bool>,
    pub accel_profile: Cell<InputDeviceAccelProfile>,
    pub accel_speed: Cell<f64>,
    pub transform_matrix: Cell<TransformMatrix>,
    pub calibration_matrix: Cell<[[f32; 3]; 2]>,
    pub tap_enabled: Cell<bool>,
    pub drag_enabled: Cell<bool>,
    pub drag_lock_enabled: Cell<bool>,
    pub natural_scrolling_enabled: Cell<bool>,
    pub click_method: Cell<InputDeviceClickMethod>,
    pub middle_button_emulation_enabled: Cell<bool>,
    pub scroll_method: Cell<InputDeviceScrollMethod>,
    pub scroll_button: Cell<Option<InputEventCode>>,
    pub scroll_button_lock: Cell<bool>,
    pub disable_while_typing: Cell<bool>,
}

impl InputDevice for TestBackendTouchpad {
    fn id(&self) -> InputDeviceId {
        self.common.id
    }

    fn removed(&self) -> bool {
        self.common.removed.get()
    }

    fn event(&self) -> Option<InputEvent> {
        self.common.events.pop()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.common.on_change.set(Some(cb));
    }

    fn grab(&self, _grab: bool) {}

    fn has_capability(&self, cap: InputDeviceCapability) -> bool {
        self.common.capabilities.contains(&cap)
    }

    fn left_handed(&self) -> Option<bool> {
        Some(self.left_handed.get())
    }

    fn set_left_handed(&self, left_handed: bool) {
        self.left_handed.set(left_handed);
    }

    fn accel_profile(&self) -> Option<InputDeviceAccelProfile> {
        Some(self.accel_profile.get())
    }

    fn set_accel_profile(&self, profile: InputDeviceAccelProfile) {
        self.accel_profile.set(profile);
    }

    fn accel_speed(&self) -> Option<f64> {
        Some(self.accel_speed.get())
    }

    fn set_accel_speed(&self, speed: f64) {
        self.accel_speed.set(speed);
    }

    fn transform_matrix(&self) -> Option<TransformMatrix> {
        Some(self.transform_matrix.get())
    }

    fn set_transform_matrix(&self, matrix: TransformMatrix) {
        self.transform_matrix.set(matrix);
    }

    fn calibration_matrix(&self) -> Option<[[f32; 3]; 2]> {
        Some(self.calibration_matrix.get())
    }

    fn set_calibration_matrix(&self, m: [[f32; 3]; 2]) {
        self.calibration_matrix.set(m);
    }

    fn name(&self) -> Rc<String> {
        self.common.name.clone()
    }

    fn tap_enabled(&self) -> Option<bool> {
        Some(self.tap_enabled.get())
    }

    fn set_tap_enabled(&self, enabled: bool) {
        self.tap_enabled.set(enabled);
    }

    fn drag_enabled(&self) -> Option<bool> {
        Some(self.drag_enabled.get())
    }

    fn set_drag_enabled(&self, enabled: bool) {
        self.drag_enabled.set(enabled);
    }

    fn drag_lock_enabled(&self) -> Option<bool> {
        Some(self.drag_lock_enabled.get())
    }

    fn set_drag_lock_enabled(&self, enabled: bool) {
        self.drag_lock_enabled.set(enabled);
    }

    fn natural_scrolling_enabled(&self) -> Option<bool> {
        Some(self.natural_scrolling_enabled.get())
    }

    fn set_natural_scrolling_enabled(&self, enabled: bool) {
        self.natural_scrolling_enabled.set(enabled);
    }

    fn click_method(&self) -> Option<InputDeviceClickMethod> {
        Some(self.click_method.get())
    }

    fn set_click_method(&self, method: InputDeviceClickMethod) {
        self.click_method.set(method);
    }

    fn middle_button_emulation_enabled(&self) -> Option<bool> {
        Some(self.middle_button_emulation_enabled.get())
    }

    fn set_middle_button_emulation_enabled(&self, enabled: bool) {
        self.middle_button_emulation_enabled.set(enabled);
    }

    fn scroll_methods(&self) -> StaticCopyMap<InputDeviceScrollMethod, bool> {
        self.scroll_methods
    }

    fn scroll_method(&self) -> Option<InputDeviceScrollMethod> {
        Some(self.scroll_method.get())
    }

    fn set_scroll_method(&self, method: InputDeviceScrollMethod) {
        self.scroll_method.set(method);
    }

    fn scroll_button(&self) -> Option<InputEventCode> {
        self.scroll_button.get()
    }

    fn set_scroll_button(&self, button: Option<InputEventCode>) {
        self.scroll_button.set(button);
    }

    fn scroll_button_lock(&self) -> Option<bool> {
        Some(self.scroll_button_lock.get())
    }

    fn set_scroll_button_lock(&self, enabled: bool) {
        self.scroll_button_lock.set(enabled);
    }

    fn disable_while_typing(&self) -> Option<bool> {
        Some(self.disable_while_typing.get())
    }

    fn set_disable_while_typing(&self, enabled: bool) {
        self.disable_while_typing.set(enabled);
    }
}

pub struct TestBackendTablet {
    pub common: TestInputDeviceCommon,
    pub init: TabletInit,
}

pub struct TestBackendTabletTool {
    pub tablet: Rc<TestBackendTablet>,
    pub init: TabletToolInit,
}

impl TestBackendTablet {
    pub fn add_tool(
        self: &Rc<Self>,
        type_: TabletToolType,
        capabilities: Vec<TabletToolCapability>,
    ) -> TestBackendTabletTool {
        let state = &self.common.state;
        let init = TabletToolInit {
            tablet_id: self.init.id,
            id: state.tablet_tool_ids.next(),
            type_,
            hardware_serial: 0xabcd,
            hardware_id_wacom: 0x802,
            capabilities,
        };
        self.common.event(InputEvent::TabletToolAdded {
            time_usec: state.now_usec(),
            init: Box::new(init.clone()),
        });
        TestBackendTabletTool {
            tablet: self.clone(),
            init,
        }
    }

    pub fn remove(&self) {
        self.common.removed.set(true);
        if let Some(oc) = self.common.on_change.get() {
            oc();
        }
    }
}

impl TestBackendTabletTool {
    fn changes(&self, changes: TabletToolChanges) {
        let common = &self.tablet.common;
        common.event(InputEvent::TabletToolChanged {
            time_usec: common.state.now_usec(),
            id: self.init.id,
            changes: Box::new(changes),
        });
    }

    pub fn move_to(&self, x_normed: f64, y_normed: f64) {
        self.changes(TabletToolChanges {
            pos: Some(TabletTool2dChange {
                x: TabletToolPositionChange {
                    x: x_normed,
                    dx: 0.0,
                },
                y: TabletToolPositionChange {
                    x: y_normed,
                    dx: 0.0,
                },
            }),
            ..Default::default()
        });
    }

    pub fn move_to_abs(&self, x: f64, y: f64) {
        let rect = self.tablet.common.state.root.node_state[LiveTL]
            .extents
            .get();
        self.move_to(
            (x - rect.x1() as f64) / rect.width() as f64,
            (y - rect.y1() as f64) / rect.height() as f64,
        );
    }

    pub fn set_down(&self, down: bool) {
        self.changes(TabletToolChanges {
            down: Some(down),
            ..Default::default()
        });
    }

    pub fn button(&self, button: u32, state: ToolButtonState) {
        let common = &self.tablet.common;
        common.event(InputEvent::TabletToolButton {
            time_usec: common.state.now_usec(),
            id: self.init.id,
            button,
            state,
        });
    }

    pub fn remove(&self) {
        let common = &self.tablet.common;
        common.event(InputEvent::TabletToolRemoved {
            time_usec: common.state.now_usec(),
            id: self.init.id,
        });
    }
}

pub struct TestBackendInputDevice {
    pub common: TestInputDeviceCommon,
    pub tablet_pad: Option<TabletPadInit>,
    pub enabled_leds: Cell<Leds>,
    pub accel_speed: Cell<Option<f64>>,
    pub tap_enabled: Cell<Option<bool>>,
    pub drag_enabled: Cell<Option<bool>>,
    pub drag_lock_enabled: Cell<Option<bool>>,
    pub natural_scrolling_enabled: Cell<Option<bool>>,
    pub click_method: Cell<Option<InputDeviceClickMethod>>,
    pub middle_button_emulation_enabled: Cell<Option<bool>>,
    pub scroll_method: Cell<Option<InputDeviceScrollMethod>>,
    pub scroll_button: Cell<Option<Option<InputEventCode>>>,
    pub scroll_button_lock: Cell<Option<bool>>,
    pub disable_while_typing: Cell<Option<bool>>,
    pub calibration_matrix: Cell<Option<[[f32; 3]; 2]>>,
}

impl TestBackendInputDevice {
    pub fn send(&self, event: InputEvent) {
        self.common.event(event);
    }

    pub fn now(&self) -> u64 {
        self.common.state.now_usec()
    }

    pub fn remove(&self) {
        self.common.removed.set(true);
        if let Some(oc) = self.common.on_change.get() {
            oc();
        }
    }
}

impl TestInputDevice for TestBackendInputDevice {
    fn common(&self) -> &TestInputDeviceCommon {
        &self.common
    }

    fn set_accel_speed(&self, speed: f64) {
        self.accel_speed.set(Some(speed));
    }

    fn set_tap_enabled(&self, enabled: bool) {
        self.tap_enabled.set(Some(enabled));
    }

    fn set_drag_enabled(&self, enabled: bool) {
        self.drag_enabled.set(Some(enabled));
    }

    fn set_drag_lock_enabled(&self, enabled: bool) {
        self.drag_lock_enabled.set(Some(enabled));
    }

    fn set_natural_scrolling_enabled(&self, enabled: bool) {
        self.natural_scrolling_enabled.set(Some(enabled));
    }

    fn set_click_method(&self, method: InputDeviceClickMethod) {
        self.click_method.set(Some(method));
    }

    fn set_middle_button_emulation_enabled(&self, enabled: bool) {
        self.middle_button_emulation_enabled.set(Some(enabled));
    }

    fn set_scroll_method(&self, method: InputDeviceScrollMethod) {
        self.scroll_method.set(Some(method));
    }

    fn set_scroll_button(&self, button: Option<InputEventCode>) {
        self.scroll_button.set(Some(button));
    }

    fn set_scroll_button_lock(&self, enabled: bool) {
        self.scroll_button_lock.set(Some(enabled));
    }

    fn set_disable_while_typing(&self, enabled: bool) {
        self.disable_while_typing.set(Some(enabled));
    }

    fn set_enabled_leds(&self, leds: Leds) {
        self.enabled_leds.set(leds);
    }

    fn set_calibration_matrix(&self, m: [[f32; 3]; 2]) {
        self.calibration_matrix.set(Some(m));
    }

    fn tablet_pad_info(&self) -> Option<Box<TabletPadInit>> {
        self.tablet_pad.clone().map(Box::new)
    }
}

impl TestInputDevice for TestBackendTablet {
    fn common(&self) -> &TestInputDeviceCommon {
        &self.common
    }

    fn tablet_info(&self) -> Option<Box<TabletInit>> {
        Some(Box::new(self.init.clone()))
    }
}

pub struct TestBackendTabletPad {
    pub common: TestInputDeviceCommon,
    pub init: TabletPadInit,
}

impl TestBackendTabletPad {
    pub fn event(&self, event: InputEvent) {
        self.common.event(event);
    }

    pub fn now_usec(&self) -> u64 {
        self.common.state.now_usec()
    }

    pub fn button(&self, button: u32, state: PadButtonState) {
        self.event(InputEvent::TabletPadButton {
            time_usec: self.now_usec(),
            id: self.init.id,
            button,
            state,
        });
    }

    pub fn mode_switch(&self, group: u32, mode: u32) {
        self.event(InputEvent::TabletPadModeSwitch {
            time_usec: self.now_usec(),
            pad: self.init.id,
            group,
            mode,
        });
    }

    pub fn ring(&self, ring: u32, source: Option<TabletRingEventSource>, angle: Option<f64>) {
        self.event(InputEvent::TabletPadRing {
            time_usec: self.now_usec(),
            pad: self.init.id,
            ring,
            source,
            angle,
        });
    }

    pub fn strip(&self, strip: u32, source: Option<TabletStripEventSource>, position: Option<f64>) {
        self.event(InputEvent::TabletPadStrip {
            time_usec: self.now_usec(),
            pad: self.init.id,
            strip,
            source,
            position,
        });
    }

    pub fn dial(&self, dial: u32, value120: i32) {
        self.event(InputEvent::TabletPadDial {
            time_usec: self.now_usec(),
            pad: self.init.id,
            dial,
            value120,
        });
    }

    pub fn remove(&self) {
        self.common.removed.set(true);
        if let Some(oc) = self.common.on_change.get() {
            oc();
        }
    }
}

impl TestInputDevice for TestBackendTabletPad {
    fn common(&self) -> &TestInputDeviceCommon {
        &self.common
    }

    fn tablet_pad_info(&self) -> Option<Box<TabletPadInit>> {
        Some(Box::new(self.init.clone()))
    }
}

impl TestInputDevice for TestBackendKb {
    fn common(&self) -> &TestInputDeviceCommon {
        &self.common
    }
}

impl TestInputDevice for TestBackendMouse {
    fn common(&self) -> &TestInputDeviceCommon {
        &self.common
    }

    fn set_left_handed(&self, left_handed: bool) {
        self.left_handed.set(left_handed);
    }

    fn set_accel_profile(&self, profile: InputDeviceAccelProfile) {
        self.accel_profile.set(profile);
    }

    fn set_accel_speed(&self, speed: f64) {
        self.accel_speed.set(speed);
    }

    fn set_transform_matrix(&self, matrix: TransformMatrix) {
        self.transform_matrix.set(matrix);
    }
}

pub struct TestInputDeviceCommon {
    pub id: InputDeviceId,
    removed: Cell<bool>,
    events: SyncQueue<InputEvent>,
    on_change: CloneCell<Option<Rc<dyn Fn()>>>,
    capabilities: CopyHashMap<InputDeviceCapability, ()>,
    name: Rc<String>,
    state: Rc<State>,
}

impl TestInputDeviceCommon {
    pub fn event(&self, e: InputEvent) {
        self.events.push(e);
        if let Some(oc) = self.on_change.get() {
            oc();
        }
    }
}

trait TestInputDevice: InputDevice {
    fn common(&self) -> &TestInputDeviceCommon;

    fn set_left_handed(&self, left_handed: bool) {
        let _ = left_handed;
    }

    fn set_accel_profile(&self, profile: InputDeviceAccelProfile) {
        let _ = profile;
    }

    fn set_accel_speed(&self, speed: f64) {
        let _ = speed;
    }

    fn set_transform_matrix(&self, matrix: TransformMatrix) {
        let _ = matrix;
    }

    fn set_tap_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_drag_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_drag_lock_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_natural_scrolling_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_click_method(&self, method: InputDeviceClickMethod) {
        let _ = method;
    }

    fn set_middle_button_emulation_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_scroll_method(&self, method: InputDeviceScrollMethod) {
        let _ = method;
    }

    fn set_scroll_button(&self, button: Option<InputEventCode>) {
        let _ = button;
    }

    fn set_scroll_button_lock(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_disable_while_typing(&self, enabled: bool) {
        let _ = enabled;
    }

    fn tablet_info(&self) -> Option<Box<TabletInit>> {
        None
    }

    fn tablet_pad_info(&self) -> Option<Box<TabletPadInit>> {
        None
    }

    fn set_enabled_leds(&self, leds: Leds) {
        let _ = leds;
    }

    fn set_calibration_matrix(&self, m: [[f32; 3]; 2]) {
        let _ = m;
    }
}

impl<T: TestInputDevice> InputDevice for T {
    fn id(&self) -> InputDeviceId {
        self.common().id
    }

    fn removed(&self) -> bool {
        self.common().removed.get()
    }

    fn event(&self) -> Option<InputEvent> {
        self.common().events.pop()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.common().on_change.set(Some(cb));
    }

    fn grab(&self, _grab: bool) {
        // nothing
    }

    fn has_capability(&self, cap: InputDeviceCapability) -> bool {
        self.common().capabilities.contains(&cap)
    }

    fn set_left_handed(&self, left_handed: bool) {
        <Self as TestInputDevice>::set_left_handed(self, left_handed);
    }

    fn set_accel_profile(&self, profile: InputDeviceAccelProfile) {
        <Self as TestInputDevice>::set_accel_profile(self, profile);
    }

    fn set_accel_speed(&self, speed: f64) {
        <Self as TestInputDevice>::set_accel_speed(self, speed);
    }

    fn set_transform_matrix(&self, matrix: TransformMatrix) {
        <Self as TestInputDevice>::set_transform_matrix(self, matrix);
    }

    fn name(&self) -> Rc<String> {
        self.common().name.clone()
    }

    fn dev_t(&self) -> Option<dev_t> {
        None
    }

    fn set_tap_enabled(&self, enabled: bool) {
        <Self as TestInputDevice>::set_tap_enabled(self, enabled);
    }

    fn set_drag_enabled(&self, enabled: bool) {
        <Self as TestInputDevice>::set_drag_enabled(self, enabled);
    }

    fn set_drag_lock_enabled(&self, enabled: bool) {
        <Self as TestInputDevice>::set_drag_lock_enabled(self, enabled);
    }

    fn set_natural_scrolling_enabled(&self, enabled: bool) {
        <Self as TestInputDevice>::set_natural_scrolling_enabled(self, enabled);
    }

    fn set_click_method(&self, method: InputDeviceClickMethod) {
        <Self as TestInputDevice>::set_click_method(self, method);
    }

    fn set_middle_button_emulation_enabled(&self, enabled: bool) {
        <Self as TestInputDevice>::set_middle_button_emulation_enabled(self, enabled);
    }

    fn set_scroll_method(&self, method: InputDeviceScrollMethod) {
        <Self as TestInputDevice>::set_scroll_method(self, method);
    }

    fn set_scroll_button(&self, button: Option<InputEventCode>) {
        <Self as TestInputDevice>::set_scroll_button(self, button);
    }

    fn set_scroll_button_lock(&self, enabled: bool) {
        <Self as TestInputDevice>::set_scroll_button_lock(self, enabled);
    }

    fn set_disable_while_typing(&self, enabled: bool) {
        <Self as TestInputDevice>::set_disable_while_typing(self, enabled);
    }

    fn tablet_info(&self) -> Option<Box<TabletInit>> {
        <Self as TestInputDevice>::tablet_info(self)
    }

    fn tablet_pad_info(&self) -> Option<Box<TabletPadInit>> {
        <Self as TestInputDevice>::tablet_pad_info(self)
    }

    fn set_enabled_leds(&self, leds: Leds) {
        <Self as TestInputDevice>::set_enabled_leds(self, leds);
    }

    fn set_calibration_matrix(&self, m: [[f32; 3]; 2]) {
        <Self as TestInputDevice>::set_calibration_matrix(self, m);
    }
}

pub struct TestDrmDevice {
    id: DrmDeviceId,
    dev_t: dev_t,
    pub make_render_device_calls: NumCell<u32>,
    pub direct_scanout_set: Cell<Option<bool>>,
    pub flip_margin_set: Cell<Option<u64>>,
    pub plane_color_pipelines_set: Cell<Option<bool>>,
}

impl BackendDrmDevice for TestDrmDevice {
    fn id(&self) -> DrmDeviceId {
        self.id
    }

    fn event(&self) -> Option<DrmEvent> {
        None
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        let _ = cb;
    }

    fn dev_t(&self) -> dev_t {
        self.dev_t
    }

    fn make_render_device(&self) {
        self.make_render_device_calls.fetch_add(1);
    }

    fn set_gfx_api(&self, api: GfxApi) {
        let _ = api;
    }

    fn gfx_api(&self) -> GfxApi {
        GfxApi::Vulkan
    }

    fn version(&self) -> Result<DrmVersion, DrmError> {
        Err(DrmError::NoDeviceNodes)
    }

    fn set_direct_scanout_enabled(&self, enabled: bool) {
        self.direct_scanout_set.set(Some(enabled));
    }

    fn is_render_device(&self) -> bool {
        true
    }

    fn set_flip_margin(&self, margin: u64) {
        self.flip_margin_set.set(Some(margin));
    }

    fn set_use_plane_color_pipelines(&self, use_plane_color_pipelines: bool) {
        self.plane_color_pipelines_set
            .set(Some(use_plane_color_pipelines));
    }
}
