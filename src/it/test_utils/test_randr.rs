use crate::backend::BackendConnectorState;
use crate::backend::BackendDrmDevice;
use crate::backend::BackendEvent;
use crate::backend::ConnectorKernelId;
use crate::backend::DrmDeviceId;
use crate::backend::DrmEvent;
use crate::backend::Mode;
use crate::format::XRGB8888;
use crate::gfx_api::GfxApi;
use crate::ifs::wp_drm_lease_device_v1::WpDrmLeaseDeviceV1Global;
use crate::it::test_backend::TestConnector;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_randr::TestJayRandrEvent;
use crate::it::testrun::TestRun;
use crate::state::DrmDevData;
use crate::utils::numcell::NumCell;
use crate::video::drm::ConnectorType;
use crate::video::drm::DrmError;
use crate::video::drm::DrmVersion;
use jay_config::PciId;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use uapi::c::dev_t;

pub struct TestRandrDrmDevice {
    pub id: DrmDeviceId,
    pub gfx_api: Cell<GfxApi>,
    pub render_device_requests: NumCell<u32>,
    pub direct_scanout: Cell<Option<bool>>,
    pub flip_margin: Cell<Option<u64>>,
    pub use_plane_color_pipelines: Cell<Option<bool>>,
    pub supports_plane_color_pipelines: Cell<bool>,
}

#[derive(Default)]
pub struct TestRandrDrmDeviceProps {
    pub syspath: Option<&'static str>,
    pub devnode: Option<&'static str>,
    pub vendor: Option<&'static str>,
    pub model: Option<&'static str>,
    pub pci_id: Option<PciId>,
    pub supports_plane_color_pipelines: bool,
}

impl BackendDrmDevice for TestRandrDrmDevice {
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
        0
    }

    fn make_render_device(&self) {
        self.render_device_requests.fetch_add(1);
    }

    fn set_gfx_api(&self, api: GfxApi) {
        self.gfx_api.set(api);
    }

    fn gfx_api(&self) -> GfxApi {
        self.gfx_api.get()
    }

    fn version(&self) -> Result<DrmVersion, DrmError> {
        Err(DrmError::NoDeviceNodes)
    }

    fn set_direct_scanout_enabled(&self, enabled: bool) {
        self.direct_scanout.set(Some(enabled));
    }

    fn is_render_device(&self) -> bool {
        false
    }

    fn set_flip_margin(&self, margin: u64) {
        self.flip_margin.set(Some(margin));
    }

    fn set_use_plane_color_pipelines(&self, use_plane_color_pipelines: bool) {
        self.use_plane_color_pipelines
            .set(Some(use_plane_color_pipelines));
    }

    fn use_plane_color_pipelines(&self) -> bool {
        self.use_plane_color_pipelines.get().unwrap_or_default()
    }

    fn supports_plane_color_pipelines(&self) -> bool {
        self.supports_plane_color_pipelines.get()
    }
}

impl TestRun {
    pub fn add_randr_drm_device(&self, props: TestRandrDrmDeviceProps) -> Rc<TestRandrDrmDevice> {
        let id = self.state.drm_dev_ids.next();
        let dev = Rc::new(TestRandrDrmDevice {
            id,
            gfx_api: Cell::new(GfxApi::Vulkan),
            render_device_requests: NumCell::new(0),
            direct_scanout: Default::default(),
            flip_margin: Default::default(),
            use_plane_color_pipelines: Default::default(),
            supports_plane_color_pipelines: Cell::new(props.supports_plane_color_pipelines),
        });
        let data = Rc::new(DrmDevData {
            id,
            dev: dev.clone(),
            handler: Default::default(),
            connectors: Default::default(),
            dev_t: 0,
            dev_ts: Default::default(),
            syspath: props.syspath.map(|s| s.to_string()),
            devnode: props.devnode.map(|s| s.to_string()),
            vendor: props.vendor.map(|s| s.to_string()),
            model: props.model.map(|s| s.to_string()),
            pci_id: props.pci_id,
            lease_global: Rc::new(WpDrmLeaseDeviceV1Global {
                name: self.state.globals.name(),
                device: id,
                bindings: Default::default(),
            }),
            copy_device: None,
            id_device: None,
        });
        self.state.drm_devs.set(id, data);
        dev
    }

    pub fn randr_connector_state(&self, mode: Mode) -> BackendConnectorState {
        BackendConnectorState {
            serial: self.state.backend_connector_state_serials.next(),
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
        }
    }

    pub fn add_randr_connector(
        &self,
        ty: ConnectorType,
        drm_dev: Option<DrmDeviceId>,
        state: BackendConnectorState,
    ) -> Rc<TestConnector> {
        let connector = Rc::new(TestConnector {
            id: self.state.connector_ids.next(),
            drm_dev_id: drm_dev,
            kernel_id: ConnectorKernelId { ty, idx: 1 },
            events: Default::default(),
            idle: Default::default(),
            damage_calls: NumCell::new(0),
            state: RefCell::new(state),
            scanout_formats: Default::default(),
            gamma_lut_size: Default::default(),
            fail_transactions: Default::default(),
        });
        self.state
            .backend_events
            .push(BackendEvent::NewConnector(connector.clone()));
        connector
    }
}

pub fn randr_object_events(
    events: &[TestJayRandrEvent],
    first: &TestJayRandrEvent,
) -> TestResult<Vec<TestJayRandrEvent>> {
    let Some(start) = events.iter().position(|e| e == first) else {
        bail!("Randr did not send {:?}", first);
    };
    let len = events[start + 1..]
        .iter()
        .position(|e| {
            matches!(
                e,
                TestJayRandrEvent::Global { .. }
                    | TestJayRandrEvent::DrmDevice { .. }
                    | TestJayRandrEvent::Connector { .. }
            )
        })
        .unwrap_or(events.len() - start - 1);
    Ok(events[start..start + 1 + len].to_vec())
}
