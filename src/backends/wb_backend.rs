use crate::async_engine::Phase;
use crate::async_engine::SpawnedFuture;
use crate::backend::Backend;
use crate::backend::BackendDrmDevice;
use crate::backend::BackendEvent;
use crate::backend::DrmDeviceId;
use crate::backend::DrmEvent;
use crate::backends::wb_backend::wb_input::WaylandSeat;
use crate::backends::wb_backend::wb_output::WaylandOutput;
use crate::env::WAYLAND_DISPLAY;
use crate::env::XDG_RUNTIME_DIR;
use crate::format::Format;
use crate::format::XRGB8888;
use crate::gfx_api::GfxApi;
use crate::gfx_api::GfxContext;
use crate::gfx_api::GfxError;
use crate::globals::GlobalName;
use crate::object::Interface;
use crate::object::Version;
use crate::object::WL_DISPLAY_ID;
use crate::state::State;
use crate::utils::clonecell::CloneCell;
use crate::utils::copyhashmap::CopyHashMap;
use crate::utils::fuse::fuse_inode::FuseInodeWithKey;
use crate::utils::fx_hash::FHashSet;
use crate::utils::hash_map_ext::HashMapExt;
use crate::utils::liveness::Liveness;
use crate::utils::on_drop_event::OnDropEvent;
use crate::utils::ptr_ext::PtrExt;
use crate::utils::queue::AsyncQueue;
use crate::utils::type_view::TypeView;
use crate::utils::type_view::TypeViewExt1;
use crate::utils::type_view::TypeViewExt2;
use crate::video::Modifier;
use crate::video::allocator::Allocator;
use crate::video::allocator::AllocatorError;
use crate::video::drm::Drm;
use crate::video::drm::DrmError;
use crate::video::drm::DrmVersion;
use crate::video::drm::NodeType;
use crate::video::drm::get_drm_nodes_from_dev;
use crate::wire::ObjectId;
use crate::wire::WlCompositor;
use crate::wire::WlCompositorId;
use crate::wire::WlRegistryId;
use crate::wire::WlSeat;
use crate::wire::WlSurfaceId;
use crate::wire::WpFractionalScaleManagerV1;
use crate::wire::WpFractionalScaleManagerV1Id;
use crate::wire::WpViewporter;
use crate::wire::WpViewporterId;
use crate::wire::XdgWmBase;
use crate::wire::XdgWmBaseId;
use crate::wire::ZwpLinuxDmabufFeedbackV1Id;
use crate::wire::ZwpLinuxDmabufV1;
use crate::wire::ZwpLinuxDmabufV1Id;
use crate::wire::ZxdgDecorationManagerV1;
use crate::wire::ZxdgDecorationManagerV1Id;
use crate::wire::wl_display;
use crate::wire::wl_registry;
use crate::wire::wl_registry::Global;
use crate::wire::wl_registry::GlobalRemove;
use crate::wire::wl_registry::WlRegistryEventHandler;
use crate::wire::xdg_wm_base::Destroy;
use crate::wire::xdg_wm_base::Ping;
use crate::wire::xdg_wm_base::Pong;
use crate::wire::xdg_wm_base::XdgWmBaseEventHandler;
use crate::wire::zwp_linux_dmabuf_feedback_v1;
use crate::wire::zwp_linux_dmabuf_feedback_v1::Done;
use crate::wire::zwp_linux_dmabuf_feedback_v1::FormatTable;
use crate::wire::zwp_linux_dmabuf_feedback_v1::MainDevice;
use crate::wire::zwp_linux_dmabuf_feedback_v1::TrancheDone;
use crate::wire::zwp_linux_dmabuf_feedback_v1::TrancheFlags;
use crate::wire::zwp_linux_dmabuf_feedback_v1::TrancheFormats;
use crate::wire::zwp_linux_dmabuf_feedback_v1::TrancheTargetDevice;
use crate::wire::zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1EventHandler;
use crate::wire::zwp_linux_dmabuf_v1;
use crate::wl_usr::UsrCon;
use crate::wl_usr::UsrConError;
use crate::wl_usr::UsrConOwner;
use crate::wl_usr::usr_object::UsrObject;
use jay_algorithms::mmap::mmap;
use jay_algorithms::oserror::OsError;
use jay_algorithms::oserror::OsErrorExt2;
use jay_proc::GetLiveness;
use jay_proc::Pod;
use std::cell::Cell;
use std::cell::RefCell;
use std::error::Error;
use std::future::pending;
use std::rc::Rc;
use thiserror::Error;
use uapi::c;
use uapi::c::dev_t;

mod wb_dfs_g_fuse;
mod wb_input;
mod wb_output;

#[derive(Debug, Error)]
pub enum WaylandBackendError {
    #[error("XDG_RUNTIME_DIR is not set")]
    XrdNotSet,
    #[error("WAYLAND_DISPLAY is not set")]
    WaylandDisplayNotSet,
    #[error("Could not connect to the wayland compositor")]
    Connect(#[source] UsrConError),
    #[error("The connection to the wayland compositor was lost")]
    Disconnected,
    #[error("The compositor did not send a main device")]
    NoMainDevice,
    #[error("The wayland compositor does not support version {version} of {interface}")]
    MissingGlobal {
        interface: &'static str,
        version: u32,
    },
    #[error("Could not determine the DRM nodes of the main device")]
    GetDrmNodes(#[source] OsError),
    #[error("The main device has no DRM nodes")]
    NoDrmNodes,
    #[error("Could not open the DRM node")]
    OpenDrmNode(#[source] OsError),
    #[error("The drm subsystem returned an error")]
    Drm(#[source] DrmError),
    #[error("The allocator returned an error")]
    Allocator(#[source] AllocatorError),
    #[error("Could not create a graphics API context")]
    CreateGfx(#[source] GfxError),
    #[error("Could not create a framebuffer from a dmabuf")]
    CreateFramebuffer(#[source] GfxError),
    #[error("Could not create a texture from a dmabuf")]
    CreateTexture(#[source] GfxError),
    #[error("Render device does not support XRGB8888 format")]
    XRGB8888,
    #[error("The render device and the wayland compositor have no XRGB8888 modifier in common")]
    NoModifiers,
}

const FORMAT: &Format = XRGB8888;
const NUM_IMAGES: usize = 2;
const COMPOSITOR_MIN_VERSION: u32 = 4;
const DMABUF_MIN_VERSION: u32 = 4;

pub async fn create(state: &Rc<State>) -> Result<Rc<WaylandBackend>, WaylandBackendError> {
    let Some(wd) = *WAYLAND_DISPLAY else {
        return Err(WaylandBackendError::WaylandDisplayNotSet);
    };
    let path = if wd.starts_with("/") {
        wd.to_string()
    } else {
        let Some(xrd) = *XDG_RUNTIME_DIR else {
            return Err(WaylandBackendError::XrdNotSet);
        };
        format!("{xrd}/{wd}")
    };
    let con = UsrCon::new(
        &state.ring,
        &state.wheel,
        &state.eng,
        &state.dma_buf_ids,
        &path,
        0,
    )
    .await
    .map_err(WaylandBackendError::Connect)?;
    let backend = Rc::new(WaylandBackend {
        state: state.clone(),
        registry: con.id(),
        con,
        dead: Default::default(),
        running: Default::default(),
        compositor: Cell::new(WlCompositorId::NONE),
        compositor_version: Cell::new(Version(1)),
        wm_base: Cell::new(XdgWmBaseId::NONE),
        wm_base_version: Cell::new(Version(1)),
        dmabuf: Cell::new(ZwpLinuxDmabufV1Id::NONE),
        dmabuf_version: Cell::new(Version(1)),
        viewporter: Cell::new(WpViewporterId::NONE),
        fractional_scale_manager: Cell::new(WpFractionalScaleManagerV1Id::NONE),
        decoration_manager: Cell::new(ZxdgDecorationManagerV1Id::NONE),
        main_device: Default::default(),
        modifiers: Default::default(),
        dev: Default::default(),
        outputs: Default::default(),
        seats: Default::default(),
        scheduled_present: Default::default(),
        liveness: Default::default(),
    });
    backend.con.owner.set(Some(backend.clone()));
    if let Err(e) = backend.init().await {
        backend.clear();
        return Err(e);
    }
    Ok(backend)
}

impl Backend for WaylandBackend {
    fn run(self: Rc<Self>) -> SpawnedFuture<Result<(), Box<dyn Error>>> {
        let slf = self.clone();
        self.state.eng.spawn("wayland backend", async move {
            slf.run().await?;
            Ok(())
        })
    }

    fn clear(&self) {
        self.con.owner.take();
        self.con.kill();
        self.scheduled_present.clear();
        self.dev.take();
        for output in self.outputs.lock().drain_values() {
            output.clear();
        }
        for seat in self.seats.lock().drain_values() {
            seat.clear();
        }
    }

    fn debugfs(self: Rc<Self>) -> Option<FuseInodeWithKey> {
        self.debugfs()
    }
}

#[derive(GetLiveness)]
pub struct WaylandBackend {
    state: Rc<State>,
    con: Rc<UsrCon>,
    dead: Cell<bool>,
    running: Cell<bool>,
    registry: WlRegistryId,
    compositor: Cell<WlCompositorId>,
    compositor_version: Cell<Version>,
    wm_base: Cell<XdgWmBaseId>,
    wm_base_version: Cell<Version>,
    dmabuf: Cell<ZwpLinuxDmabufV1Id>,
    dmabuf_version: Cell<Version>,
    viewporter: Cell<WpViewporterId>,
    fractional_scale_manager: Cell<WpFractionalScaleManagerV1Id>,
    decoration_manager: Cell<ZxdgDecorationManagerV1Id>,
    main_device: Cell<Option<dev_t>>,
    modifiers: RefCell<FHashSet<Modifier>>,
    dev: CloneCell<Option<Rc<WaylandDevice>>>,
    outputs: CopyHashMap<WlSurfaceId, Rc<WaylandOutput>>,
    seats: CopyHashMap<GlobalName, Rc<WaylandSeat>>,
    scheduled_present: AsyncQueue<Rc<WaylandOutput>>,
    liveness: Liveness,
}

struct WaylandDevice {
    drm: Drm,
    ctx: Rc<dyn GfxContext>,
    allocator: Allocator,
}

impl WaylandBackend {
    async fn init(self: &Rc<Self>) -> Result<(), WaylandBackendError> {
        let con = &self.con;
        con.add_object(self.tv_wrap_rc_ref_clone::<RegistryView>());
        con.request(wl_display::GetRegistry {
            self_id: WL_DISPLAY_ID,
            registry: self.registry,
        });
        {
            let ode = OnDropEvent::default();
            let signal = ode.event();
            con.sync(move || drop(ode));
            signal.triggered().await;
        }
        if self.dead.get() {
            return Err(WaylandBackendError::Disconnected);
        }
        macro_rules! check {
            ($field:ident, $interface:ident, $version:expr) => {
                if self.$field.get().is_none() {
                    return Err(WaylandBackendError::MissingGlobal {
                        interface: crate::wire::$interface.name(),
                        version: $version,
                    });
                }
            };
        }
        check!(compositor, WlCompositor, COMPOSITOR_MIN_VERSION);
        check!(wm_base, XdgWmBase, 1);
        check!(dmabuf, ZwpLinuxDmabufV1, DMABUF_MIN_VERSION);
        check!(viewporter, WpViewporter, 1);
        check!(fractional_scale_manager, WpFractionalScaleManagerV1, 1);
        {
            let id = con.id();
            let ode = OnDropEvent::default();
            let signal = ode.event();
            con.add_object(Rc::new(Feedback {
                id,
                _done: ode,
                backend: self.clone(),
                table: Default::default(),
                tranche_device: Default::default(),
                tranche_modifiers: Default::default(),
            }));
            con.request(zwp_linux_dmabuf_v1::GetDefaultFeedback {
                self_id: self.dmabuf.get(),
                id,
            });
            signal.triggered().await;
        }
        if self.dead.get() {
            return Err(WaylandBackendError::Disconnected);
        }
        let Some(main_device) = self.main_device.get() else {
            return Err(WaylandBackendError::NoMainDevice);
        };
        let dev = create_device(&self.state, main_device)?;
        self.dev.set(Some(dev.clone()));
        self.add_output(&dev);
        Ok(())
    }

    async fn run(self: Rc<Self>) -> Result<(), WaylandBackendError> {
        if self.dead.get() {
            return Err(WaylandBackendError::Disconnected);
        }
        let Some(dev) = self.dev.get() else {
            return Err(WaylandBackendError::Disconnected);
        };
        self.running.set(true);
        let _present = self.state.eng.spawn2(
            "present handler",
            Phase::Present,
            self.clone().present_handler(),
        );
        self.state.set_render_ctx(Some(dev.ctx.clone()));
        self.state
            .backend_events
            .push(BackendEvent::NewDrmDevice(Rc::new(WaylandDrmDevice {
                id: dev.drm.id(),
                dev: dev.clone(),
            })));
        for seat in self.seats.lock().values() {
            seat.announce();
        }
        for output in self.outputs.lock().values() {
            self.active_output(output);
        }
        self.state
            .backend_events
            .push(BackendEvent::DevicesEnumerated);
        pending().await
    }

    fn bind<T>(&self, name: GlobalName, interface: Interface, version: Version) -> T
    where
        T: From<ObjectId> + Into<ObjectId> + Copy,
    {
        let id: T = self.con.id();
        self.con.request(wl_registry::Bind {
            self_id: self.registry,
            name: name.raw(),
            interface: interface.name(),
            version: version.0,
            id: id.into(),
        });
        id
    }

    fn handle_global(self: &Rc<Self>, name: GlobalName, interface: &str, version: u32) {
        if interface == WlCompositor.name() {
            if version >= COMPOSITOR_MIN_VERSION && self.compositor.get().is_none() {
                let version = Version(version.min(6));
                self.compositor_version.set(version);
                self.compositor.set(self.bind(name, WlCompositor, version));
            }
        } else if interface == XdgWmBase.name() {
            if self.wm_base.get().is_none() {
                let version = Version(version.min(5));
                self.wm_base_version.set(version);
                self.wm_base.set(self.bind(name, XdgWmBase, version));
                self.con
                    .add_object(self.tv_wrap_rc_ref_clone::<WmBaseView>());
            }
        } else if interface == ZwpLinuxDmabufV1.name() {
            if version >= DMABUF_MIN_VERSION && self.dmabuf.get().is_none() {
                let version = Version(version.min(5));
                self.dmabuf_version.set(version);
                self.dmabuf.set(self.bind(name, ZwpLinuxDmabufV1, version));
            }
        } else if interface == WpViewporter.name() {
            if self.viewporter.get().is_none() {
                self.viewporter
                    .set(self.bind(name, WpViewporter, Version(1)));
            }
        } else if interface == WpFractionalScaleManagerV1.name() {
            if self.fractional_scale_manager.get().is_none() {
                self.fractional_scale_manager.set(self.bind(
                    name,
                    WpFractionalScaleManagerV1,
                    Version(1),
                ));
            }
        } else if interface == ZxdgDecorationManagerV1.name() {
            if self.decoration_manager.get().is_none() {
                self.decoration_manager
                    .set(self.bind(name, ZxdgDecorationManagerV1, Version(1)));
            }
        } else if interface == WlSeat.name() {
            self.add_seat(name, version);
        }
    }

    fn handle_global_remove(&self, name: GlobalName) {
        if let Some(seat) = self.seats.remove(&name) {
            seat.remove();
        }
    }
}

fn create_device(
    state: &Rc<State>,
    main_device: dev_t,
) -> Result<Rc<WaylandDevice>, WaylandBackendError> {
    let nodes = get_drm_nodes_from_dev(main_device).map_err(WaylandBackendError::GetDrmNodes)?;
    let node = nodes[NodeType::Render]
        .as_ref()
        .or(nodes[NodeType::Primary].as_ref())
        .ok_or(WaylandBackendError::NoDrmNodes)?;
    let fd = uapi::open(&**node, c::O_RDWR | c::O_CLOEXEC, 0)
        .map_os_err(WaylandBackendError::OpenDrmNode)?;
    let drm = Drm::open_existing(state.drm_dev_ids.next(), Rc::new(fd))
        .map_err(WaylandBackendError::Drm)?;
    let allocator = Allocator::from_drm(&drm).map_err(WaylandBackendError::Allocator)?;
    let ctx = state
        .create_gfx_context(&drm, None)
        .map_err(WaylandBackendError::CreateGfx)?;
    Ok(Rc::new(WaylandDevice {
        drm,
        ctx,
        allocator,
    }))
}

impl UsrConOwner for WaylandBackend {
    fn killed(&self) {
        self.dead.set(true);
        if self.running.get() {
            log::error!("Fatal error: The connection to the wayland compositor was lost");
            self.state.ring.stop();
        }
    }
}

struct WaylandDrmDevice {
    id: DrmDeviceId,
    dev: Rc<WaylandDevice>,
}

impl BackendDrmDevice for WaylandDrmDevice {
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
        self.dev.drm.dev()
    }

    fn make_render_device(&self) {
        log::warn!("make_render_device is not supported by the wayland backend");
    }

    fn set_gfx_api(&self, _api: GfxApi) {
        log::warn!("set_gfx_api is not supported by the wayland backend");
    }

    fn gfx_api(&self) -> GfxApi {
        self.dev.ctx.gfx_api()
    }

    fn version(&self) -> Result<DrmVersion, DrmError> {
        self.dev.drm.version()
    }

    fn set_direct_scanout_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn is_render_device(&self) -> bool {
        true
    }
}

pub struct RegistryView;

impl WlRegistryEventHandler for TypeView<WaylandBackend, RegistryView> {
    type Error = !;

    fn global(&self, ev: Global<'_>, slf: &Rc<Self>) -> Result<(), Self::Error> {
        slf.tv_unwrap_rc_ref().handle_global(
            GlobalName::from_raw(ev.name),
            ev.interface,
            ev.version,
        );
        Ok(())
    }

    fn global_remove(&self, ev: GlobalRemove, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.handle_global_remove(GlobalName::from_raw(ev.name));
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandBackend, RegistryView> = WlRegistry;
    id = self.registry;
    version = Version(1);
}

impl UsrObject for TypeView<WaylandBackend, RegistryView> {
    fn destroy(&self) {}
}

pub struct WmBaseView;

impl XdgWmBaseEventHandler for TypeView<WaylandBackend, WmBaseView> {
    type Error = !;

    fn ping(&self, ev: Ping, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.con.request(Pong {
            self_id: self.wm_base.get(),
            serial: ev.serial,
        });
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandBackend, WmBaseView> = XdgWmBase;
    id = self.wm_base.get();
    version = self.wm_base_version.get();
}

impl UsrObject for TypeView<WaylandBackend, WmBaseView> {
    fn destroy(&self) {
        self.con.request(Destroy {
            self_id: self.wm_base.get(),
        });
    }
}

struct Feedback {
    id: ZwpLinuxDmabufFeedbackV1Id,
    _done: OnDropEvent,
    backend: Rc<WaylandBackend>,
    table: RefCell<Vec<FormatTableEntry>>,
    tranche_device: Cell<Option<dev_t>>,
    tranche_modifiers: Cell<Option<FHashSet<Modifier>>>,
}

#[repr(C)]
#[derive(Copy, Clone, Pod)]
struct FormatTableEntry {
    format: u32,
    _padding: u32,
    modifier: u64,
}

#[derive(Debug, Error)]
enum FeedbackError {
    #[error("Could not map the format table")]
    MapFormatTable(#[source] OsError),
    #[error("The format table size {0} is not a multiple of the entry size")]
    FormatTableSize(u32),
}

impl ZwpLinuxDmabufFeedbackV1EventHandler for Feedback {
    type Error = FeedbackError;

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.backend.con.remove_obj(self);
        Ok(())
    }

    fn format_table(&self, ev: FormatTable, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let mut table = vec![];
        if ev.size > 0 {
            let map = mmap(ev.size as _, c::PROT_READ, c::MAP_PRIVATE, ev.fd.raw(), 0)
                .map_err(FeedbackError::MapFormatTable)?;
            let entries = uapi::pod_iter::<FormatTableEntry, _>(unsafe { map.ptr.deref() })
                .map_err(|_| FeedbackError::FormatTableSize(ev.size))?;
            table.extend(entries);
        }
        *self.table.borrow_mut() = table;
        Ok(())
    }

    fn main_device(&self, ev: MainDevice, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.backend.main_device.set(Some(ev.device));
        Ok(())
    }

    fn tranche_done(&self, _ev: TrancheDone, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let modifiers = self.tranche_modifiers.take();
        let device = self.tranche_device.take();
        if device == self.backend.main_device.get() {
            let mods = &mut *self.backend.modifiers.borrow_mut();
            if mods.is_empty() {
                *mods = modifiers.unwrap_or_default();
            }
        }
        Ok(())
    }

    fn tranche_target_device(
        &self,
        ev: TrancheTargetDevice,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.tranche_device.set(Some(ev.device));
        Ok(())
    }

    fn tranche_formats(&self, ev: TrancheFormats<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let table = &*self.table.borrow();
        let mut mods = FHashSet::default();
        for &idx in ev.indices {
            if let Some(entry) = table.get(idx as usize)
                && entry.format == FORMAT.drm
            {
                mods.insert(entry.modifier);
            }
        }
        self.tranche_modifiers.set(Some(mods));
        Ok(())
    }

    fn tranche_flags(&self, _ev: TrancheFlags, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}

usr_object_base! {
    self = Feedback = ZwpLinuxDmabufFeedbackV1;
    id = self.id;
    version = self.backend.dmabuf_version.get();
}

impl UsrObject for Feedback {
    fn destroy(&self) {
        self.backend
            .con
            .request(zwp_linux_dmabuf_feedback_v1::Destroy { self_id: self.id });
    }
}
