use crate::backend::BackendConnectorState;
use crate::backend::BackendEvent;
use crate::backend::Connector;
use crate::backend::ConnectorEvent;
use crate::backend::ConnectorId;
use crate::backend::ConnectorKernelId;
use crate::backend::DrmDeviceId;
use crate::backend::Mode;
use crate::backend::MonitorInfo;
use crate::backend::transaction::BackendAppliedConnectorTransaction;
use crate::backend::transaction::BackendConnectorTransaction;
use crate::backend::transaction::BackendConnectorTransactionError;
use crate::backend::transaction::BackendConnectorTransactionType;
use crate::backend::transaction::BackendConnectorTransactionTypeDyn;
use crate::backend::transaction::BackendPreparedConnectorTransaction;
use crate::backends::wb_backend::FORMAT;
use crate::backends::wb_backend::NUM_IMAGES;
use crate::backends::wb_backend::WaylandBackend;
use crate::backends::wb_backend::WaylandBackendError;
use crate::backends::wb_backend::WaylandDevice;
use crate::cmm::cmm_primaries::Primaries;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::GfxFramebuffer;
use crate::gfx_api::GfxTexture;
use crate::gfx_api::ReleaseSync;
use crate::ifs::wl_output::OutputId;
use crate::object::Version;
use crate::scale::Scale;
use crate::time::Time;
use crate::utils::clonecell::CloneCell;
use crate::utils::errorfmt::ErrorFmt;
use crate::utils::fx_hash::FHashMap;
use crate::utils::liveness::Liveness;
use crate::utils::syncqueue::SyncQueue;
use crate::utils::type_view::TypeView;
use crate::utils::type_view::TypeViewExt1;
use crate::utils::type_view::TypeViewExt2;
use crate::video::Modifier;
use crate::video::allocator::BO_USE_IMPLICIT_SYNC;
use crate::video::drm::ConnectorType;
use crate::wire::WlBufferId;
use crate::wire::WlCallbackId;
use crate::wire::WlSurfaceId;
use crate::wire::WpFractionalScaleV1Id;
use crate::wire::WpViewportId;
use crate::wire::XdgSurfaceId;
use crate::wire::XdgToplevelId;
use crate::wire::ZwpLinuxBufferParamsV1Id;
use crate::wire::ZxdgToplevelDecorationV1Id;
use crate::wire::wl_buffer;
use crate::wire::wl_buffer::WlBufferEventHandler;
use crate::wire::wl_callback;
use crate::wire::wl_callback::WlCallbackEventHandler;
use crate::wire::wl_compositor;
use crate::wire::wl_surface;
use crate::wire::wl_surface::WlSurfaceEventHandler;
use crate::wire::wp_fractional_scale_manager_v1;
use crate::wire::wp_fractional_scale_v1;
use crate::wire::wp_fractional_scale_v1::WpFractionalScaleV1EventHandler;
use crate::wire::wp_viewport;
use crate::wire::wp_viewporter;
use crate::wire::xdg_surface;
use crate::wire::xdg_surface::XdgSurfaceEventHandler;
use crate::wire::xdg_toplevel;
use crate::wire::xdg_toplevel::XdgToplevelEventHandler;
use crate::wire::xdg_wm_base;
use crate::wire::zwp_linux_buffer_params_v1;
use crate::wire::zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1EventHandler;
use crate::wire::zwp_linux_dmabuf_v1;
use crate::wire::zxdg_decoration_manager_v1;
use crate::wire::zxdg_toplevel_decoration_v1;
use crate::wire::zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1EventHandler;
use crate::wl_usr::UsrCon;
use crate::wl_usr::usr_object::UsrObject;
use jay_proc::GetLiveness;
use run_on_drop::on_drop;
use std::any::Any;
use std::cell::Cell;
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::Rc;

pub mod wb_output_dfs_g_fuse;

impl WaylandBackend {
    pub async fn present_handler(self: Rc<Self>) {
        loop {
            let output = self.scheduled_present.pop().await;
            self.present(&output).await;
        }
    }

    fn usable_modifiers(&self, dev: &WaylandDevice) -> Result<Vec<Modifier>, WaylandBackendError> {
        let formats = dev.ctx.formats();
        let Some(format) = formats.get(&FORMAT.drm) else {
            return Err(WaylandBackendError::XRGB8888);
        };
        let host = self.modifiers.borrow();
        let modifiers: Vec<_> = format
            .write_modifiers
            .iter()
            .copied()
            .filter(|m| host.contains(m))
            .collect();
        if modifiers.is_empty() {
            return Err(WaylandBackendError::NoModifiers);
        }
        Ok(modifiers)
    }

    fn create_images(
        self: &Rc<Self>,
        output: &WaylandOutput,
        width: i32,
        height: i32,
    ) -> Result<Vec<Rc<WaylandImage>>, WaylandBackendError> {
        let con = &self.con;
        let dev = &output.dev;
        let modifiers = self.usable_modifiers(dev)?;
        let mut images = vec![];
        for _ in 0..NUM_IMAGES {
            let dma = &dev
                .allocator
                .allocate_with_usage(
                    &self.state.dma_buf_ids,
                    width,
                    height,
                    FORMAT,
                    modifiers.iter().copied(),
                    BO_USE_IMPLICIT_SYNC,
                )
                .map_err(WaylandBackendError::Allocator)?;
            let fb = match dev.ctx.clone().dmabuf_fb(dma) {
                Ok(f) => f,
                Err(e) => return Err(WaylandBackendError::CreateFramebuffer(e)),
            };
            let tex = match dev.ctx.clone().dmabuf_tex(dma) {
                Ok(f) => f,
                Err(e) => return Err(WaylandBackendError::CreateTexture(e)),
            };
            let params = WaylandBufferParams {
                con: con.clone(),
                id: con.id(),
                version: self.dmabuf_version.get(),
            };
            con.request(zwp_linux_dmabuf_v1::CreateParams {
                self_id: self.dmabuf.get(),
                params_id: params.id,
            });
            for (idx, plane) in dma.planes.iter().enumerate() {
                con.request(zwp_linux_buffer_params_v1::Add {
                    self_id: params.id,
                    fd: plane.fd.clone(),
                    plane_idx: idx as u32,
                    offset: plane.offset,
                    stride: plane.stride,
                    modifier: dma.modifier,
                });
            }
            let buffer: WlBufferId = con.id();
            con.request(zwp_linux_buffer_params_v1::CreateImmed {
                self_id: params.id,
                buffer_id: buffer,
                width: dma.width,
                height: dma.height,
                format: FORMAT.drm,
                flags: 0,
            });
            con.remove_obj(&params);
            let image = Rc::new(WaylandImage {
                backend: self.clone(),
                surface: output.surface,
                buffer,
                fb,
                tex,
                idle: Cell::new(true),
            });
            con.add_object(image.tv_wrap_rc_ref_clone::<BufferView>());
            images.push(image);
        }
        Ok(images)
    }

    pub(super) fn add_output(self: &Rc<Self>, dev: &Rc<WaylandDevice>) {
        const WIDTH: i32 = 800;
        const HEIGHT: i32 = 600;
        let con = &self.con;
        let surface = con.id();
        con.request(wl_compositor::CreateSurface {
            self_id: self.compositor.get(),
            id: surface,
        });
        let xdg_surface = con.id();
        con.request(xdg_wm_base::GetXdgSurface {
            self_id: self.wm_base.get(),
            id: xdg_surface,
            surface,
        });
        let toplevel = con.id();
        con.request(xdg_surface::GetToplevel {
            self_id: xdg_surface,
            id: toplevel,
        });
        con.request(xdg_toplevel::SetAppId {
            self_id: toplevel,
            app_id: "jay",
        });
        con.request(xdg_toplevel::SetTitle {
            self_id: toplevel,
            title: "Jay",
        });
        let mut decoration = ZxdgToplevelDecorationV1Id::NONE;
        if self.decoration_manager.get().is_some() {
            decoration = con.id();
            con.request(zxdg_decoration_manager_v1::GetToplevelDecoration {
                self_id: self.decoration_manager.get(),
                id: decoration,
                toplevel,
            });
            con.request(zxdg_toplevel_decoration_v1::SetMode {
                self_id: decoration,
                mode: 2,
            });
        }
        let viewport = con.id();
        con.request(wp_viewporter::GetViewport {
            self_id: self.viewporter.get(),
            id: viewport,
            surface,
        });
        let fractional_scale = con.id();
        con.request(wp_fractional_scale_manager_v1::GetFractionalScale {
            self_id: self.fractional_scale_manager.get(),
            id: fractional_scale,
            surface,
        });
        con.request(wl_surface::Commit { self_id: surface });
        let state = BackendConnectorState {
            serial: self.state.backend_connector_state_serials.next(),
            enabled: true,
            active: true,
            mode: Mode {
                width: WIDTH,
                height: HEIGHT,
                refresh_rate_millihz: 60_000,
            },
            non_desktop_override: None,
            vrr: false,
            tearing: false,
            format: FORMAT,
            color_space: Default::default(),
            eotf: Default::default(),
            gamma_lut: Default::default(),
        };
        let output = Rc::new(WaylandOutput {
            id: self.state.connector_ids.next(),
            backend: self.clone(),
            dev: dev.clone(),
            surface,
            xdg_surface,
            toplevel,
            viewport,
            fractional_scale,
            decoration,
            frame: Cell::new(WlCallbackId::NONE),
            events: Default::default(),
            cb: Default::default(),
            connected: Default::default(),
            configured: Default::default(),
            configured_width: Default::default(),
            configured_height: Default::default(),
            width: Cell::new(WIDTH),
            height: Cell::new(HEIGHT),
            scale: Default::default(),
            images: Default::default(),
            frame_pending: Default::default(),
            present_scheduled: Default::default(),
            state: RefCell::new(state),
            liveness: Default::default(),
        });
        con.add_object(output.tv_wrap_rc_ref_clone::<SurfaceView>());
        con.add_object(output.tv_wrap_rc_ref_clone::<XdgSurfaceView>());
        con.add_object(output.tv_wrap_rc_ref_clone::<ToplevelView>());
        con.add_object(output.tv_wrap_rc_ref_clone::<FractionalScaleView>());
        if output.decoration.is_some() {
            con.add_object(output.tv_wrap_rc_ref_clone::<DecorationView>());
        }
        self.outputs.set(output.surface, output);
    }

    pub fn active_output(&self, output: &Rc<WaylandOutput>) {
        self.state
            .backend_events
            .push(BackendEvent::NewConnector(output.clone()));
        output.events.push(ConnectorEvent::Connected(MonitorInfo {
            modes: Some(vec![]),
            output_id: OutputId::new("", "jay", "WaylandWindow", ""),
            width_mm: output.width.get(),
            height_mm: output.height.get(),
            non_desktop: false,
            non_desktop_effective: false,
            vrr_capable: false,
            eotfs: vec![],
            color_spaces: vec![],
            primaries: Primaries::SRGB,
            luminance: None,
            state: output.state.borrow().clone(),
        }));
        output.connected.set(true);
        output.changed();
        self.schedule_present(output);
    }

    fn update_images(self: &Rc<Self>, output: &Rc<WaylandOutput>) {
        let scale = output.scale.get();
        let [width, height] = scale.pixel_size([output.width.get(), output.height.get()]);
        self.con.request(wp_viewport::SetDestination {
            self_id: output.viewport,
            width: output.width.get(),
            height: output.height.get(),
        });
        let mut state = output.state.borrow().clone();
        if !output.images.borrow().is_empty()
            && state.mode.width == width
            && state.mode.height == height
        {
            return;
        }
        let images = match self.create_images(output, width, height) {
            Ok(i) => i,
            Err(e) => {
                log::error!("Fatal error: Could not create images: {}", ErrorFmt(e));
                self.state.ring.stop();
                return;
            }
        };
        for image in output.images.replace(images) {
            self.con
                .remove_obj(image.deref().tv_wrap_ref::<BufferView>());
        }
        state.serial = self.state.backend_connector_state_serials.next();
        state.mode.width = width;
        state.mode.height = height;
        *output.state.borrow_mut() = state.clone();
        if output.connected.get() {
            output.events.push(ConnectorEvent::State(state));
            output.changed();
        }
        self.schedule_present(output);
    }

    fn close(&self, output: &WaylandOutput) {
        self.state.ring.stop();
        let Some(output) = self.outputs.remove(&output.surface) else {
            return;
        };
        output.events.push(ConnectorEvent::Disconnected);
        output.events.push(ConnectorEvent::Removed);
        output.changed();
    }

    fn schedule_present(&self, output: &Rc<WaylandOutput>) {
        if output.frame_pending.get() {
            return;
        }
        if output.present_scheduled.replace(true) {
            return;
        }
        self.scheduled_present.push(output.clone());
    }

    async fn present(&self, output: &Rc<WaylandOutput>) {
        let _unset_scheduled = on_drop(|| output.present_scheduled.set(false));
        let Some(node) = self.state.root.outputs.get(&output.id) else {
            return;
        };
        let now = Time::now_unchecked().nsec();
        node.before_latch(now).await;
        let image = output
            .images
            .borrow()
            .iter()
            .find(|i| i.idle.get())
            .cloned();
        let Some(image) = image else {
            return;
        };
        let res = self.state.present_output(
            &node,
            &image.fb,
            self.state.color_manager.srgb_gamma22(),
            AcquireSync::Implicit,
            ReleaseSync::Implicit,
            &image.tex,
            true,
            None,
            self.state.color_manager.srgb_linear(),
        );
        if let Err(e) = res {
            log::error!("Could not render screen: {}", ErrorFmt(e));
            return;
        }
        image.idle.set(false);
        output.frame_pending.set(true);
        let con = &self.con;
        let frame = con.id();
        output.frame.set(frame);
        con.add_object(output.tv_wrap_rc_ref_clone::<FrameView>());
        con.request(wl_surface::Frame {
            self_id: output.surface,
            callback: frame,
        });
        con.request(wl_surface::Attach {
            self_id: output.surface,
            buffer: image.buffer,
            x: 0,
            y: 0,
        });
        con.request(wl_surface::Damage {
            self_id: output.surface,
            x: 0,
            y: 0,
            width: i32::MAX,
            height: i32::MAX,
        });
        con.request(wl_surface::Commit {
            self_id: output.surface,
        });
        self.state.set_backend_idle(false);
    }
}

#[derive(GetLiveness)]
pub struct WaylandOutput {
    pub id: ConnectorId,
    backend: Rc<WaylandBackend>,
    dev: Rc<WaylandDevice>,
    surface: WlSurfaceId,
    xdg_surface: XdgSurfaceId,
    toplevel: XdgToplevelId,
    viewport: WpViewportId,
    fractional_scale: WpFractionalScaleV1Id,
    decoration: ZxdgToplevelDecorationV1Id,
    frame: Cell<WlCallbackId>,
    events: SyncQueue<ConnectorEvent>,
    cb: CloneCell<Option<Rc<dyn Fn()>>>,
    connected: Cell<bool>,
    configured: Cell<bool>,
    configured_width: Cell<i32>,
    configured_height: Cell<i32>,
    width: Cell<i32>,
    height: Cell<i32>,
    pub scale: Cell<Scale>,
    images: RefCell<Vec<Rc<WaylandImage>>>,
    frame_pending: Cell<bool>,
    present_scheduled: Cell<bool>,
    state: RefCell<BackendConnectorState>,
    liveness: Liveness,
}

struct WaylandImage {
    backend: Rc<WaylandBackend>,
    surface: WlSurfaceId,
    buffer: WlBufferId,
    fb: Rc<dyn GfxFramebuffer>,
    tex: Rc<dyn GfxTexture>,
    idle: Cell<bool>,
}

impl WaylandImage {
    fn released(&self) {
        self.idle.set(true);
        if let Some(output) = self.backend.outputs.get(&self.surface) {
            self.backend.schedule_present(&output);
        }
    }
}

impl WaylandOutput {
    pub fn clear(&self) {
        self.images.take();
        self.cb.take();
    }

    fn changed(&self) {
        if let Some(cb) = self.cb.get() {
            cb();
        }
    }

    fn frame_done(self: &Rc<Self>) {
        self.frame_pending.set(false);
        self.backend.schedule_present(self);
        self.backend.state.vblank(self.id);
    }

    fn handle_configure(self: &Rc<Self>) {
        let width = self.configured_width.get();
        let height = self.configured_height.get();
        if width > 0 {
            self.width.set(width);
        }
        if height > 0 {
            self.height.set(height);
        }
        self.configured.set(true);
        self.backend.update_images(self);
    }

    fn handle_preferred_scale(self: &Rc<Self>, scale: u32) {
        self.scale.set(Scale::from_wl(scale));
        if self.configured.get() {
            self.backend.update_images(self);
        }
    }
}

impl Connector for WaylandOutput {
    fn id(&self) -> ConnectorId {
        self.id
    }

    fn kernel_id(&self) -> ConnectorKernelId {
        ConnectorKernelId {
            ty: ConnectorType::EmbeddedWindow,
            idx: self.id.raw(),
        }
    }

    fn event(&self) -> Option<ConnectorEvent> {
        self.events.pop()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.cb.set(Some(cb));
    }

    fn damage(&self) {}

    fn drm_dev(&self) -> Option<DrmDeviceId> {
        Some(self.dev.drm.id())
    }

    fn effectively_locked(&self) -> bool {
        true
    }

    fn state(&self) -> BackendConnectorState {
        self.state.borrow().clone()
    }

    fn transaction_type(&self) -> Box<dyn BackendConnectorTransactionTypeDyn> {
        Box::new(WaylandTransactionType)
    }

    fn create_transaction(
        &self,
    ) -> Result<Box<dyn BackendConnectorTransaction>, BackendConnectorTransactionError> {
        Ok(Box::new(WaylandTransaction::default()))
    }
}

#[derive(Hash, Eq, PartialEq)]
struct WaylandTransactionType;
impl BackendConnectorTransactionType for WaylandTransactionType {}

#[derive(Default)]
struct WaylandTransaction {
    connectors: FHashMap<ConnectorId, Rc<WaylandOutput>>,
}
impl WaylandTransaction {
    fn send_state(&self) {
        for con in self.connectors.values() {
            let mut state = con.state.borrow().clone();
            state.serial = con.backend.state.backend_connector_state_serials.next();
            con.events.push(ConnectorEvent::State(state));
        }
    }
}
impl BackendConnectorTransaction for WaylandTransaction {
    fn add(
        &mut self,
        connector: &Rc<dyn Connector>,
        _change: BackendConnectorState,
    ) -> Result<(), BackendConnectorTransactionError> {
        let con = (connector.clone() as Rc<dyn Any>)
            .downcast::<WaylandOutput>()
            .map_err(|_| {
                BackendConnectorTransactionError::UnsupportedConnectorType(connector.kernel_id())
            })?;
        self.connectors.insert(con.id, con.clone());
        Ok(())
    }
    fn prepare(
        self: Box<Self>,
    ) -> Result<Box<dyn BackendPreparedConnectorTransaction>, BackendConnectorTransactionError>
    {
        Ok(self)
    }
}
impl BackendPreparedConnectorTransaction for WaylandTransaction {
    fn apply(
        self: Box<Self>,
    ) -> Result<Box<dyn BackendAppliedConnectorTransaction>, BackendConnectorTransactionError> {
        self.send_state();
        Ok(self)
    }
}
impl BackendAppliedConnectorTransaction for WaylandTransaction {
    fn commit(self: Box<Self>) {}
    fn rollback(self: Box<Self>) -> Result<(), BackendConnectorTransactionError> {
        self.send_state();
        Ok(())
    }
}

pub struct WaylandBufferParams {
    pub con: Rc<UsrCon>,
    pub id: ZwpLinuxBufferParamsV1Id,
    pub version: Version,
}

impl ZwpLinuxBufferParamsV1EventHandler for WaylandBufferParams {
    type Error = !;

    fn created(
        &self,
        _ev: zwp_linux_buffer_params_v1::Created,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn failed(
        &self,
        _ev: zwp_linux_buffer_params_v1::Failed,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

usr_object_base! {
    self = WaylandBufferParams = ZwpLinuxBufferParamsV1;
    version = self.version;
}

impl UsrObject for WaylandBufferParams {
    fn destroy(&self) {
        self.con
            .request(zwp_linux_buffer_params_v1::Destroy { self_id: self.id });
    }
}

struct BufferView;

impl WlBufferEventHandler for TypeView<WaylandImage, BufferView> {
    type Error = !;

    fn release(&self, _ev: wl_buffer::Release, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.released();
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandImage, BufferView> = WlBuffer;
    id = self.buffer;
    version = self.backend.dmabuf_version.get();
}

impl UsrObject for TypeView<WaylandImage, BufferView> {
    fn destroy(&self) {
        self.backend.con.request(wl_buffer::Destroy {
            self_id: self.buffer,
        });
    }
}

struct SurfaceView;

impl WlSurfaceEventHandler for TypeView<WaylandOutput, SurfaceView> {
    type Error = !;

    fn enter(&self, _ev: wl_surface::Enter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn leave(&self, _ev: wl_surface::Leave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn preferred_buffer_scale(
        &self,
        _ev: wl_surface::PreferredBufferScale,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn preferred_buffer_transform(
        &self,
        _ev: wl_surface::PreferredBufferTransform,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandOutput, SurfaceView> = WlSurface;
    id = self.surface;
    version = self.backend.compositor_version.get();
}

impl UsrObject for TypeView<WaylandOutput, SurfaceView> {
    fn destroy(&self) {
        self.backend.con.request(wl_surface::Destroy {
            self_id: self.surface,
        });
    }
}

struct XdgSurfaceView;

impl XdgSurfaceEventHandler for TypeView<WaylandOutput, XdgSurfaceView> {
    type Error = !;

    fn configure(&self, ev: xdg_surface::Configure, slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.backend.con.request(xdg_surface::AckConfigure {
            self_id: self.xdg_surface,
            serial: ev.serial,
        });
        slf.tv_unwrap_rc_ref().handle_configure();
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandOutput, XdgSurfaceView> = XdgSurface;
    id = self.xdg_surface;
    version = self.backend.wm_base_version.get();
}

impl UsrObject for TypeView<WaylandOutput, XdgSurfaceView> {
    fn destroy(&self) {
        self.backend.con.request(crate::wire::xdg_surface::Destroy {
            self_id: self.xdg_surface,
        });
    }
}

struct ToplevelView;

impl XdgToplevelEventHandler for TypeView<WaylandOutput, ToplevelView> {
    type Error = !;

    fn configure(
        &self,
        ev: xdg_toplevel::Configure<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.configured_width.set(ev.width);
        self.configured_height.set(ev.height);
        Ok(())
    }

    fn close(&self, _ev: xdg_toplevel::Close, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.backend.close(self);
        Ok(())
    }

    fn configure_bounds(
        &self,
        _ev: xdg_toplevel::ConfigureBounds,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn wm_capabilities(
        &self,
        _ev: xdg_toplevel::WmCapabilities<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandOutput, ToplevelView> = XdgToplevel;
    id = self.toplevel;
    version = self.backend.wm_base_version.get();
}

impl UsrObject for TypeView<WaylandOutput, ToplevelView> {
    fn destroy(&self) {
        self.backend.con.request(xdg_toplevel::Destroy {
            self_id: self.toplevel,
        });
    }
}

struct DecorationView;

impl ZxdgToplevelDecorationV1EventHandler for TypeView<WaylandOutput, DecorationView> {
    type Error = !;

    fn configure(
        &self,
        _ev: zxdg_toplevel_decoration_v1::Configure,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandOutput, DecorationView> = ZxdgToplevelDecorationV1;
    id = self.decoration;
    version = Version(1);
}

impl UsrObject for TypeView<WaylandOutput, DecorationView> {
    fn destroy(&self) {
        self.backend
            .con
            .request(zxdg_toplevel_decoration_v1::Destroy {
                self_id: self.decoration,
            });
    }
}

struct FractionalScaleView;

impl WpFractionalScaleV1EventHandler for TypeView<WaylandOutput, FractionalScaleView> {
    type Error = !;

    fn preferred_scale(
        &self,
        ev: wp_fractional_scale_v1::PreferredScale,
        slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        slf.tv_unwrap_rc_ref().handle_preferred_scale(ev.scale);
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandOutput, FractionalScaleView> = WpFractionalScaleV1;
    id = self.fractional_scale;
    version = Version(1);
}

impl UsrObject for TypeView<WaylandOutput, FractionalScaleView> {
    fn destroy(&self) {
        self.backend.con.request(wp_fractional_scale_v1::Destroy {
            self_id: self.fractional_scale,
        });
    }
}

struct FrameView;

impl WlCallbackEventHandler for TypeView<WaylandOutput, FrameView> {
    type Error = !;

    fn done(&self, _ev: wl_callback::Done, slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.backend.con.remove_obj(slf.deref());
        slf.tv_unwrap_rc_ref().frame_done();
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandOutput, FrameView> = WlCallback;
    id = self.frame.get();
    version = Version(1);
}

impl UsrObject for TypeView<WaylandOutput, FrameView> {
    fn destroy(&self) {}
}
