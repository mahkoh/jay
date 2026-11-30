use crate::async_engine::Phase;
use crate::async_engine::SpawnedFuture;
use crate::backend::BackendColorSpace;
use crate::backend::BackendConnectorState;
use crate::backend::BackendDrmDevice;
use crate::backend::BackendDrmLease;
use crate::backend::BackendDrmLessee;
use crate::backend::BackendEotfs;
use crate::backend::BackendEvent;
use crate::backend::BackendGammaLut;
use crate::backend::BackendLuminance;
use crate::backend::Connector;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorId;
use crate::backend::ConnectorKernelId;
use crate::backend::DrmDeviceId;
use crate::backend::HardwareCursor;
use crate::backend::HardwareCursorUpdate;
use crate::backend::Mode;
use crate::backend::MonitorInfo;
use crate::backend::ScanoutFormats;
use crate::backend::transaction::BackendConnectorTransaction;
use crate::backend::transaction::BackendConnectorTransactionError;
use crate::backend::transaction::BackendConnectorTransactionType;
use crate::backend::transaction::BackendConnectorTransactionTypeDyn;
use crate::backends::metal::MetalBackend;
use crate::backends::metal::MetalError;
use crate::backends::metal::allocator::RenderBuffer;
use crate::backends::metal::present::DEFAULT_POST_COMMIT_MARGIN;
use crate::backends::metal::present::DEFAULT_PRE_COMMIT_MARGIN;
use crate::backends::metal::present::DirectScanoutCache;
use crate::backends::metal::present::DirectScanoutKey;
use crate::backends::metal::present::MetalDirectScanoutError;
use crate::backends::metal::present::POST_COMMIT_MARGIN_DELTA;
use crate::backends::metal::present::PresentFbCore;
use crate::backends::metal::transaction::DrmConnectorState;
use crate::backends::metal::transaction::DrmConnectorStateProps;
use crate::backends::metal::transaction::DrmCrtcState;
use crate::backends::metal::transaction::DrmCrtcStateProps;
use crate::backends::metal::transaction::DrmPlaneState;
use crate::backends::metal::transaction::DrmPlaneStateProps;
use crate::backends::metal::transaction::MetalDeviceTransaction;
use crate::backends::metal::video::metal_cm::MetalCmConnector;
use crate::backends::metal::video::metal_cm::MetalCmCrtc;
use crate::backends::metal::video::metal_cm::MetalCmDevice;
use crate::backends::metal::video::metal_cm::MetalCmPlane;
use crate::cmm::cmm_description::ColorDescription;
use crate::cmm::cmm_primaries::Primaries;
use crate::cmm::cmm_render_intent::RenderIntent;
use crate::copy_device::CopyDevice;
use crate::copy_device::CopyDeviceRegistry;
use crate::edid::CtaDataBlock;
use crate::edid::Descriptor;
use crate::edid::EdidExtension;
use crate::env::JAY_NO_INTEL_CCS_SCANOUT;
use crate::format::Format;
use crate::format::XRGB8888;
use crate::gfx_api::FdSync;
use crate::gfx_api::GfxApi;
use crate::gfx_api::GfxContext;
use crate::gfx_api::GfxFramebuffer;
use crate::ifs::wl_output::OutputId;
use crate::state::State;
use crate::tree::OutputNode;
use crate::tree::PF_HW_COMPLETION;
use crate::tree::PF_LOCKED;
use crate::tree::PF_VRR;
use crate::tree::PF_VSYNC;
use crate::tree::PF_ZERO_COPY;
use crate::utils::asyncevent::AsyncEvent;
use crate::utils::bhash::BHashMap;
use crate::utils::bhash::BHashSet;
use crate::utils::binary_search_map::BinarySearchMap;
use crate::utils::bitflags::BitflagsExt;
use crate::utils::cell_ext::CellExt;
use crate::utils::clonecell::CloneCell;
use crate::utils::copyhashmap::CopyHashMap;
use crate::utils::errorfmt::ErrorFmt;
use crate::utils::fuse::fuse_inode::FuseInodeWithKey;
use crate::utils::fx_hash::FHashSet;
use crate::utils::geometric_decay::GeometricDecay;
use crate::utils::hash_map_ext::HashMapExt;
use crate::utils::liveness::Liveness;
use crate::utils::numcell::NumCell;
use crate::utils::obj_and_id::ObjWithIdOptExt;
use crate::utils::object_registry::CachedObjectRegistry;
use crate::utils::object_registry::ObjectRegistry;
use crate::utils::on_change::OnChange;
use crate::utils::opaque_cell::OpaqueCell;
use crate::utils::ordered_float::F64;
use crate::utils::static_text::StaticText;
use crate::utils::udev::UdevDevice;
use crate::video::INVALID_MODIFIER;
use crate::video::Modifier;
use crate::video::allocator::Allocator;
use crate::video::dmabuf::DmaBufId;
use crate::video::drm::ConnectorStatus;
use crate::video::drm::ConnectorType;
use crate::video::drm::DRM_CLIENT_CAP_ATOMIC;
use crate::video::drm::DRM_CLIENT_CAP_PLANE_COLOR_PIPELINE;
use crate::video::drm::DrmBlob;
use crate::video::drm::DrmCardResources;
use crate::video::drm::DrmConnector;
use crate::video::drm::DrmCrtc;
use crate::video::drm::DrmEncoder;
use crate::video::drm::DrmError;
use crate::video::drm::DrmEvent;
use crate::video::drm::DrmFb;
use crate::video::drm::DrmLease;
use crate::video::drm::DrmMaster;
use crate::video::drm::DrmModeInfo;
use crate::video::drm::DrmObject;
use crate::video::drm::DrmPlane;
use crate::video::drm::DrmProperty;
use crate::video::drm::DrmPropertyDefinition;
use crate::video::drm::DrmPropertyType;
use crate::video::drm::DrmPropertyValue;
use crate::video::drm::DrmVersion;
use crate::video::drm::PrepareDrmObjectProperties;
use crate::video::drm::drm_mode_modeinfo;
use crate::video::drm::hdr_output_metadata;
use bstr::BString;
use bstr::ByteSlice;
use hashbrown::hash_map::Entry;
use jay_algorithms::oserror::OsError;
use jay_proc::GetLiveness;
use jay_proc::jay_clone;
use linearize::Linearize;
use linearize::StaticCopyMap;
use std::cell::Cell;
use std::cell::OnceCell;
use std::cell::RefCell;
use std::ffi::CString;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::mem;
use std::ops::DerefMut;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::c;
use uapi::c::dev_t;

pub mod metal_cm;

pub struct PendingDrmDevice {
    pub id: DrmDeviceId,
    pub devnum: dev_t,
    pub devnode: CString,
}

#[derive(Debug, GetLiveness)]
pub struct MetalRenderContext {
    pub dev_id: DrmDeviceId,
    pub gfx: Rc<dyn GfxContext>,
    pub master: Rc<DrmMaster>,
    pub allocator: Rc<Allocator>,
    pub devnode: CString,
    pub copy_device: Rc<CopyDeviceHolder>,
    liveness: Liveness,
}

pub struct CopyDeviceHolder {
    registry: Rc<CopyDeviceRegistry>,
    pub id: DrmDeviceId,
    pub devnum: dev_t,
    pub dev: OnceCell<Option<Rc<CopyDevice>>>,
}

impl Debug for CopyDeviceHolder {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CopyDeviceHolder").finish_non_exhaustive()
    }
}

#[derive(Copy, Clone, Default)]
pub struct MetalDrmVendor {
    pub is_nvidia: bool,
    pub is_amd: bool,
}

pub struct MetalDrmDevice {
    pub backend: Rc<MetalBackend>,
    pub id: DrmDeviceId,
    pub devnum: dev_t,
    pub devnode: CString,
    pub master: Rc<DrmMaster>,
    pub supports_kms: bool,
    pub crtcs: BHashMap<DrmCrtc, Rc<MetalCrtc>>,
    pub encoders: BHashMap<DrmEncoder, Rc<MetalEncoder>>,
    pub planes: BHashMap<DrmPlane, Rc<MetalPlane>>,
    pub cursor_width: u64,
    pub cursor_height: u64,
    pub supports_async_commit: bool,
    pub handle_events: HandleEvents,
    pub ctx: CloneCell<Rc<MetalRenderContext>>,
    pub copy_device: Rc<CopyDeviceHolder>,
    pub on_change: OnChange<crate::backend::DrmEvent>,
    pub direct_scanout_enabled: Cell<Option<bool>>,
    pub vendor: MetalDrmVendor,
    lease_ids: MetalLeaseIds,
    pub leases: CopyHashMap<MetalLeaseId, MetalLeaseData>,
    pub leases_to_break: CopyHashMap<MetalLeaseId, MetalLeaseData>,
    pub paused: Cell<bool>,
    pub min_post_commit_margin: Cell<u64>,
    pub supports_plane_color_pipelines: bool,
    pub use_plane_color_pipelines: Cell<bool>,
    cm: MetalCmDevice,
}

impl Debug for MetalDrmDevice {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetalDrmDevice").finish_non_exhaustive()
    }
}

impl MetalDrmDevice {
    pub fn is_render_device(&self) -> bool {
        if let Some(ctx) = self.backend.ctx.get() {
            return ctx.dev_id == self.id;
        }
        false
    }
}

impl BackendDrmDevice for MetalDrmDevice {
    fn id(&self) -> DrmDeviceId {
        self.id
    }

    fn event(&self) -> Option<crate::backend::DrmEvent> {
        self.on_change.events.pop()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.on_change.on_change.set(Some(cb));
    }

    fn dev_t(&self) -> dev_t {
        self.devnum
    }

    fn make_render_device(&self) {
        self.backend.make_render_device(&self, false);
    }

    fn set_gfx_api(&self, api: GfxApi) {
        self.backend.set_gfx_api(self, api);
    }

    fn gfx_api(&self) -> GfxApi {
        self.ctx.get().gfx.gfx_api()
    }

    fn version(&self) -> Result<DrmVersion, DrmError> {
        self.master.version()
    }

    fn set_direct_scanout_enabled(&self, enabled: bool) {
        self.direct_scanout_enabled.set(Some(enabled));
    }

    fn is_render_device(&self) -> bool {
        Some(self.id) == self.backend.ctx.get().map(|c| c.dev_id)
    }

    fn direct_scanout_enabled(&self) -> bool {
        self.direct_scanout_enabled
            .get()
            .unwrap_or(self.backend.state.direct_scanout_enabled.get())
    }

    fn create_lease(
        self: Rc<Self>,
        lessee: Rc<dyn BackendDrmLessee>,
        connector_ids: &[ConnectorId],
    ) {
        let Some(data) = self.backend.device_holder.drm_devices.get(&self.devnum) else {
            log::error!("Tried to create a lease for a DRM device that no longer exists");
            return;
        };
        let mut connectors = vec![];
        let mut crtcs = BHashMap::default();
        let mut planes = BHashMap::default();
        let mut ids = vec![];
        for id in connector_ids {
            let Some(connector) = data
                .connectors
                .lock()
                .values()
                .find(|c| c.connector_id == *id)
                .cloned()
            else {
                log::error!("Tried to lease connector {id} but no such connector exists");
                return;
            };
            let fe_state = connector.frontend_state.get();
            match fe_state {
                FrontState::Connected { non_desktop: true } => {}
                FrontState::Connected { non_desktop: false }
                | FrontState::Removed
                | FrontState::Disconnected
                | FrontState::Unavailable => {
                    log::error!(
                        "Tried to lease connector {id} but it is in an invalid state: {fe_state:?}"
                    );
                    return;
                }
            }
            if let Some(lease_id) = connector.lease.get() {
                match data.dev.leases_to_break.lock().entry(lease_id) {
                    Entry::Occupied(oe) => {
                        if oe.get().try_revoke() {
                            oe.remove();
                        }
                    }
                    _ => {
                        log::error!(
                            "Connector is logically available for leasing, has a lease ID, and has no entry in leases_to_break"
                        );
                    }
                }
            }
            if connector.lease.is_some() {
                log::error!("Tried to lease connector {id} but it is already leased");
                return;
            }
            let dd = &*connector.display.borrow();
            let crtc = dd.crtcs.values().find(|c| {
                c.connector.is_none() && c.lease.is_none() && crtcs.not_contains_key(&c.id)
            });
            let Some(crtc) = crtc else {
                log::error!("Tried to lease connector {id} but it has no matching unused CRTC");
                return;
            };
            let plane = crtc.possible_planes.values().find(|p| {
                p.drm_state.borrow().assigned_crtc.is_none()
                    && p.lease.is_none()
                    && planes.not_contains_key(&p.id)
                    && p.ty == PlaneType::Primary
            });
            let Some(plane) = plane else {
                log::error!("Tried to lease connector {id} but it has no matching unused plane");
                return;
            };
            connectors.push(connector.clone());
            crtcs.insert(crtc.id, crtc.clone());
            planes.insert(plane.id, plane.clone());
            ids.push(connector.id.0);
            ids.push(crtc.id.0);
            ids.push(plane.id.0);
        }
        let drm_lease = match self.master.lease(&ids) {
            Ok(l) => l,
            Err(e) => {
                log::error!("Could not create lease: {}", ErrorFmt(e));
                return;
            }
        };
        let lease_id = self.lease_ids.next();
        for c in &connectors {
            c.lease.set(Some(lease_id));
            c.send_event(ConnectorEvent::Unavailable);
        }
        for c in crtcs.values() {
            c.lease.set(Some(lease_id));
        }
        for p in planes.values() {
            p.lease.set(Some(lease_id));
        }
        let fd = drm_lease.lessee_fd().clone();
        let lease_data = MetalLeaseData {
            lease: drm_lease,
            _lessee: lessee.clone(),
            connectors,
            crtcs: crtcs.values().cloned().collect(),
            planes: planes.values().cloned().collect(),
            revoked: Cell::new(false),
        };
        self.leases.set(lease_id, lease_data);
        let lease = Rc::new(MetalLease {
            dev: self.clone(),
            id: lease_id,
            fd,
        });
        lessee.created(lease);
    }

    fn set_flip_margin(&self, margin: u64) {
        self.min_post_commit_margin.set(margin);
        if let Some(dd) = self.backend.device_holder.drm_devices.get(&self.devnum) {
            for c in dd.connectors.lock().values() {
                c.post_commit_margin.set(margin);
                c.post_commit_margin_decay.reset(margin);
                if let Some(output) = self.backend.state.root.outputs.get(&c.connector_id) {
                    output.set_flip_margin(margin);
                }
            }
        }
    }

    fn flip_margin(&self) -> Option<u64> {
        Some(self.min_post_commit_margin.get())
    }

    fn set_use_plane_color_pipelines(&self, use_plane_color_pipelines: bool) {
        self.use_plane_color_pipelines
            .set(use_plane_color_pipelines);
    }

    fn use_plane_color_pipelines(&self) -> bool {
        self.use_plane_color_pipelines.get()
    }

    fn supports_plane_color_pipelines(&self) -> bool {
        self.supports_plane_color_pipelines
    }
}

pub struct HandleEvents {
    pub handle_events: Cell<Option<SpawnedFuture<()>>>,
}

impl Debug for HandleEvents {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HandleEvents").finish_non_exhaustive()
    }
}

#[derive(Debug, GetLiveness)]
pub struct MetalDrmDeviceData {
    pub dev: Rc<MetalDrmDevice>,
    pub connectors: CopyHashMap<DrmConnector, Rc<MetalConnector>>,
    pub futures: CopyHashMap<DrmConnector, ConnectorFutures>,
    liveness: Liveness,
}

#[derive(Debug)]
pub struct PersistentDisplayData {
    pub state: RefCell<BackendConnectorState>,
}

#[derive(Debug)]
pub struct DefaultProperty<T = ()> {
    pub name: &'static str,
    pub prop: DrmProperty,
    pub value: u64,
    pub t: T,
}

#[derive(Debug)]
pub struct ConnectorDisplayData {
    pub crtcs: BinarySearchMap<DrmCrtc, Rc<MetalCrtc>, 8>,
    pub first_mode: Mode,
    pub modes: Vec<DrmModeInfo>,
    pub persistent: Rc<PersistentDisplayData>,
    pub refresh: u32,
    pub non_desktop: bool,
    pub non_desktop_effective: bool,
    pub vrr_capable: bool,
    _vrr_refresh_max_nsec: u64,
    pub default_properties: Vec<DefaultProperty>,
    pub untyped_properties: BHashMap<DrmProperty, u64>,

    connector_id: ConnectorKernelId,
    output_id: Rc<OutputId>,

    pub connection: ConnectorStatus,
    pub mm_width: u32,
    pub mm_height: u32,
    _subpixel: u32,

    pub supports_bt2020: bool,
    pub supports_pq: bool,
    pub primaries: Primaries,
    pub luminance: Option<BackendLuminance>,

    pub drm_state: DrmConnectorState,
}

impl ConnectorDisplayData {
    fn update_refresh(&mut self, dev: &MetalDrmDevice) {
        self.refresh = 0;
        if self.drm_state.crtc_id.value.is_none() {
            return;
        }
        let Some(crtc) = dev.crtcs.get(&self.drm_state.crtc_id.value) else {
            return;
        };
        let drm_state = &*crtc.drm_state.borrow();
        let Some(mode) = &drm_state.mode else {
            return;
        };
        let refresh_rate_mhz = mode.refresh_rate_millihz();
        if refresh_rate_mhz != 0 {
            self.refresh = (1_000_000_000_000u64 / refresh_rate_mhz as u64) as u32;
        }
    }

    fn update_non_desktop_effective(&mut self) {
        let state = &*self.persistent.state.borrow();
        self.non_desktop_effective =
            !state.enabled || state.non_desktop_override.unwrap_or(self.non_desktop);
    }

    pub fn update_cached_fields(&mut self, dev: &MetalDrmDevice) {
        self.update_refresh(dev);
        self.update_non_desktop_effective();
    }
}

linear_ids!(MetalLeaseIds, MetalLeaseId, u64);

pub struct MetalLeaseData {
    lease: DrmLease,
    _lessee: Rc<dyn BackendDrmLessee>,
    pub connectors: Vec<Rc<MetalConnector>>,
    pub crtcs: Vec<Rc<MetalCrtc>>,
    pub planes: Vec<Rc<MetalPlane>>,
    revoked: Cell<bool>,
}

impl MetalLeaseData {
    fn try_revoke(&self) -> bool {
        if self.revoked.get() {
            return true;
        }
        let res = self.lease.try_revoke();
        if res {
            self.revoked.set(res);
            for c in &self.connectors {
                c.lease.take();
                if let Err(e) = c.update_properties() {
                    log::error!("Could not update connector properties: {}", ErrorFmt(e));
                }
            }
            for c in &self.crtcs {
                c.lease.take();
                if let Err(e) = c.update_properties() {
                    log::error!("Could not update crtc properties: {}", ErrorFmt(e));
                }
            }
            for p in &self.planes {
                p.lease.take();
                if let Err(e) = p.update_properties() {
                    log::error!("Could not update plane properties: {}", ErrorFmt(e));
                }
            }
        }
        res
    }
}

pub struct MetalLease {
    dev: Rc<MetalDrmDevice>,
    id: MetalLeaseId,
    fd: Rc<OwnedFd>,
}

impl Drop for MetalLease {
    fn drop(&mut self) {
        if let Some(lease) = self.dev.leases.remove(&self.id) {
            if !self.dev.paused.get() {
                for c in &lease.connectors {
                    match c.frontend_state.get() {
                        FrontState::Removed
                        | FrontState::Disconnected
                        | FrontState::Connected { .. } => {}
                        FrontState::Unavailable => {
                            c.send_event(ConnectorEvent::Available);
                        }
                    }
                }
            }
            if !lease.try_revoke() {
                self.dev.leases_to_break.set(self.id, lease);
            }
        }
    }
}

impl BackendDrmLease for MetalLease {
    fn fd(&self) -> &Rc<OwnedFd> {
        &self.fd
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FrontState {
    Removed,
    Disconnected,
    Connected { non_desktop: bool },
    Unavailable,
}

#[derive(GetLiveness)]
pub struct MetalConnector {
    pub id: DrmConnector,
    pub kernel_id: Cell<ConnectorKernelId>,
    pub master: Rc<DrmMaster>,
    pub state: Rc<State>,
    liveness: Liveness,

    pub dev: Rc<MetalDrmDevice>,
    pub backend: Rc<MetalBackend>,

    pub connector_id: ConnectorId,

    pub buffers: CloneCell<Option<Rc<[RenderBuffer; 2]>>>,

    pub color_description: CloneCell<Rc<ColorDescription>>,
    pub fb_color_description: CloneCell<Rc<ColorDescription>>,
    pub fb_render_intent: Cell<RenderIntent>,

    pub lease: Cell<Option<MetalLeaseId>>,

    pub buffers_idle: Cell<bool>,
    pub crtc_idle: Cell<bool>,
    pub has_damage: NumCell<u64>,
    pub cursor_changed: Cell<bool>,
    pub cursor_damage: Cell<bool>,
    pub next_vblank_nsec: Cell<u64>,

    pub display: RefCell<ConnectorDisplayData>,

    pub frontend_state: Cell<FrontState>,

    pub primary_plane: CloneCell<Option<Rc<MetalPlane>>>,
    pub cursor_plane: CloneCell<Option<Rc<MetalPlane>>>,

    pub crtc: CloneCell<Option<Rc<MetalCrtc>>>,

    pub on_change: OnChange<ConnectorEvent>,

    pub present_trigger: AsyncEvent,
    pub present_trigger_iteration: Cell<u64>,

    pub cursor_x: Cell<i32>,
    pub cursor_y: Cell<i32>,
    pub cursor_enabled: Cell<bool>,
    pub cursor_buffers: CloneCell<Option<Rc<[RenderBuffer; 2]>>>,
    pub cursor_swap_buffer: Cell<bool>,
    pub cursor_sync: CloneCell<Option<FdSync>>,

    pub scanout_buffers: RefCell<BHashMap<DmaBufId, DirectScanoutCache>>,
    pub scanout_impossible_cache: CachedObjectRegistry<DirectScanoutKey, ()>,
    pub active_framebuffer: RefCell<Option<PresentFbCore>>,
    pub next_framebuffer: OpaqueCell<Option<PresentFbCore>>,
    pub direct_scanout_active: Cell<bool>,

    pub version: NumCell<u64>,
    pub expected_sequence: Cell<Option<u64>>,
    pub pre_commit_margin: Cell<u64>,
    pub pre_commit_margin_decay: GeometricDecay,
    pub post_commit_margin: Cell<u64>,
    pub post_commit_margin_decay: GeometricDecay,
    pub vblank_miss_sec: Cell<u32>,
    pub vblank_miss_this_sec: NumCell<u32>,
    pub presentation_is_sync: Cell<bool>,
    pub presentation_is_zero_copy: Cell<bool>,

    pub gamma_lut: CloneCell<Option<Rc<BackendGammaLut>>>,
    pub cm: MetalCmConnector,

    pub last_direct_scanout_error: Cell<Option<MetalDirectScanoutError>>,
}

impl Debug for MetalConnector {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetalConnnector").finish_non_exhaustive()
    }
}

pub struct MetalHardwareCursor {
    connector: Rc<MetalConnector>,
}

pub struct MetalHardwareCursorChange<'a> {
    pub cursor_swap_buffer: Option<Option<FdSync>>,
    pub cursor_enabled: bool,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub cursor_buffer: &'a RenderBuffer,
    pub cursor_size: (i32, i32),
}

impl Debug for MetalHardwareCursor {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetalHardwareCursor")
            .finish_non_exhaustive()
    }
}

impl HardwareCursor for MetalHardwareCursor {
    fn damage(&self) {
        self.connector.cursor_damage.set(true);
        self.connector.set_present_trigger_iteration();
        if self.connector.buffers_idle.get() && self.connector.crtc_idle.get() {
            self.connector.schedule_present();
        }
    }
}

impl HardwareCursorUpdate for MetalHardwareCursorChange<'_> {
    fn set_enabled(&mut self, enabled: bool) {
        self.cursor_enabled = enabled;
    }

    fn get_buffer(&self) -> Rc<dyn GfxFramebuffer> {
        self.cursor_buffer.render.fb.clone()
    }

    fn set_position(&mut self, x: i32, y: i32) {
        self.cursor_x = x;
        self.cursor_y = y;
    }

    fn swap_buffer(&mut self, sync: Option<FdSync>) {
        self.cursor_swap_buffer = Some(sync);
    }

    fn size(&self) -> (i32, i32) {
        self.cursor_size
    }
}

pub struct ConnectorFutures {
    _present: SpawnedFuture<()>,
}

impl Debug for ConnectorFutures {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectorFutures").finish_non_exhaustive()
    }
}

impl MetalConnector {
    pub fn send_connected(self: &Rc<Self>) {
        let dd = &*self.display.borrow();
        self.backend.send_connected(self, dd);
    }

    pub fn send_state(&self) {
        match self.frontend_state.get() {
            FrontState::Removed
            | FrontState::Disconnected
            | FrontState::Unavailable
            | FrontState::Connected { non_desktop: true } => return,
            FrontState::Connected { non_desktop: false } => {}
        }
        let mut state = self.display.borrow().persistent.state.borrow().clone();
        state.serial = self.state.backend_connector_state_serials.next();
        self.send_event(ConnectorEvent::State(state));
    }

    pub fn send_formats(&self) {
        match self.frontend_state.get() {
            FrontState::Removed
            | FrontState::Disconnected
            | FrontState::Unavailable
            | FrontState::Connected { non_desktop: true } => return,
            FrontState::Connected { non_desktop: false } => {}
        }
        let mut formats = vec![];
        if let Some(plane) = self.primary_plane.get() {
            formats = plane.formats.values().map(|f| f.format).collect();
        }
        formats.sort_by_key(|f| f.name);
        let formats = Rc::new(formats);
        self.send_event(ConnectorEvent::FormatsChanged(formats));
    }

    pub fn send_hardware_cursor(self: &Rc<Self>) {
        match self.frontend_state.get() {
            FrontState::Removed
            | FrontState::Disconnected
            | FrontState::Unavailable
            | FrontState::Connected { non_desktop: true } => return,
            FrontState::Connected { non_desktop: false } => {}
        }
        let hc = self.cursor_buffers.is_some().then(|| {
            Rc::new(MetalHardwareCursor {
                connector: self.clone(),
            }) as _
        });
        self.on_change
            .send_event(ConnectorEvent::HardwareCursor(hc));
    }

    fn connected(&self) -> bool {
        let dd = self.display.borrow();
        dd.connection == ConnectorStatus::Connected
    }

    pub fn send_event(&self, event: ConnectorEvent) {
        let state = self.frontend_state.get();
        macro_rules! desktop_event {
            ($name:expr) => {
                match state {
                    FrontState::Connected { non_desktop: false } => {
                        self.on_change.send_event(event);
                    }
                    FrontState::Connected { non_desktop: true }
                    | FrontState::Removed
                    | FrontState::Disconnected
                    | FrontState::Unavailable => {
                        log::error!("Tried to send {} event in invalid state: {state:?}", $name);
                    }
                }
            };
        }
        let set_state = |ns: FrontState| {
            log::debug!(
                "Changing state of {}: {state:?} -> {ns:?}",
                self.kernel_id.get(),
            );
            self.frontend_state.set(ns);
        };
        match &event {
            ConnectorEvent::Connected(ty) => match state {
                FrontState::Disconnected => {
                    let non_desktop = ty.non_desktop_effective;
                    self.on_change.send_event(event);
                    set_state(FrontState::Connected { non_desktop });
                }
                FrontState::Removed | FrontState::Connected { .. } | FrontState::Unavailable => {
                    log::error!("Tried to send connected event in invalid state: {state:?}");
                }
            },
            ConnectorEvent::HardwareCursor(_) => {
                desktop_event!("hardware cursor");
            }
            ConnectorEvent::State(_) => {
                desktop_event!("state");
            }
            ConnectorEvent::Disconnected => match state {
                FrontState::Connected { .. } | FrontState::Unavailable => {
                    self.on_change.send_event(event);
                    set_state(FrontState::Disconnected);
                }
                FrontState::Removed | FrontState::Disconnected => {
                    log::error!("Tried to send disconnected event in invalid state: {state:?}");
                }
            },
            ConnectorEvent::Removed => match state {
                FrontState::Disconnected => {
                    self.on_change.send_event(event);
                    set_state(FrontState::Removed);
                }
                FrontState::Removed | FrontState::Connected { .. } | FrontState::Unavailable => {
                    log::error!("Tried to send removed event in invalid state: {state:?}");
                }
            },
            ConnectorEvent::Unavailable => match state {
                FrontState::Connected { non_desktop: true } => {
                    self.on_change.send_event(event);
                    set_state(FrontState::Unavailable);
                }
                FrontState::Connected { non_desktop: false }
                | FrontState::Removed
                | FrontState::Disconnected
                | FrontState::Unavailable => {
                    log::error!("Tried to send unavailable event in invalid state: {state:?}");
                }
            },
            ConnectorEvent::Available => match state {
                FrontState::Unavailable => {
                    self.on_change.send_event(event);
                    set_state(FrontState::Connected { non_desktop: true });
                }
                FrontState::Connected { .. } | FrontState::Removed | FrontState::Disconnected => {
                    log::error!("Tried to send available event in invalid state: {state:?}");
                }
            },
            ConnectorEvent::FormatsChanged(_) => {
                desktop_event!("formats-changed");
            }
        }
    }

    fn queue_sequence(&self) {
        if let Some(crtc) = self.crtc.get() {
            crtc.queue_sequence();
        }
    }
}

impl MetalCrtc {
    fn queue_sequence(&self) {
        if self.needs_vblank_emulation.get() {
            return;
        }
        if let Err(e) = self.master.queue_sequence(self.id) {
            log::error!("Could not queue a CRTC sequence: {}", ErrorFmt(&e));
            if let DrmError::QueueSequence(OsError(c::EOPNOTSUPP)) = e
                && let Some(connector) = self.connector.get()
                && let Some(node) = connector.state.root.outputs.get(&connector.connector_id)
            {
                log::warn!("{}: Switching to vblank emulation", connector.kernel_id());
                self.needs_vblank_emulation.set(true);
                node.global.connector.needs_vblank_emulation.set(true);
                node.vblank();
            }
        } else {
            self.have_queued_sequence.set(true);
        }
    }
}

impl Connector for MetalConnector {
    fn id(&self) -> ConnectorId {
        self.connector_id
    }

    fn kernel_id(&self) -> ConnectorKernelId {
        self.kernel_id.get()
    }

    fn event(&self) -> Option<ConnectorEvent> {
        self.on_change.events.pop()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.on_change.on_change.set(Some(cb));
    }

    fn damage(&self) {
        self.has_damage.fetch_add(1);
        self.set_present_trigger_iteration();
        if self.buffers_idle.get() && self.crtc_idle.get() {
            self.schedule_present();
        }
    }

    fn drm_dev(&self) -> Option<DrmDeviceId> {
        Some(self.dev.id)
    }

    fn effectively_locked(&self) -> bool {
        let dd = &*self.display.borrow();
        let state = &*dd.persistent.state.borrow();
        if !state.enabled || !state.active {
            return true;
        }
        let Some(fb) = &*self.active_framebuffer.borrow() else {
            return false;
        };
        fb.locked
    }

    fn state(&self) -> BackendConnectorState {
        self.display.borrow().persistent.state.borrow().clone()
    }

    fn drm_object_id(&self) -> Option<DrmConnector> {
        Some(self.id)
    }

    fn before_non_desktop_override_update(&self, overrd: Option<bool>) {
        {
            let dd = &*self.display.borrow();
            let old = dd.non_desktop_effective;
            let new = overrd.unwrap_or(dd.non_desktop);
            if old == new || new {
                return;
            }
        }
        if let Some(lease_id) = self.lease.get()
            && let Some(lease) = self.dev.leases.remove(&lease_id)
        {
            if lease.try_revoke() {
                self.send_event(ConnectorEvent::Available);
            } else {
                self.dev.leases_to_break.set(lease_id, lease);
            }
        }
    }

    fn transaction_type(&self) -> Box<dyn BackendConnectorTransactionTypeDyn> {
        #[derive(Eq, PartialEq, Hash)]
        struct TT(dev_t);
        impl BackendConnectorTransactionType for TT {}
        Box::new(TT(self.dev.devnum))
    }

    fn create_transaction(
        &self,
    ) -> Result<Box<dyn BackendConnectorTransaction>, BackendConnectorTransactionError> {
        self.create_transaction().map(|v| Box::new(v) as _)
    }

    fn gamma_lut_size(&self) -> Option<u32> {
        self.crtc.get().and_then(|crtc| crtc.gamma_lut_size)
    }

    fn scanout_formats(&self) -> Option<ScanoutFormats> {
        Some(self.primary_plane.get()?.scanout_formats.clone())
    }

    fn debugfs_link(self: Rc<Self>) -> Option<FuseInodeWithKey> {
        Some(self.debugfs_external_link())
    }
}

#[jay_clone]
pub struct PendingFlip {
    pub connector: Rc<MetalConnector>,
    pub trigger_iteration: u64,
}

#[derive(GetLiveness)]
pub struct MetalCrtc {
    pub id: DrmCrtc,
    pub idx: usize,
    pub master: Rc<DrmMaster>,
    pub default_properties: Vec<DefaultProperty>,
    pub untyped_properties: RefCell<BHashMap<DrmProperty, u64>>,
    liveness: Liveness,

    pub lease: Cell<Option<MetalLeaseId>>,

    pub possible_planes: BinarySearchMap<DrmPlane, Rc<MetalPlane>, 8>,

    pub connector: CloneCell<Option<Rc<MetalConnector>>>,
    pub pending_flip: CloneCell<Option<PendingFlip>>,

    pub out_fence_ptr: DrmProperty,
    pub gamma_lut_size: Option<u32>,
    pub drm_state: RefCell<DrmCrtcState>,

    pub sequence: Cell<u64>,
    pub have_queued_sequence: Cell<bool>,
    pub needs_vblank_emulation: Cell<bool>,

    cm: MetalCmCrtc,
}

impl Debug for MetalCrtc {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetalCrtc").finish_non_exhaustive()
    }
}

#[derive(Debug, GetLiveness)]
pub struct MetalEncoder {
    pub id: DrmEncoder,
    pub crtcs: BHashMap<DrmCrtc, Rc<MetalCrtc>>,
    liveness: Liveness,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Linearize)]
pub enum PlaneType {
    Overlay,
    Primary,
    Cursor,
}

impl StaticText for PlaneType {
    fn text(&self) -> &'static str {
        match self {
            PlaneType::Overlay => "overlay",
            PlaneType::Primary => "primary",
            PlaneType::Cursor => "cursor",
        }
    }
}

#[derive(Debug)]
pub struct PlaneFormat {
    pub format: &'static Format,
    pub modifiers: FHashSet<Modifier>,
}

pub type PlaneDefaultPropertyFilter = StaticCopyMap<PlaneType, bool>;

#[derive(GetLiveness)]
pub struct MetalPlane {
    pub id: DrmPlane,
    pub master: Rc<DrmMaster>,
    pub default_properties: Vec<DefaultProperty<PlaneDefaultPropertyFilter>>,
    pub untyped_properties: RefCell<BHashMap<DrmProperty, u64>>,
    liveness: Liveness,

    pub ty: PlaneType,

    pub possible_crtcs: u32,
    pub formats: BHashMap<u32, PlaneFormat>,
    scanout_formats: ScanoutFormats,

    pub lease: Cell<Option<MetalLeaseId>>,

    pub mode_w: Cell<i32>,
    pub mode_h: Cell<i32>,

    pub in_fence_fd: DrmProperty,

    cm: MetalCmPlane,

    pub drm_state: RefCell<DrmPlaneState>,
}

impl Debug for MetalPlane {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetalPlane").finish_non_exhaustive()
    }
}

fn get_connectors(
    backend: &Rc<MetalBackend>,
    dev: &Rc<MetalDrmDevice>,
    ids: &[DrmConnector],
) -> Result<
    (
        CopyHashMap<DrmConnector, Rc<MetalConnector>>,
        CopyHashMap<DrmConnector, ConnectorFutures>,
    ),
    DrmError,
> {
    let connectors = CopyHashMap::new();
    let futures = CopyHashMap::new();
    for connector in ids {
        match create_connector(backend, *connector, dev) {
            Ok((con, fut)) => {
                let id = con.id;
                connectors.set(id, con);
                futures.set(id, fut);
            }
            Err(e) => return Err(DrmError::CreateConnector(Box::new(e))),
        }
    }
    Ok((connectors, futures))
}

#[derive(Copy, Clone)]
enum DefaultValue {
    Fixed(u64),
    Enum(&'static str),
    Bitmask(&'static [&'static str]),
    RangeMax,
}

fn create_default_properties<T>(
    props: &CollectedProperties,
    defaults: &[(&'static str, DefaultValue, T)],
) -> Vec<DefaultProperty<T>>
where
    T: Copy,
{
    let mut res = vec![];
    'outer: for &(name, def, t) in defaults {
        if let Some((definition, _)) = props.props.get(name.as_bytes().as_bstr()) {
            let value = match def {
                DefaultValue::Fixed(v) => v,
                DefaultValue::Enum(e) => match &definition.ty {
                    DrmPropertyType::Enum {
                        values,
                        bitmask: false,
                    } => match values.iter().find(|v| v.name == e) {
                        None => continue,
                        Some(v) => v.value,
                    },
                    _ => continue,
                },
                DefaultValue::Bitmask(e) => match &definition.ty {
                    DrmPropertyType::Enum {
                        values,
                        bitmask: true,
                    } => {
                        let mut res = 0;
                        for &e in e {
                            match values.iter().find(|v| v.name == e) {
                                None => continue 'outer,
                                Some(v) => res |= 1 << v.value,
                            }
                        }
                        res
                    }
                    _ => continue,
                },
                DefaultValue::RangeMax => match &definition.ty {
                    DrmPropertyType::Range { max, .. } => *max,
                    DrmPropertyType::SignedRange { max, .. } => *max as u64,
                    _ => continue,
                },
            };
            res.push(DefaultProperty {
                name,
                prop: definition.id,
                value,
                t,
            });
        }
    }
    res
}

fn create_connector(
    backend: &Rc<MetalBackend>,
    connector: DrmConnector,
    dev: &Rc<MetalDrmDevice>,
) -> Result<(Rc<MetalConnector>, ConnectorFutures), DrmError> {
    let display = create_connector_display_data(connector, dev)?;
    log::info!(
        "Creating connector {} for device {}",
        display.connector_id,
        dev.devnode.as_bytes().as_bstr(),
    );
    let srgb_gamma22 = backend.state.color_manager.srgb_gamma22();
    let slf = Rc::new(MetalConnector {
        id: connector,
        kernel_id: Cell::new(display.connector_id),
        master: dev.master.clone(),
        state: backend.state.clone(),
        liveness: Default::default(),
        dev: dev.clone(),
        backend: backend.clone(),
        connector_id: backend.state.connector_ids.next(),
        buffers: Default::default(),
        color_description: CloneCell::new(srgb_gamma22.clone()),
        fb_color_description: CloneCell::new(srgb_gamma22.clone()),
        fb_render_intent: Default::default(),
        lease: Cell::new(None),
        buffers_idle: Cell::new(true),
        crtc_idle: Cell::new(true),
        has_damage: NumCell::new(1),
        primary_plane: Default::default(),
        cursor_plane: Default::default(),
        crtc: Default::default(),
        on_change: Default::default(),
        present_trigger: Default::default(),
        present_trigger_iteration: Cell::new(u64::MAX),
        cursor_x: Cell::new(0),
        cursor_y: Cell::new(0),
        cursor_enabled: Cell::new(false),
        cursor_buffers: Default::default(),
        display: RefCell::new(display),
        frontend_state: Cell::new(FrontState::Removed),
        cursor_changed: Cell::new(false),
        cursor_damage: Cell::new(false),
        cursor_swap_buffer: Cell::new(false),
        cursor_sync: Default::default(),
        scanout_buffers: Default::default(),
        scanout_impossible_cache: ObjectRegistry::with_cache(32),
        active_framebuffer: Default::default(),
        next_framebuffer: Default::default(),
        direct_scanout_active: Cell::new(false),
        next_vblank_nsec: Cell::new(0),
        version: Default::default(),
        expected_sequence: Default::default(),
        pre_commit_margin_decay: GeometricDecay::new(0.5, DEFAULT_PRE_COMMIT_MARGIN),
        pre_commit_margin: Cell::new(DEFAULT_PRE_COMMIT_MARGIN),
        post_commit_margin_decay: GeometricDecay::new(0.1, dev.min_post_commit_margin.get()),
        post_commit_margin: Cell::new(dev.min_post_commit_margin.get()),
        vblank_miss_sec: Cell::new(0),
        vblank_miss_this_sec: Default::default(),
        presentation_is_sync: Cell::new(false),
        presentation_is_zero_copy: Cell::new(false),
        gamma_lut: Default::default(),
        cm: MetalCmConnector::new(&dev.cm),
        last_direct_scanout_error: Default::default(),
    });
    let futures = ConnectorFutures {
        _present: backend.state.eng.spawn2(
            "present loop",
            Phase::Present,
            slf.clone().present_loop(),
        ),
    };
    Ok((slf, futures))
}

fn create_connector_display_data(
    connector: DrmConnector,
    dev: &Rc<MetalDrmDevice>,
) -> Result<ConnectorDisplayData, DrmError> {
    let info = dev.master.get_connector_info(connector, true)?;
    let mut crtcs = BinarySearchMap::new();
    for encoder in info.encoders {
        if let Some(encoder) = dev.encoders.get(&encoder) {
            for (_, crtc) in &encoder.crtcs {
                crtcs.insert(crtc.id, crtc.clone());
            }
        }
    }
    let props = collect_properties(&dev.master, connector)?;
    let connection = ConnectorStatus::from_drm(info.connection);
    let mut name = String::new();
    let mut manufacturer = String::new();
    let mut serial_number = String::new();
    let mut vrr_refresh_max_nsec = u64::MAX;
    let connector_id = ConnectorKernelId {
        ty: ConnectorType::from_drm(info.connector_type),
        idx: info.connector_type_id,
    };
    let mut supports_bt2020 = false;
    let mut supports_pq = false;
    let mut luminance = None;
    let mut primaries = Primaries::SRGB;
    'fetch_edid: {
        if connection != ConnectorStatus::Connected {
            break 'fetch_edid;
        }
        let Ok(edid) = props.get("EDID") else {
            log::warn!("Connector {connector_id} is connected but has no EDID blob",);
            break 'fetch_edid;
        };
        let blob = match dev.master.getblob_vec::<u8>(DrmBlob(edid.value as _)) {
            Ok(b) => b,
            Err(e) => {
                log::error!(
                    "Could not fetch edid property of connector {}: {}",
                    connector_id,
                    ErrorFmt(e)
                );
                break 'fetch_edid;
            }
        };
        let edid = match crate::edid::parse(&blob) {
            Ok(e) => e,
            Err(e) => {
                log::error!(
                    "Could not parse edid property of connector {}: {}",
                    connector_id,
                    ErrorFmt(e)
                );
                break 'fetch_edid;
            }
        };
        manufacturer = edid.base_block.id_manufacturer_name.to_string();
        for descriptor in edid.base_block.descriptors.iter().flatten() {
            match descriptor {
                Descriptor::DisplayProductSerialNumber(s) => {
                    serial_number.clone_from(s);
                }
                Descriptor::DisplayProductName(s) => {
                    name.clone_from(s);
                }
                _ => {}
            }
        }
        if name.is_empty() {
            log::warn!(
                "The display attached to connector {connector_id} does not have a product name descriptor",
            );
        }
        if serial_number.is_empty() {
            log::warn!(
                "The display attached to connector {connector_id} does not have a serial number descriptor",
            );
            serial_number = edid.base_block.id_serial_number.to_string();
        }
        let min_vrr_hz = 'fetch_min_hz: {
            for ext in &edid.extension_blocks {
                if let EdidExtension::CtaV3(cta) = ext {
                    for data_block in &cta.data_blocks {
                        if let CtaDataBlock::VendorAmd(amd) = data_block {
                            break 'fetch_min_hz amd.minimum_refresh_hz as u64;
                        }
                    }
                }
            }
            for desc in &edid.base_block.descriptors {
                if let Some(desc) = desc
                    && let Descriptor::DisplayRangeLimitsAndAdditionalTiming(timings) = desc
                {
                    break 'fetch_min_hz timings.vertical_field_rate_min as u64;
                }
            }
            0
        };
        if let Some(nsec) = 1_000_000_000_u64.checked_div(min_vrr_hz) {
            vrr_refresh_max_nsec = nsec;
        }
        let cc = &edid.base_block.chromaticity_coordinates;
        let map = |c: u16| F64(c as f64 / 1024.0);
        primaries = Primaries {
            r: (map(cc.red_x), map(cc.red_y)),
            g: (map(cc.green_x), map(cc.green_y)),
            b: (map(cc.blue_x), map(cc.blue_y)),
            wp: (map(cc.white_x), map(cc.white_y)),
        };
        for ext in &edid.extension_blocks {
            if let EdidExtension::CtaV3(cta) = ext {
                for data_block in &cta.data_blocks {
                    match data_block {
                        CtaDataBlock::Colorimetry(c) => {
                            if c.bt2020_rgb {
                                supports_bt2020 = true;
                            }
                        }
                        CtaDataBlock::StaticHdrMetadata(h) => {
                            if h.smpte_st_2084 {
                                supports_pq = true;
                            }
                            if let Some(max) = h.max_luminance {
                                luminance = Some(BackendLuminance {
                                    min: h.min_luminance.unwrap_or(0.0),
                                    max,
                                    max_fall: h.max_frame_average_luminance.unwrap_or(max),
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    let output_id = OutputId::new(connector_id.to_string(), manufacturer, name, serial_number);
    let first_mode = info
        .modes
        .first()
        .cloned()
        .map(|m| m.to_backend())
        .unwrap_or_default();
    let persistent = match dev.backend.persistent_display_data.get(&output_id) {
        Some(ds) => {
            if connection != ConnectorStatus::Disconnected {
                log::info!("Reusing desired state for {output_id:?}");
            }
            ds
        }
        None => {
            let ds = Rc::new(PersistentDisplayData {
                state: RefCell::new(BackendConnectorState {
                    serial: dev.backend.state.backend_connector_state_serials.next(),
                    enabled: true,
                    active: true,
                    mode: first_mode,
                    non_desktop_override: None,
                    vrr: false,
                    tearing: false,
                    format: XRGB8888,
                    color_space: Default::default(),
                    eotf: Default::default(),
                    gamma_lut: Default::default(),
                }),
            });
            dev.backend
                .persistent_display_data
                .set(output_id.clone(), ds.clone());
            ds
        }
    };
    let mut desired_state = persistent.state.borrow_mut();
    if desired_state.mode == Mode::default() {
        desired_state.mode = first_mode;
    } else if info
        .modes
        .iter()
        .all(|m| m.to_backend() != desired_state.mode)
    {
        log::warn!("Discarding previously desired mode");
        desired_state.mode = first_mode;
    }
    let non_desktop = props.get("non-desktop")?.value != 0;
    let vrr_capable = match props.get("vrr_capable") {
        Ok(c) => c.value == 1,
        Err(_) => false,
    };
    if !vrr_capable && desired_state.vrr {
        log::warn!("Connector has lost VRR capability");
        desired_state.vrr = false;
    }
    {
        let viable = match desired_state.eotf {
            BackendEotfs::Default => true,
            BackendEotfs::Pq => supports_pq,
        };
        if !viable {
            log::warn!("Discarding previously desired EOTF");
            desired_state.eotf = BackendEotfs::Default;
        }
    }
    {
        let viable = match desired_state.color_space {
            BackendColorSpace::Default => true,
            BackendColorSpace::Bt2020 => supports_bt2020,
        };
        if !viable {
            log::warn!("Discarding previously desired color space");
            desired_state.color_space = BackendColorSpace::Default;
        }
    }
    drop(desired_state);
    let default_properties = create_default_properties(
        &props,
        &[
            ("Broadcast RGB", DefaultValue::Enum("Automatic"), ()),
            ("HDR_SOURCE_METADATA", DefaultValue::Fixed(0), ()),
            ("Output format", DefaultValue::Enum("Default"), ()),
            ("WRITEBACK_FB_ID", DefaultValue::Fixed(0), ()),
            ("WRITEBACK_OUT_FENCE_PTR", DefaultValue::Fixed(0), ()),
            ("content type", DefaultValue::Enum("No Data"), ()),
            ("dither", DefaultValue::Enum("off"), ()),
            ("max bpc", DefaultValue::RangeMax, ()),
        ],
    );
    let hdr_metadata_prop = props
        .get("HDR_OUTPUT_METADATA")
        .map(|p| p.map(|v| DrmBlob(v as _)))
        .ok();
    let mut hdr_metadata = None;
    if let Some(p) = &hdr_metadata_prop
        && p.value.is_some()
    {
        match dev.master.getblob::<hdr_output_metadata>(p.value) {
            Ok(m) => hdr_metadata = Some(m),
            _ => {
                log::debug!("Could not retrieve hdr output metadata");
            }
        }
    }
    let colorspace_prop = props.get("Colorspace").ok();
    let link_status = props.get("link-status")?;
    let crtc_id = props.get("CRTC_ID")?.map(|v| DrmCrtc(v as _));
    let drm_state = DrmConnectorState {
        hdr_metadata,
        hdr_metadata_blob: None,
        locked: true,
        fb: DrmFb::NONE,
        fb_idx: 0,
        cursor_fb: DrmFb::NONE,
        cursor_fb_idx: 0,
        cursor_x: 0,
        cursor_y: 0,
        out_fd: None,
        src_w: 0,
        src_h: 0,
        crtc_x: 0,
        crtc_y: 0,
        crtc_w: 0,
        crtc_h: 0,
        props: DrmConnectorStateProps {
            link_status,
            crtc_id,
            color_space: colorspace_prop,
            hdr_metadata_blob_id: hdr_metadata_prop,
        },
    };
    Ok(ConnectorDisplayData {
        crtcs,
        first_mode,
        modes: info.modes,
        persistent,
        refresh: 0,
        non_desktop,
        non_desktop_effective: non_desktop,
        vrr_capable,
        _vrr_refresh_max_nsec: vrr_refresh_max_nsec,
        default_properties,
        untyped_properties: props.to_untyped(),
        connection,
        mm_width: info.mm_width,
        mm_height: info.mm_height,
        _subpixel: info.subpixel,
        supports_bt2020,
        supports_pq,
        primaries,
        luminance,
        connector_id,
        output_id,
        drm_state,
    })
}

fn create_encoder(
    encoder: DrmEncoder,
    master: &Rc<DrmMaster>,
    crtcs: &BHashMap<DrmCrtc, Rc<MetalCrtc>>,
) -> Result<MetalEncoder, DrmError> {
    let info = master.get_encoder_info(encoder)?;
    let mut possible = BHashMap::default();
    for crtc in crtcs.values() {
        if info.possible_crtcs.contains(1 << crtc.idx) {
            possible.insert(crtc.id, crtc.clone());
        }
    }
    Ok(MetalEncoder {
        id: encoder,
        crtcs: possible,
        liveness: Default::default(),
    })
}

fn create_crtc(
    crtc: DrmCrtc,
    idx: usize,
    master: &Rc<DrmMaster>,
    planes: &BHashMap<DrmPlane, Rc<MetalPlane>>,
) -> Result<MetalCrtc, DrmError> {
    let mask = 1 << idx;
    let mut possible_planes = BinarySearchMap::new();
    for plane in planes.values() {
        if plane.possible_crtcs.contains(mask) {
            possible_planes.insert(plane.id, plane.clone());
        }
    }
    let props = collect_properties(master, crtc)?;
    let default_properties = create_default_properties(
        &props,
        &[
            ("AMD_CRTC_REGAMMA_TF", DefaultValue::Enum("Default"), ()),
            ("CTM", DefaultValue::Fixed(0), ()),
            ("DEGAMMA_LUT", DefaultValue::Fixed(0), ()),
            ("OUT_FENCE_PTR", DefaultValue::Fixed(0), ()),
        ],
    );
    let mode_id = props.get("MODE_ID")?.map(|v| DrmBlob(v as u32));
    let out_fence_ptr = props.get("OUT_FENCE_PTR")?;
    let gamma_lut_size = props.get("GAMMA_LUT_SIZE").ok().map(|v| v.value as u32);
    let mut mode = None;
    if mode_id.value.is_some() {
        match master.getblob::<drm_mode_modeinfo>(mode_id.value) {
            Ok(m) => mode = Some(m.into()),
            _ => {
                log::debug!("Could not retrieve current mode of connector");
            }
        }
    }
    let state = DrmCrtcState {
        mode,
        mode_blob: None,
        assigned_connector: DrmConnector::NONE,
        props: DrmCrtcStateProps {
            active: props.get("ACTIVE")?.map(|v| v == 1),
            mode_blob_id: mode_id,
            vrr_enabled: props.get("VRR_ENABLED")?.map(|v| v == 1),
        },
    };
    Ok(MetalCrtc {
        id: crtc,
        idx,
        master: master.clone(),
        default_properties,
        untyped_properties: RefCell::new(props.to_untyped()),
        liveness: Default::default(),
        lease: Cell::new(None),
        possible_planes,
        connector: Default::default(),
        pending_flip: Default::default(),
        drm_state: RefCell::new(state),
        out_fence_ptr: out_fence_ptr.id,
        gamma_lut_size,
        sequence: Cell::new(0),
        have_queued_sequence: Cell::new(false),
        needs_vblank_emulation: Cell::new(false),
        cm: MetalCmCrtc::new(crtc, &props),
    })
}

fn is_not_intel_ccs(modifier: &Modifier) -> bool {
    const fn intel(v: u64) -> Modifier {
        (0x01 << 56) | v
    }
    const I915_FORMAT_MOD_Y_TILED_CCS: Modifier = intel(4);
    const I915_FORMAT_MOD_YF_TILED_CCS: Modifier = intel(5);
    const I915_FORMAT_MOD_Y_TILED_GEN12_RC_CCS: Modifier = intel(6);
    const I915_FORMAT_MOD_Y_TILED_GEN12_MC_CCS: Modifier = intel(7);
    const I915_FORMAT_MOD_Y_TILED_GEN12_RC_CCS_CC: Modifier = intel(8);
    const I915_FORMAT_MOD_4_TILED_DG2_RC_CCS: Modifier = intel(10);
    const I915_FORMAT_MOD_4_TILED_DG2_MC_CCS: Modifier = intel(11);
    const I915_FORMAT_MOD_4_TILED_DG2_RC_CCS_CC: Modifier = intel(12);
    const I915_FORMAT_MOD_4_TILED_MTL_RC_CCS: Modifier = intel(13);
    const I915_FORMAT_MOD_4_TILED_MTL_MC_CCS: Modifier = intel(14);
    const I915_FORMAT_MOD_4_TILED_MTL_RC_CCS_CC: Modifier = intel(15);
    const I915_FORMAT_MOD_4_TILED_LNL_CCS: Modifier = intel(16);
    const I915_FORMAT_MOD_4_TILED_BMG_CCS: Modifier = intel(17);
    not_matches!(
        *modifier,
        I915_FORMAT_MOD_Y_TILED_CCS
            | I915_FORMAT_MOD_YF_TILED_CCS
            | I915_FORMAT_MOD_Y_TILED_GEN12_RC_CCS
            | I915_FORMAT_MOD_Y_TILED_GEN12_MC_CCS
            | I915_FORMAT_MOD_Y_TILED_GEN12_RC_CCS_CC
            | I915_FORMAT_MOD_4_TILED_DG2_RC_CCS
            | I915_FORMAT_MOD_4_TILED_DG2_MC_CCS
            | I915_FORMAT_MOD_4_TILED_DG2_RC_CCS_CC
            | I915_FORMAT_MOD_4_TILED_MTL_RC_CCS
            | I915_FORMAT_MOD_4_TILED_MTL_MC_CCS
            | I915_FORMAT_MOD_4_TILED_MTL_RC_CCS_CC
            | I915_FORMAT_MOD_4_TILED_LNL_CCS
            | I915_FORMAT_MOD_4_TILED_BMG_CCS
    )
}

fn create_plane(
    plane: DrmPlane,
    master: &Rc<DrmMaster>,
    vendor: &MetalDrmVendor,
) -> Result<MetalPlane, DrmError> {
    let info = master.get_plane_info(plane)?;
    let props = collect_properties(master, plane)?;
    let mut formats = BHashMap::default();
    let mut scanout_formats = Vec::new();
    if let Some((_, v)) = props.props.get(b"IN_FORMATS".as_bstr()) {
        for mut format in master.get_in_formats(*v as _)? {
            if *JAY_NO_INTEL_CCS_SCANOUT {
                format.modifiers.retain(is_not_intel_ccs);
            }
            if format.modifiers.is_empty() {
                continue;
            }
            if let Some(f) = crate::format::formats().get(&format.format) {
                for &modifier in &format.modifiers {
                    scanout_formats.push((*f, modifier));
                }
                formats.insert(
                    format.format,
                    PlaneFormat {
                        format: f,
                        modifiers: format.modifiers,
                    },
                );
            }
        }
    } else {
        for format in info.format_types {
            if let Some(f) = crate::format::formats().get(&format) {
                scanout_formats.push((*f, INVALID_MODIFIER));
                let mut modifiers = FHashSet::default();
                modifiers.insert(INVALID_MODIFIER);
                formats.insert(
                    format,
                    PlaneFormat {
                        format: f,
                        modifiers,
                    },
                );
            }
        }
    }
    let ty = match props.props.get(b"type".as_bstr()) {
        Some((def, val)) => match &def.ty {
            DrmPropertyType::Enum { values, .. } => 'ty: {
                for v in values {
                    if v.value == *val {
                        match v.name.as_bytes() {
                            b"Overlay" => break 'ty PlaneType::Overlay,
                            b"Primary" => break 'ty PlaneType::Primary,
                            b"Cursor" => break 'ty PlaneType::Cursor,
                            _ => return Err(DrmError::UnknownPlaneType(v.name.to_owned())),
                        }
                    }
                }
                return Err(DrmError::InvalidPlaneType(*val));
            }
            _ => return Err(DrmError::InvalidPlaneTypeProperty),
        },
        _ => {
            return Err(DrmError::MissingProperty(
                "type".to_string().into_boxed_str(),
            ));
        }
    };
    let default_properties = {
        let all = StaticCopyMap::from_fn(|_| true);
        let npp = StaticCopyMap::from_fn(|p| p != PlaneType::Primary);
        #[rustfmt::skip]
        let defaults = [
            ("AMD_PLANE_BLEND_LUT", DefaultValue::Fixed(0), all),
            ("AMD_PLANE_BLEND_TF", DefaultValue::Enum("Default"), all),
            ("AMD_PLANE_CTM", DefaultValue::Fixed(0), all),
            ("AMD_PLANE_DEGAMMA_LUT", DefaultValue::Fixed(0), all),
            ("AMD_PLANE_HDR_MULT", DefaultValue::Fixed(0), all),
            ("AMD_PLANE_LUT3D", DefaultValue::Fixed(0), all),
            ("AMD_PLANE_SHAPER_LUT", DefaultValue::Fixed(0), all),
            ("AMD_PLANE_SHAPER_TF", DefaultValue::Enum("Default"), all),
            ("alpha", DefaultValue::RangeMax, all),
            ("pixel blend mode", DefaultValue::Enum("Pre-multiplied"), all),
            ("rotation", DefaultValue::Bitmask(&["rotate-0"]), all),
            ("COLOR_PIPELINE", DefaultValue::Enum("Bypass"), npp),
        ];
        create_default_properties(&props, &defaults)
    };
    let in_fence_fd = props.get("IN_FENCE_FD")?;
    let state = DrmPlaneState {
        assigned_crtc: DrmCrtc::NONE,
        buffers: None,
        props: DrmPlaneStateProps {
            fb_id: props.get("FB_ID")?.map(|v| DrmFb(v as _)),
            src_x: props.get("SRC_X")?.map(|v| v as u32),
            src_y: props.get("SRC_Y")?.map(|v| v as u32),
            src_w: props.get("SRC_W")?.map(|v| v as u32),
            src_h: props.get("SRC_H")?.map(|v| v as u32),
            crtc_id: props.get("CRTC_ID")?.map(|v| DrmCrtc(v as _)),
            crtc_x: props.get("CRTC_X")?.map(|v| v as i32),
            crtc_y: props.get("CRTC_Y")?.map(|v| v as i32),
            crtc_w: props.get("CRTC_W")?.map(|v| v as i32),
            crtc_h: props.get("CRTC_H")?.map(|v| v as i32),
        },
    };
    Ok(MetalPlane {
        id: plane,
        master: master.clone(),
        default_properties,
        untyped_properties: RefCell::new(props.to_untyped()),
        liveness: Default::default(),
        ty,
        possible_crtcs: info.possible_crtcs,
        formats,
        scanout_formats: Rc::new(scanout_formats),
        drm_state: RefCell::new(state),
        in_fence_fd: in_fence_fd.id,
        mode_w: Cell::new(0),
        mode_h: Cell::new(0),
        lease: Cell::new(None),
        cm: MetalCmPlane::new(&master, vendor, plane, &props),
    })
}

fn collect_properties<T: DrmObject>(
    master: &Rc<DrmMaster>,
    t: T,
) -> Result<CollectedProperties, DrmError> {
    let mut props = BHashMap::default();
    for prop in master.get_properties(t)? {
        let def = master.get_property(prop.id)?;
        props.insert(def.name.clone(), (def, prop.value));
    }
    Ok(CollectedProperties { props })
}

fn collect_untyped_properties<T: DrmObject>(
    master: &Rc<DrmMaster>,
    t: T,
    props: &mut BHashMap<DrmProperty, u64>,
) -> Result<(), DrmError> {
    props.clear();
    for prop in master.get_properties(t)? {
        props.insert(prop.id, prop.value);
    }
    Ok(())
}

#[derive(Debug)]
struct CollectedProperties {
    props: BHashMap<BString, (DrmPropertyDefinition, u64)>,
}

impl CollectedProperties {
    fn get(&self, name: &str) -> Result<DrmPropertyValue, DrmError> {
        match self.props.get(name.as_bytes().as_bstr()) {
            Some((def, value)) => Ok(DrmPropertyValue {
                id: def.id,
                value: *value,
            }),
            _ => Err(DrmError::MissingProperty(name.to_string().into_boxed_str())),
        }
    }

    fn to_untyped(&self) -> BHashMap<DrmProperty, u64> {
        let mut res = BHashMap::default();
        for (def, val) in self.props.values() {
            res.insert(def.id, *val);
        }
        res
    }
}

impl MetalBackend {
    pub fn check_render_context(&self, dev: &Rc<MetalDrmDevice>) -> bool {
        let Some(ctx) = self.ctx.get() else {
            return false;
        };
        if let Some(r) = ctx
            .gfx
            .reset_status()
            .or_else(|| dev.ctx.get().gfx.reset_status())
        {
            fatal!("EGL context has been reset: {:?}", r);
        }
        true
    }

    // fn check_render_context(&self) -> bool {
    //     let ctx = match self.ctx.get() {
    //         Some(ctx) => ctx,
    //         None => return false,
    //     };
    //     let reset = match ctx.egl.reset_status() {
    //         Some(r) => r,
    //         None => return true,
    //     };
    //     log::error!("EGL context has been reset: {:?}", reset);
    //     if reset != ResetStatus::Innocent {
    //         fatal!("We are not innocent. Terminating.");
    //     }
    //     log::info!("Trying to create a new context");
    //     self.ctx.set(None);
    //     self.state.set_render_ctx(None);
    //     let mut old_buffers = vec![];
    //     let mut ctx_dev = None;
    //     for dev in self.device_holder.drm_devices.lock().values() {
    //         if dev.dev.id == ctx.dev_id {
    //             ctx_dev = Some(dev.dev.clone());
    //         }
    //         for connector in dev.connectors.lock().values() {
    //             old_buffers.push(connector.buffers.take());
    //         }
    //     }
    //     if let Some(dev) = &ctx_dev {
    //         self.make_render_device(dev, true)
    //     } else {
    //         false
    //     }
    // }

    pub fn handle_drm_change(self: &Rc<Self>, dev: UdevDevice) -> Option<()> {
        let dev = self.device_holder.drm_devices.get(&dev.devnum())?;
        if let Err(e) = self.handle_drm_change_(&dev) {
            log::error!("Could not handle change of drm device: {}", ErrorFmt(e));
        }
        None
    }

    fn handle_drm_change_(self: &Rc<Self>, dev: &Rc<MetalDrmDeviceData>) -> Result<(), MetalError> {
        if !dev.dev.supports_kms {
            return Ok(());
        }
        let res = dev.dev.master.get_resources()?;
        let current_connectors: BHashSet<_> = res.connectors.iter().copied().collect();
        let mut new_connectors = BHashSet::default();
        let mut removed_connectors = BHashSet::default();
        for c in &res.connectors {
            if !dev.connectors.contains(c) {
                new_connectors.insert(*c);
            }
        }
        for c in dev.connectors.lock().keys() {
            if !current_connectors.contains(c) {
                removed_connectors.insert(*c);
            }
        }
        for c in removed_connectors {
            dev.futures.remove(&c);
            if let Some(c) = dev.connectors.remove(&c) {
                log::info!(
                    "Removing connector {} from device {}",
                    c.kernel_id.get(),
                    dev.dev.devnode.as_bytes().as_bstr(),
                );
                if let Some(lease_id) = c.lease.get()
                    && let Some(lease) = dev.dev.leases.remove(&lease_id)
                    && !lease.try_revoke()
                {
                    dev.dev.leases_to_break.set(lease_id, lease);
                }
                match c.frontend_state.get() {
                    FrontState::Removed | FrontState::Disconnected => {}
                    FrontState::Connected { .. } | FrontState::Unavailable => {
                        c.send_event(ConnectorEvent::Disconnected);
                    }
                }
                c.send_event(ConnectorEvent::Removed);
            }
        }
        if let Err(e) = self.update_device_properties(dev) {
            return Err(MetalError::UpdateProperties(e));
        }
        for c in dev.connectors.lock().values() {
            let dd = create_connector_display_data(c.id, &dev.dev);
            let mut dd = match dd {
                Ok(d) => d,
                Err(e) => {
                    log::error!(
                        "Could not update display data for connector: {}",
                        ErrorFmt(e)
                    );
                    continue;
                }
            };
            c.kernel_id.set(dd.connector_id);
            let mut old = c.display.borrow_mut();
            mem::swap(old.deref_mut(), &mut dd);
            old.drm_state = dd.drm_state;
            match c.frontend_state.get() {
                FrontState::Removed | FrontState::Disconnected => {}
                FrontState::Connected { .. } | FrontState::Unavailable => {
                    let mut disconnect = false;
                    // Disconnect if the connector has been disabled.
                    disconnect |= !old.persistent.state.borrow().enabled;
                    // If the connector is connected and switched between being a non-desktop
                    // and desktop device, break leases and disconnect.
                    disconnect |= old.connection == ConnectorStatus::Connected
                        && (c.primary_plane.is_none() != old.non_desktop_effective);
                    if c.lease.is_none() {
                        // If the connector is leased, we have to be careful because DRM is
                        // fickle with sending intermittent disconnected states while the
                        // client performs his setup. Otherwise apply the following rules.

                        // Disconnect if the connector is no longer connected.
                        disconnect |= old.connection != ConnectorStatus::Connected;
                        // Disconnect if the connected monitor changed.
                        disconnect |= old.output_id != dd.output_id;
                    }
                    if disconnect {
                        if let Some(lease_id) = c.lease.get()
                            && let Some(lease) = dev.dev.leases.remove(&lease_id)
                            && !lease.try_revoke()
                        {
                            dev.dev.leases_to_break.set(lease_id, lease);
                        }
                        c.send_event(ConnectorEvent::Disconnected);
                    }
                }
            }
        }
        for c in new_connectors {
            let (connector, future) = match create_connector(self, c, &dev.dev) {
                Ok(c) => c,
                Err(e) => {
                    log::error!("Could not create new drm connector: {}", ErrorFmt(e));
                    continue;
                }
            };
            self.state
                .backend_events
                .push(BackendEvent::NewConnector(connector.clone()));
            connector.frontend_state.set(FrontState::Disconnected);
            dev.futures.set(c, future);
            dev.connectors.set(c, connector);
        }
        self.init_drm_device(dev)?;
        for connector in dev.connectors.lock().values() {
            if connector.connected() {
                self.start_connector(connector, true);
            }
        }
        Ok(())
    }

    fn send_connected(&self, connector: &Rc<MetalConnector>, dd: &ConnectorDisplayData) {
        match connector.frontend_state.get() {
            FrontState::Removed | FrontState::Connected { .. } | FrontState::Unavailable => {
                return;
            }
            FrontState::Disconnected => {}
        }
        let mut prev_mode = None;
        let mut modes = vec![];
        for mode in dd.modes.iter().map(|m| m.to_backend()) {
            if prev_mode.replace(mode) != Some(mode) {
                modes.push(mode);
            }
        }
        let mut eotfs = vec![];
        if dd.supports_pq {
            eotfs.push(BackendEotfs::Pq);
        }
        let mut color_spaces = vec![];
        if dd.supports_bt2020 {
            color_spaces.push(BackendColorSpace::Bt2020);
        }
        let mut state = dd.persistent.state.borrow().clone();
        state.serial = self.state.backend_connector_state_serials.next();
        connector.send_event(ConnectorEvent::Connected(MonitorInfo {
            modes: Some(modes),
            output_id: dd.output_id.clone(),
            width_mm: dd.mm_width as _,
            height_mm: dd.mm_height as _,
            non_desktop: dd.non_desktop,
            non_desktop_effective: dd.non_desktop_effective,
            vrr_capable: dd.vrr_capable,
            eotfs,
            color_spaces,
            primaries: dd.primaries,
            luminance: dd.luminance,
            state,
        }));
        connector.send_hardware_cursor();
        connector.send_formats();
    }

    pub fn create_drm_device(
        self: &Rc<Self>,
        pending: PendingDrmDevice,
        master: &Rc<DrmMaster>,
    ) -> Result<Rc<MetalDrmDeviceData>, MetalError> {
        let mut vendor = MetalDrmVendor::default();
        match master.version() {
            Ok(v) => {
                vendor.is_nvidia = v.name.contains_str("nvidia");
                vendor.is_amd = v.name.contains_str("amdgpu");
                if vendor.is_nvidia {
                    log::warn!(
                        "Device {} use the nvidia driver. IN_FENCE_FD will not be used.",
                        pending.devnode.as_bytes().as_bstr(),
                    );
                }
            }
            Err(e) => {
                log::warn!("Could not fetch DRM version information: {}", ErrorFmt(e));
            }
        }

        let mut resources = DrmCardResources::default();
        let mut planes = BHashMap::default();
        let mut crtcs = BHashMap::default();
        let mut encoders = BHashMap::default();
        let (mut cursor_width, mut cursor_height) = (1, 1);
        let mut supports_plane_color_pipelines = false;
        let supports_kms = master.supports_get_resources()?;
        if supports_kms {
            if let Err(e) = master.set_client_cap(DRM_CLIENT_CAP_ATOMIC, 2) {
                return Err(MetalError::AtomicModesetting(e));
            }
            if let Err(e) = master.set_client_cap(DRM_CLIENT_CAP_PLANE_COLOR_PIPELINE, 1) {
                log::warn!("Could not enable color pipelines: {}", ErrorFmt(e));
            } else {
                supports_plane_color_pipelines = true;
            }
            resources = master.get_resources()?;
            (cursor_width, cursor_height) = master.get_cursor_size().unwrap_or_else(|e| {
                log::warn!("Can't determine size of cursor planes: {}", ErrorFmt(e));
                (64, 64)
            });
            for plane in master.get_planes()? {
                match create_plane(plane, master, &vendor) {
                    Ok(p) => {
                        planes.insert(p.id, Rc::new(p));
                    }
                    Err(e) => return Err(MetalError::CreatePlane(e)),
                }
            }
            for (idx, crtc) in resources.crtcs.iter().copied().enumerate() {
                match create_crtc(crtc, idx, master, &planes) {
                    Ok(c) => {
                        crtcs.insert(c.id, Rc::new(c));
                    }
                    Err(e) => return Err(MetalError::CreateCrtc(e)),
                }
            }
            for encoder in resources.encoders {
                match create_encoder(encoder, master, &crtcs) {
                    Ok(e) => {
                        encoders.insert(e.id, Rc::new(e));
                    }
                    Err(e) => return Err(MetalError::CreateEncoder(e)),
                }
            }
        }

        let allocator = match Allocator::from_drm(master) {
            Ok(g) => Rc::new(g),
            Err(e) => return Err(MetalError::Allocator(e)),
        };

        let copy_device = Rc::new(CopyDeviceHolder {
            registry: self.state.copy_device_registry.clone(),
            id: pending.id,
            devnum: pending.devnum,
            dev: Default::default(),
        });

        let gfx = match self.state.create_gfx_context(master, None) {
            Ok(r) => r,
            Err(e) => return Err(MetalError::CreateRenderContex(e)),
        };
        let ctx = Rc::new(MetalRenderContext {
            dev_id: pending.id,
            gfx,
            master: master.clone(),
            allocator: allocator.clone(),
            devnode: pending.devnode.clone(),
            copy_device: copy_device.clone(),
            liveness: Default::default(),
        });

        let dev = Rc::new(MetalDrmDevice {
            backend: self.clone(),
            id: pending.id,
            devnum: pending.devnum,
            devnode: pending.devnode,
            master: master.clone(),
            supports_kms,
            crtcs,
            encoders,
            planes,
            cursor_width,
            cursor_height,
            supports_async_commit: master.supports_async_commit(),
            handle_events: HandleEvents {
                handle_events: Cell::new(None),
            },
            ctx: CloneCell::new(ctx),
            copy_device,
            on_change: Default::default(),
            direct_scanout_enabled: Default::default(),
            vendor,
            lease_ids: Default::default(),
            leases: Default::default(),
            leases_to_break: Default::default(),
            paused: Cell::new(false),
            min_post_commit_margin: Cell::new(DEFAULT_POST_COMMIT_MARGIN),
            supports_plane_color_pipelines,
            use_plane_color_pipelines: Cell::new(false),
            cm: MetalCmDevice::new(&vendor),
        });

        let mut connectors = CopyHashMap::new();
        let mut futures = CopyHashMap::new();
        if supports_kms {
            (connectors, futures) = get_connectors(self, &dev, &resources.connectors)?;
        }

        let slf = Rc::new(MetalDrmDeviceData {
            dev: dev.clone(),
            connectors,
            futures,
            liveness: Default::default(),
        });

        if let Err(e) = self.init_drm_device(&slf) {
            log::warn!("Could not initialize new DRM device: {}", ErrorFmt(e));
            log::info!("Device might be paused. Will try to reinit on unpause.");
        }

        self.state
            .backend_events
            .push(BackendEvent::NewDrmDevice(dev.clone()));

        for connector in slf.connectors.lock().values() {
            self.state
                .backend_events
                .push(BackendEvent::NewConnector(connector.clone()));
            connector.frontend_state.set(FrontState::Disconnected);
            if connector.connected() {
                self.start_connector(connector, true);
            }
        }

        let drm_handler = self.state.eng.spawn(
            "handle drm events",
            self.clone().handle_drm_events(slf.clone()),
        );
        slf.dev.handle_events.handle_events.set(Some(drm_handler));

        Ok(slf)
    }

    fn update_device_properties(&self, dev: &Rc<MetalDrmDeviceData>) -> Result<(), DrmError> {
        for c in dev.connectors.lock().values() {
            c.update_properties()?;
        }
        for c in dev.dev.crtcs.values() {
            c.update_properties()?;
        }
        for c in dev.dev.planes.values() {
            c.update_properties()?;
        }
        Ok(())
    }
}

impl MetalConnector {
    fn update_properties(&self) -> Result<(), DrmError> {
        let master = &self.dev.master;
        let dd = &mut *self.display.borrow_mut();
        collect_untyped_properties(master, self.id, &mut dd.untyped_properties)?;
        let props = &dd.untyped_properties;
        let state = &mut dd.drm_state;
        state.update(props);
        if let Some(prop) = &state.props.hdr_metadata_blob_id {
            let id = prop.value;
            if id != state.hdr_metadata_blob.id_or_default() {
                state.hdr_metadata = None;
                state.hdr_metadata_blob = None;
                if id.is_some() {
                    match master.getblob::<hdr_output_metadata>(id) {
                        Ok(b) => {
                            state.hdr_metadata = Some(b);
                        }
                        Err(e) => {
                            log::error!("Could not fetch hdr_output_metadata: {}", ErrorFmt(e));
                        }
                    }
                }
            }
        }
        self.cm.invalidate();
        self.scanout_impossible_cache.clear();
        Ok(())
    }
}

impl MetalCrtc {
    fn update_properties(&self) -> Result<(), DrmError> {
        let master = &self.master;
        let props = &mut *self.untyped_properties.borrow_mut();
        collect_untyped_properties(master, self.id, props)?;
        let state = &mut *self.drm_state.borrow_mut();
        state.props.update(props);
        let new_mode_id = state.props.mode_blob_id.value;
        if new_mode_id != state.mode_blob.id_or_default() {
            state.mode = None;
            state.mode_blob = None;
            if new_mode_id.is_some() {
                match master.getblob::<drm_mode_modeinfo>(new_mode_id) {
                    Ok(b) => {
                        state.mode = Some(b.into());
                    }
                    Err(e) => {
                        log::error!("Could not fetch drm_mode_modeinfo: {}", ErrorFmt(e));
                    }
                }
            }
        }
        Ok(())
    }
}

impl MetalPlane {
    fn update_properties(&self) -> Result<(), DrmError> {
        let props = &mut *self.untyped_properties.borrow_mut();
        collect_untyped_properties(&self.master, self.id, props)?;
        self.drm_state.borrow_mut().props.update(props);
        Ok(())
    }
}

impl MetalBackend {
    pub fn resume_drm_device(
        self: &Rc<Self>,
        dev: &Rc<MetalDrmDeviceData>,
    ) -> Result<(), MetalError> {
        for connector in dev.connectors.lock().values() {
            connector.has_damage.fetch_add(1);
            connector.cursor_changed.set(true);
        }
        if let Err(e) = self.update_device_properties(dev) {
            return Err(MetalError::UpdateProperties(e));
        }
        self.init_drm_device(dev)?;
        for connector in dev.connectors.lock().values() {
            if connector.primary_plane.is_some() {
                connector.schedule_present();
            }
        }
        Ok(())
    }

    async fn handle_drm_events(self: Rc<Self>, dev: Rc<MetalDrmDeviceData>) {
        loop {
            match dev.dev.master.event().await {
                Ok(Some(e)) => self.handle_drm_event(e, &dev),
                Ok(None) => break,
                Err(e) => {
                    log::error!("Could not read DRM event: {}", ErrorFmt(e));
                    return;
                }
            }
        }
    }

    fn handle_drm_event(self: &Rc<Self>, event: DrmEvent, dev: &Rc<MetalDrmDeviceData>) {
        match event {
            DrmEvent::FlipComplete {
                tv_sec,
                tv_usec,
                sequence,
                crtc_id,
            } => self.handle_drm_flip_event(dev, crtc_id, tv_sec, tv_usec, sequence),
            DrmEvent::Sequence {
                time_ns,
                sequence,
                crtc_id,
            } => self.handle_drm_sequence_event(dev, crtc_id, time_ns, sequence),
        }
    }
}

impl MetalCrtc {
    fn update_sequence(&self, new: u64) {
        if self.sequence.replace(new) == new {
            return;
        }
        // nothing
    }

    fn update_u32_sequence(&self, sequence: u32) {
        let old = self.sequence.get();
        let mut new = (old & !(u32::MAX as u64)) | (sequence as u64);
        if new < old {
            new += 1 << u32::BITS;
            if new < old {
                log::warn!("Ignoring nonsensical sequence {sequence} (old = {old})");
                return;
            }
        }
        if new > old + (1 << (u32::BITS - 1)) {
            new = new.saturating_sub(1 << u32::BITS);
            if new < old {
                return;
            }
        }
        self.update_sequence(new);
    }
}

impl MetalBackend {
    fn handle_drm_sequence_event(
        self: &Rc<Self>,
        dev: &Rc<MetalDrmDeviceData>,
        crtc_id: DrmCrtc,
        time_ns: i64,
        sequence: u64,
    ) {
        let Some(crtc) = dev.dev.crtcs.get(&crtc_id) else {
            return;
        };
        crtc.have_queued_sequence.set(false);
        let Some(connector) = crtc.connector.get() else {
            return;
        };
        crtc.update_sequence(sequence);
        crtc.queue_sequence();
        self.state.vblank(connector.connector_id);
        let dd = connector.display.borrow();
        connector
            .next_vblank_nsec
            .set(time_ns as u64 + dd.refresh as u64);
    }

    fn handle_drm_flip_event(
        self: &Rc<Self>,
        dev: &Rc<MetalDrmDeviceData>,
        crtc_id: DrmCrtc,
        tv_sec: u32,
        tv_usec: u32,
        sequence: u32,
    ) {
        let Some(crtc) = dev.dev.crtcs.get(&crtc_id) else {
            return;
        };
        crtc.update_u32_sequence(sequence);
        let wants_present = |c: &MetalConnector| {
            c.has_damage.is_not_zero() || c.cursor_damage.get() || c.cursor_changed.get()
        };
        if let Some(flip) = crtc.pending_flip.take() {
            let connector = flip.connector;
            connector.buffers_idle.set(true);
            if let Some(fb) = connector.next_framebuffer.take() {
                *connector.active_framebuffer.borrow_mut() = Some(fb);
            }
            if wants_present(&connector) && connector.crtc_idle.get() {
                connector.schedule_present();
            }
            let dd = connector.display.borrow();
            let global = self.state.root.outputs.get(&connector.connector_id);
            if let Some(expected) = connector.expected_sequence.take() {
                if connector.vblank_miss_sec.replace(tv_sec) != tv_sec {
                    self.update_post_commit_margin(dev, &connector, &dd, global.as_deref());
                }
                let actual = crtc.sequence.get();
                if expected < actual {
                    connector.vblank_miss_this_sec.fetch_add(1);
                }
            }
            let mut flags = PF_HW_COMPLETION;
            if connector.presentation_is_sync.get() {
                flags |= PF_VSYNC;
            }
            if connector.presentation_is_zero_copy.get() {
                flags |= PF_ZERO_COPY;
            }
            if dd.persistent.state.borrow().vrr {
                flags |= PF_VRR;
            }
            if dd.drm_state.locked {
                flags |= PF_LOCKED;
            }
            if let Some(g) = &global {
                g.presented(
                    tv_sec as _,
                    tv_usec * 1000,
                    dd.refresh,
                    crtc.sequence.get(),
                    flags,
                    flip.trigger_iteration,
                );
            }
        }
        if let Some(connector) = crtc.connector.get() {
            connector.crtc_idle.set(true);
            if !crtc.have_queued_sequence.get() {
                connector.queue_sequence();
            }
            let time_ns = tv_sec as u64 * 1_000_000_000 + tv_usec as u64 * 1000;
            if crtc.needs_vblank_emulation.get() {
                self.handle_drm_sequence_event(dev, crtc_id, time_ns as _, crtc.sequence.get());
            }
            if wants_present(&connector) && connector.buffers_idle.get() {
                connector.schedule_present();
            }
            if connector.presentation_is_sync.get() {
                let dd = connector.display.borrow();
                connector.next_vblank_nsec.set(time_ns + dd.refresh as u64);
            }
        }
    }

    fn update_post_commit_margin(
        &self,
        dev: &MetalDrmDeviceData,
        connector: &MetalConnector,
        dd: &ConnectorDisplayData,
        global: Option<&OutputNode>,
    ) {
        let n_missed = connector.vblank_miss_this_sec.replace(0);
        let old_margin = connector.post_commit_margin.get();
        let new_margin = if n_missed > 0 {
            log::debug!("{}: Missed {n_missed} page flips", connector.kernel_id());
            let refresh = dd.refresh as u64;
            if old_margin >= refresh {
                return;
            }
            let new_margin = (old_margin + POST_COMMIT_MARGIN_DELTA).min(refresh);
            connector.post_commit_margin_decay.reset(new_margin);
            new_margin
        } else {
            let min_margin = dev.dev.min_post_commit_margin.get();
            if min_margin >= connector.post_commit_margin.get() {
                return;
            }
            connector.post_commit_margin_decay.add(min_margin);
            connector.post_commit_margin_decay.get()
        };
        connector.post_commit_margin.set(new_margin);
        if let Some(global) = &global {
            global.set_flip_margin(new_margin);
        }
    }

    fn make_render_device(&self, dev: &MetalDrmDevice, force: bool) {
        if !force
            && let Some(ctx) = self.ctx.get()
            && ctx.dev_id == dev.id
        {
            return;
        }
        let ctx = dev.ctx.get();
        if self.signaled_sync_file.is_none()
            && let Some(sync) = ctx.gfx.syncobj_ctx()
        {
            match sync.create_signaled_sync_file() {
                Ok(sf) => {
                    self.signaled_sync_file.set(Some(sf));
                }
                Err(e) => {
                    log::warn!("Could not create signaled sync file: {}", ErrorFmt(e));
                }
            }
        }
        self.state.set_render_ctx(Some(ctx.gfx.clone()));
        self.ctx.set(Some(ctx));
        for dev in self.device_holder.drm_devices.lock().values() {
            self.init_drm_device_after_gfx_ctx_change(&dev);
            for connector in dev.connectors.lock().values() {
                connector.send_hardware_cursor();
            }
        }
    }

    fn set_gfx_api(&self, dev: &MetalDrmDevice, api: GfxApi) {
        let old_ctx = dev.ctx.get();
        if old_ctx.gfx.gfx_api() == api {
            return;
        }
        let gfx = match self.state.create_gfx_context(&dev.master, Some(api)) {
            Ok(r) => r,
            Err(e) => {
                log::error!(
                    "Could not create a new graphics context for device {:?}: {}",
                    dev.devnode,
                    ErrorFmt(e)
                );
                return;
            }
        };
        dev.on_change
            .send_event(crate::backend::DrmEvent::GfxApiChanged);
        dev.ctx.set(Rc::new(MetalRenderContext {
            dev_id: dev.id,
            gfx,
            master: old_ctx.master.clone(),
            allocator: old_ctx.allocator.clone(),
            devnode: old_ctx.devnode.clone(),
            copy_device: old_ctx.copy_device.clone(),
            liveness: Default::default(),
        }));
        if dev.is_render_device() {
            self.make_render_device(dev, true);
        } else {
            if let Some(dev) = self.device_holder.drm_devices.get(&dev.devnum) {
                self.init_drm_device_after_gfx_ctx_change(&dev);
            }
        }
    }

    fn init_drm_device_after_gfx_ctx_change(&self, dev: &Rc<MetalDrmDeviceData>) {
        if let Err(e) = self.init_drm_device(dev) {
            log::error!(
                "Could not initialize drm device {}: {}",
                dev.dev.devnode.as_bytes().as_bstr(),
                ErrorFmt(e),
            );
            for connector in dev.connectors.lock().values() {
                connector.buffers.take();
                connector.cursor_buffers.take();
            }
            for plane in dev.dev.planes.values() {
                plane.drm_state.borrow_mut().buffers.take();
            }
        }
        for connector in dev.connectors.lock().values() {
            if connector.connected() {
                self.start_connector(connector, false);
            }
        }
    }

    pub fn break_leases(&self, dev: &Rc<MetalDrmDeviceData>) {
        dev.dev
            .leases_to_break
            .lock()
            .retain(|_, lease| !lease.try_revoke());
    }

    fn init_drm_device(&self, dev: &Rc<MetalDrmDeviceData>) -> Result<(), MetalError> {
        self.break_leases(dev);
        if dev.connectors.is_empty() {
            return Ok(());
        }
        enum Quirks {
            DirectScanout,
            NonDefaultFormat,
            NonDefaultMode,
        }
        let mut has_non_default_mode = false;
        let mut has_non_default_format = false;
        let mut has_direct_scanout = false;
        for c in dev.connectors.lock().values() {
            let dd = &*c.display.borrow();
            let state = &*dd.persistent.state.borrow();
            if state.mode != dd.first_mode {
                has_non_default_mode = true;
            }
            if state.format != XRGB8888 {
                has_non_default_format = true;
            }
            if c.direct_scanout_active.get() {
                has_direct_scanout = true;
            }
        }
        let mut quirks = vec![];
        if has_non_default_mode {
            quirks.push(Quirks::NonDefaultMode);
        }
        if has_non_default_format {
            quirks.push(Quirks::NonDefaultFormat);
        }
        if has_direct_scanout {
            quirks.push(Quirks::DirectScanout);
        }
        let apply = |tran: MetalDeviceTransaction| {
            tran.calculate_drm_state()
                .map_err(MetalError::CalculateDrmState)?
                .calculate_change(false, true)
                .map_err(MetalError::CalculateDrmChange)?
                .apply()
                .map_err(MetalError::Modeset)
        };
        let mut disable_non_default_mode = false;
        let mut disable_non_default_format = false;
        let mut disable_direct_scanout = false;
        loop {
            let mut tran = dev.create_transaction();
            for c in dev.connectors.lock().values() {
                let dd = &*c.display.borrow();
                let mut state = dd.persistent.state.borrow().clone();
                let mut changed_any = false;
                if disable_non_default_format && state.format != XRGB8888 {
                    state.format = XRGB8888;
                    changed_any = true;
                }
                if disable_non_default_mode && state.mode != dd.first_mode {
                    state.mode = dd.first_mode;
                    changed_any = true;
                }
                if changed_any {
                    tran.add(c, state).map_err(MetalError::AddToTransaction)?;
                }
            }
            if disable_direct_scanout {
                tran.disable_direct_scanout();
            }
            let Err(err) = apply(tran) else { break };
            log::error!(
                "Could not initialize DRM device {}: {}",
                dev.dev.devnode.as_bytes().as_bstr(),
                ErrorFmt(&err),
            );
            let Some(q) = quirks.pop() else {
                return Err(err);
            };
            match q {
                Quirks::DirectScanout => {
                    log::info!("Trying to disable direct scanout");
                    disable_direct_scanout = true;
                }
                Quirks::NonDefaultFormat => {
                    log::info!("Trying to disable non XRGB8888 formats");
                    disable_non_default_format = true;
                }
                Quirks::NonDefaultMode => {
                    log::info!("Trying to disable non-default modes");
                    disable_non_default_mode = true;
                }
            }
        }
        Ok(())
    }

    fn start_connector(&self, connector: &Rc<MetalConnector>, log_mode: bool) {
        let dd = &*connector.display.borrow();
        self.send_connected(connector, dd);
        match connector.frontend_state.get() {
            FrontState::Connected { non_desktop: false } => {}
            FrontState::Connected { non_desktop: true }
            | FrontState::Removed
            | FrontState::Disconnected
            | FrontState::Unavailable => return,
        }
        if log_mode && let Some(crtc) = connector.crtc.get() {
            let state = &*crtc.drm_state.borrow();
            log::info!(
                "Initialized connector {} with mode {:?}",
                dd.connector_id,
                state
                    .mode
                    .as_ref()
                    .map_or(Default::default(), |m| m.to_backend()),
            );
        }
        connector.has_damage.fetch_add(1);
        connector.cursor_changed.set(true);
        connector.schedule_present();
    }
}

impl CopyDeviceHolder {
    pub fn get(&self) -> Option<Rc<CopyDevice>> {
        self.dev
            .get_or_init(|| {
                match self
                    .registry
                    .get(self.id, self.devnum)?
                    .create_device()
                    .map(Some)
                {
                    Ok(d) => d,
                    Err(e) => {
                        log::error!(
                            "Could not get copy device for {}: {}",
                            self.devnum,
                            ErrorFmt(e),
                        );
                        None
                    }
                }
            })
            .clone()
    }
}
