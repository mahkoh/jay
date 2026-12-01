use crate::backend::DrmDeviceId;
use crate::cmm::cmm_description::ColorDescription;
use crate::cmm::cmm_description::LinearColorDescription;
use crate::cpu_worker::CpuWorker;
use crate::format::ARGB8888;
use crate::format::Format;
use crate::format::XRGB8888;
use crate::gfx_api::AcquireSync;
use crate::gfx_api::AsyncShmGfxTexture;
use crate::gfx_api::AsyncShmGfxTextureCallback;
use crate::gfx_api::AsyncShmGfxTextureTransferCancellable;
use crate::gfx_api::BufferResvUser;
use crate::gfx_api::CopyTexture;
use crate::gfx_api::FdSync;
use crate::gfx_api::FillRect;
use crate::gfx_api::FramebufferRect;
use crate::gfx_api::GfxApi;
use crate::gfx_api::GfxApiOp;
use crate::gfx_api::GfxBlendBuffer;
use crate::gfx_api::GfxContext;
use crate::gfx_api::GfxError;
use crate::gfx_api::GfxFormat;
use crate::gfx_api::GfxFramebuffer;
use crate::gfx_api::GfxInternalFramebuffer;
use crate::gfx_api::GfxStagingBuffer;
use crate::gfx_api::GfxTexture;
use crate::gfx_api::PendingShmTransfer;
use crate::gfx_api::ReleaseSync;
use crate::gfx_api::ResetStatus;
use crate::gfx_api::ShmGfxTexture;
use crate::gfx_api::ShmMemory;
use crate::it::test_backend::TestrunSetupOptions;
use crate::rect::Rect;
use crate::rect::Region;
use crate::syncobj::SyncobjCtx;
use crate::syncobj::SyncobjError;
use crate::theme::Color;
use crate::udmabuf::Udmabuf;
use crate::utils::bhash::BHashMap;
use crate::utils::errorfmt::ErrorFmt;
use crate::utils::fx_hash::FHashSet;
use crate::video::LINEAR_MODIFIER;
use crate::video::allocator::Allocator;
use crate::video::allocator::AllocatorError;
use crate::video::dmabuf::DmaBuf;
use crate::video::dmabuf::DmaBufIds;
use crate::video::drm::Drm;
use crate::video::drm::DrmError;
use bstr::ByteSlice;
use jay_algorithms::mmap::Mmapped;
use jay_algorithms::mmap::mmap;
use jay_algorithms::oserror::OsError;
use jay_algorithms::oserror::OsErrorExt2;
use std::any::Any;
use std::cell::Cell;
use std::cell::RefCell;
use std::error::Error;
use std::ffi::CString;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::io;
use std::mem;
use std::ops::Deref;
use std::os::unix::ffi::OsStrExt;
use std::ptr;
use std::rc::Rc;
use thiserror::Error;
use uapi::OwnedFd;
use uapi::c;

#[derive(Error, Debug)]
enum TestGfxError {
    #[error("Could not access the client memory")]
    AccessFailed(#[source] Box<dyn Error + Sync + Send>),
    #[error("Text API does not support blend buffers")]
    NoBlendBuffer,
    #[error("Could not read /dev/dri")]
    ReadDri(#[source] io::Error),
    #[error("There are no drm nodes in /dev/dri")]
    NoDrmNode,
    #[error("Could not open drm node {0}")]
    OpenDrmNode(String, #[source] OsError),
    #[error("Could not open /dev/null")]
    OpenDevNull(#[source] OsError),
    #[error("Could not create Drm object")]
    CreateDrm(#[source] DrmError),
    #[error("Could not create an allocator")]
    CreateAllocator(#[source] AllocatorError),
    #[error("Creating dmabuf framebuffers has been disabled")]
    DmabufFbDisabled,
    #[error("Rendering has been disabled")]
    RenderDisabled,
    #[error("The deferred upload failed")]
    DeferredUploadFailed,
    #[error("Could not create a sync file")]
    CreateSyncFile(#[source] SyncobjError),
}

impl From<TestGfxError> for GfxError {
    fn from(value: TestGfxError) -> Self {
        Self(Box::new(value))
    }
}

pub struct TestGfxCtx {
    formats: Rc<BHashMap<u32, GfxFormat>>,
    udmabuf: Rc<Allocator>,
    drm: Option<Drm>,
    syncobj_ctx: Option<Rc<SyncobjCtx>>,
    render_node: Option<Rc<CString>>,
    supports_invalid_modifier: bool,
    pub fail_dmabuf_fb: Cell<bool>,
    pub fail_render: Rc<Cell<bool>>,
    supports_alpha_modes: bool,
    fast_ram_access: bool,
    deferred_shm_uploads: Option<Rc<TestDeferredShmUploads>>,
    render_sync: Option<Rc<TestRenderSync>>,
}

struct TestRenderSync {
    ctx: Rc<SyncobjCtx>,
    user: BufferResvUser,
}

#[derive(Default)]
pub struct TestDeferredShmUploads {
    next_id: Cell<u64>,
    pending: RefCell<Vec<(u64, Rc<dyn AsyncShmGfxTextureCallback>)>>,
}

impl TestDeferredShmUploads {
    pub fn num_pending(&self) -> usize {
        self.pending.borrow().len()
    }

    pub fn complete(&self, mut res: impl FnMut() -> Result<(), GfxError>) -> usize {
        let pending = mem::take(&mut *self.pending.borrow_mut());
        let n = pending.len();
        for (_, callback) in pending {
            callback.completed(res());
        }
        n
    }

    pub fn fail(&self) -> usize {
        self.complete(|| Err(TestGfxError::DeferredUploadFailed.into()))
    }

    fn defer(self: &Rc<Self>, callback: Rc<dyn AsyncShmGfxTextureCallback>) -> PendingShmTransfer {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        self.pending.borrow_mut().push((id, callback));
        PendingShmTransfer::new(self.clone(), id)
    }
}

impl AsyncShmGfxTextureTransferCancellable for TestDeferredShmUploads {
    fn cancel(&self, id: u64) {
        self.pending.borrow_mut().retain(|(i, _)| *i != id);
    }
}

impl TestGfxCtx {
    pub fn new(
        udmabuf: &Rc<Udmabuf>,
        drm_device_id: Option<DrmDeviceId>,
        options: &TestrunSetupOptions,
    ) -> Result<Rc<Self>, GfxError> {
        let mut drm = None;
        if let Some(id) = drm_device_id {
            let file = uapi::open("/dev/null", c::O_RDONLY | c::O_CLOEXEC, 0)
                .map_os_err(TestGfxError::OpenDevNull)?;
            drm = Some(Drm::open_existing(id, Rc::new(file)).map_err(TestGfxError::CreateDrm)?);
        }
        let mut modifiers = FHashSet::default();
        modifiers.insert(LINEAR_MODIFIER);
        let mut formats = BHashMap::default();
        for f in [XRGB8888, ARGB8888] {
            let mut write_modifiers = modifiers.clone();
            if f == XRGB8888 {
                if options.no_xrgb8888 {
                    continue;
                }
                if let Some(mods) = options.xrgb8888_write_modifiers {
                    write_modifiers = mods.iter().copied().collect();
                }
            }
            formats.insert(
                f.drm,
                GfxFormat {
                    format: f,
                    read_modifiers: modifiers.clone(),
                    write_modifiers,
                    supports_shm: true,
                },
            );
        }
        let syncobj_ctx = options.need_syncobj.then(create_syncobj_ctx).flatten();
        let render_sync = match (&syncobj_ctx, options.render_sync_files) {
            (Some(ctx), true) => Some(Rc::new(TestRenderSync {
                ctx: ctx.clone(),
                user: Default::default(),
            })),
            _ => None,
        };
        Ok(Rc::new(Self {
            formats: Rc::new(formats),
            udmabuf: Allocator::new(None, &udmabuf.fd)
                .map(Rc::new)
                .map_err(TestGfxError::CreateAllocator)?,
            drm,
            syncobj_ctx,
            render_node: options.render_node.map(|n| Rc::new(n.to_owned())),
            supports_invalid_modifier: options.supports_invalid_modifier,
            fail_dmabuf_fb: Cell::new(false),
            fail_render: Default::default(),
            supports_alpha_modes: options.supports_alpha_modes,
            fast_ram_access: !options.slow_ram_access,
            deferred_shm_uploads: options
                .defer_shm_uploads
                .then(|| Rc::new(TestDeferredShmUploads::default())),
            render_sync,
        }))
    }

    pub fn deferred_shm_uploads(&self) -> Option<Rc<TestDeferredShmUploads>> {
        self.deferred_shm_uploads.clone()
    }

    fn create_img(&self, buf: &Rc<DmaBuf>) -> Result<Rc<TestGfxImage>, TestGfxError> {
        let plane = &buf.planes[0];
        let size = buf.height as usize * plane.stride as usize;
        let map = mmap(
            size,
            c::PROT_READ | c::PROT_WRITE,
            c::MAP_SHARED,
            plane.fd.raw(),
            0,
        )
        .unwrap();
        Ok(Rc::new(TestGfxImage::DmaBuf(TestDmaBufGfxImage {
            buf: buf.clone(),
            stride: plane.stride as i32,
            map,
        })))
    }
}

fn create_syncobj_ctx() -> Option<Rc<SyncobjCtx>> {
    match open_drm_node() {
        Ok(fd) => Some(Rc::new(SyncobjCtx::new(&fd))),
        Err(e) => {
            log::warn!("Could not create a syncobj context: {}", ErrorFmt(e));
            None
        }
    }
}

fn open_drm_node() -> Result<Rc<OwnedFd>, TestGfxError> {
    let dri = std::fs::read_dir("/dev/dri").map_err(TestGfxError::ReadDri)?;
    let mut files = vec![];
    for f in dri {
        let f = f.map_err(TestGfxError::ReadDri)?;
        files.push(f.path());
    }
    let node = 'node: {
        for f in &files {
            if let Some(file) = f.file_name()
                && file.as_bytes().starts_with_str("renderD")
            {
                break 'node f;
            }
        }
        for f in &files {
            if let Some(file) = f.file_name()
                && file.as_bytes().starts_with_str("card")
            {
                break 'node f;
            }
        }
        return Err(TestGfxError::NoDrmNode);
    };
    uapi::open(node.as_path(), c::O_RDWR | c::O_CLOEXEC, 0)
        .map(Rc::new)
        .map_os_err(|e| {
            TestGfxError::OpenDrmNode(node.as_os_str().as_bytes().as_bstr().to_string(), e)
        })
}

impl Debug for TestGfxCtx {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestGfxCtx").finish_non_exhaustive()
    }
}

impl GfxContext for TestGfxCtx {
    fn reset_status(&self) -> Option<ResetStatus> {
        None
    }

    fn render_node(&self) -> Option<Rc<CString>> {
        self.render_node.clone()
    }

    fn formats(&self) -> &Rc<BHashMap<u32, GfxFormat>> {
        &self.formats
    }

    fn fast_ram_access(&self) -> bool {
        self.fast_ram_access
    }

    fn dmabuf_fb(self: Rc<Self>, buf: &Rc<DmaBuf>) -> Result<Rc<dyn GfxFramebuffer>, GfxError> {
        if self.fail_dmabuf_fb.get() {
            return Err(TestGfxError::DmabufFbDisabled.into());
        }
        Ok(Rc::new(TestGfxFb {
            staging: RefCell::new(vec![Color::TRANSPARENT; (buf.width * buf.height) as usize]),
            img: self.create_img(buf)?,
            fail_render: self.fail_render.clone(),
            render_sync: self.render_sync.clone(),
        }))
    }

    fn dmabuf_tex(self: Rc<Self>, buf: &Rc<DmaBuf>) -> Result<Rc<dyn GfxTexture>, GfxError> {
        self.create_img(buf).map(|w| w as _).map_err(|e| e.into())
    }

    fn shmem_texture(
        self: Rc<Self>,
        _old: Option<Rc<dyn ShmGfxTexture>>,
        data: &[Cell<u8>],
        format: &'static Format,
        width: i32,
        height: i32,
        stride: i32,
        _damage: Option<&[Rect]>,
    ) -> Result<Rc<dyn ShmGfxTexture>, GfxError> {
        assert!(stride >= width * 4);
        let size = (stride * height) as usize;
        assert!(data.len() >= size);
        let mut buf = vec![0; size];
        unsafe {
            ptr::copy_nonoverlapping(data.as_ptr() as _, buf.as_mut_ptr(), size);
        }
        Ok(Rc::new(TestGfxImage::Shm(TestShmGfxImage {
            data: RefCell::new(buf),
            width,
            height,
            stride,
            format,
            deferred_uploads: None,
        })))
    }

    fn async_shmem_texture(
        self: Rc<Self>,
        format: &'static Format,
        width: i32,
        height: i32,
        stride: i32,
        _cpu_worker: &Rc<CpuWorker>,
    ) -> Result<Rc<dyn AsyncShmGfxTexture>, GfxError> {
        assert!(stride >= width * 4);
        let size = (stride * height) as usize;
        Ok(Rc::new(TestGfxImage::Shm(TestShmGfxImage {
            data: RefCell::new(vec![0; size]),
            width,
            height,
            stride,
            format,
            deferred_uploads: self.deferred_shm_uploads.clone(),
        })))
    }

    fn drm(&self) -> Option<&Drm> {
        self.drm.as_ref()
    }

    fn allocator(&self) -> Rc<Allocator> {
        self.udmabuf.clone()
    }

    fn gfx_api(&self) -> GfxApi {
        GfxApi::OpenGl
    }

    fn create_internal_fb(
        self: Rc<Self>,
        _cpu_worker: &Rc<CpuWorker>,
        width: i32,
        height: i32,
        stride: i32,
        format: &'static Format,
    ) -> Result<Rc<dyn GfxInternalFramebuffer>, GfxError> {
        assert!(stride >= width * 4);
        Ok(Rc::new(TestGfxFb {
            img: Rc::new(TestGfxImage::Shm(TestShmGfxImage {
                data: RefCell::new(vec![0; (stride * height) as usize]),
                width,
                height,
                stride,
                format,
                deferred_uploads: None,
            })),
            staging: RefCell::new(vec![Color::TRANSPARENT; (width * height) as usize]),
            fail_render: self.fail_render.clone(),
            render_sync: self.render_sync.clone(),
        }))
    }

    fn create_read_write_img(
        self: Rc<Self>,
        _dma_buf_ids: &DmaBufIds,
        width: i32,
        height: i32,
        format: &'static Format,
    ) -> Result<(Rc<dyn GfxFramebuffer>, Rc<dyn GfxTexture>), GfxError> {
        let stride = width * format.bpp as i32;
        let img = Rc::new(TestGfxImage::Shm(TestShmGfxImage {
            data: RefCell::new(vec![0; (stride * height) as usize]),
            width,
            height,
            stride,
            format,
            deferred_uploads: None,
        }));
        let fb = Rc::new(TestGfxFb {
            img: img.clone(),
            staging: RefCell::new(vec![Color::TRANSPARENT; (width * height) as usize]),
            fail_render: self.fail_render.clone(),
            render_sync: self.render_sync.clone(),
        });
        Ok((fb, img))
    }

    fn syncobj_ctx(&self) -> Option<&Rc<SyncobjCtx>> {
        self.syncobj_ctx.as_ref()
    }

    fn acquire_blend_buffer(
        &self,
        _width: i32,
        _height: i32,
    ) -> Result<Rc<dyn GfxBlendBuffer>, GfxError> {
        Err(GfxError(Box::new(TestGfxError::NoBlendBuffer)))
    }

    fn supports_invalid_modifier(&self) -> bool {
        self.supports_invalid_modifier
    }

    fn supports_alpha_modes(&self) -> bool {
        self.supports_alpha_modes
    }
}

enum TestGfxImage {
    Shm(TestShmGfxImage),
    DmaBuf(TestDmaBufGfxImage),
}

struct TestGfxFb {
    img: Rc<TestGfxImage>,
    staging: RefCell<Vec<Color>>,
    fail_render: Rc<Cell<bool>>,
    render_sync: Option<Rc<TestRenderSync>>,
}

struct TestShmGfxImage {
    data: RefCell<Vec<u8>>,
    width: i32,
    height: i32,
    stride: i32,
    format: &'static Format,
    deferred_uploads: Option<Rc<TestDeferredShmUploads>>,
}

struct TestDmaBufGfxImage {
    buf: Rc<DmaBuf>,
    stride: i32,
    map: Mmapped,
}

impl TestGfxImage {
    fn read_pixels(&self, shm: &[Cell<u8>]) -> Result<(), GfxError> {
        let copy = |height: i32, stride: i32, src: *const u8, dst: *mut u8| unsafe {
            let size = (height * stride) as usize;
            assert!(shm.len() >= size);
            ptr::copy_nonoverlapping(src, dst, size);
        };
        match self {
            TestGfxImage::Shm(s) => {
                copy(
                    s.height,
                    s.stride,
                    s.data.borrow().as_ptr(),
                    shm.as_ptr() as _,
                );
            }
            TestGfxImage::DmaBuf(d) => {
                copy(d.buf.height, d.stride, d.map.ptr.cast(), shm.as_ptr() as _);
            }
        }
        Ok(())
    }
}

impl Debug for TestGfxImage {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestGfxTexture").finish_non_exhaustive()
    }
}

impl Debug for TestGfxFb {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestGfxFb").finish_non_exhaustive()
    }
}

impl GfxTexture for TestGfxImage {
    fn size(&self) -> (i32, i32) {
        match self {
            TestGfxImage::Shm(v) => (v.width, v.height),
            TestGfxImage::DmaBuf(v) => (v.buf.width, v.buf.height),
        }
    }

    fn dmabuf(&self) -> Option<&Rc<DmaBuf>> {
        match self {
            TestGfxImage::Shm(_) => None,
            TestGfxImage::DmaBuf(v) => Some(&v.buf),
        }
    }

    fn format(&self) -> &'static Format {
        &ARGB8888
    }
}

impl ShmGfxTexture for TestGfxImage {}

impl AsyncShmGfxTexture for TestGfxImage {
    fn staging_size(&self) -> usize {
        match self {
            TestGfxImage::Shm(shm) => shm.data.borrow().len(),
            TestGfxImage::DmaBuf(_) => 0,
        }
    }

    fn async_upload(
        self: Rc<Self>,
        _staging: &Rc<dyn GfxStagingBuffer>,
        callback: Rc<dyn AsyncShmGfxTextureCallback>,
        mem: Rc<dyn ShmMemory>,
        _damage: Region,
    ) -> Result<Option<PendingShmTransfer>, GfxError> {
        let mut res = Ok(());
        mem.access(&mut |d| {
            res = self.clone().sync_upload(d, Region::default());
        })
        .map_err(TestGfxError::AccessFailed)?;
        res?;
        if let TestGfxImage::Shm(shm) = &*self
            && let Some(deferred) = &shm.deferred_uploads
        {
            return Ok(Some(deferred.defer(callback)));
        }
        Ok(None)
    }

    fn sync_upload(self: Rc<Self>, mem: &[Cell<u8>], _damage: Region) -> Result<(), GfxError> {
        let TestGfxImage::Shm(shm) = &*self else {
            unreachable!();
        };
        let data = &mut *shm.data.borrow_mut();
        assert!(mem.len() >= data.len());
        unsafe {
            ptr::copy_nonoverlapping(mem.as_ptr() as _, data.as_mut_ptr(), data.len());
        }
        Ok(())
    }

    fn compatible_with(
        &self,
        format: &'static Format,
        width: i32,
        height: i32,
        stride: i32,
    ) -> bool {
        let TestGfxImage::Shm(shm) = &self else {
            unreachable!();
        };
        shm.format == format && shm.width == width && shm.height == height && shm.stride == stride
    }
}

impl GfxFramebuffer for TestGfxFb {
    fn physical_size(&self) -> (i32, i32) {
        match &*self.img {
            TestGfxImage::Shm(v) => (v.width, v.height),
            TestGfxImage::DmaBuf(v) => (v.buf.width, v.buf.height),
        }
    }

    fn render_with_region_impl(
        self: Rc<Self>,
        _acquire_sync: AcquireSync,
        _release_sync: ReleaseSync,
        _cd: &Rc<ColorDescription>,
        ops: &[GfxApiOp],
        clear: Option<&Color>,
        _clear_cd: &Rc<LinearColorDescription>,
        _region: &Region,
        _blend_buffer: Option<&Rc<dyn GfxBlendBuffer>>,
        _blend_cd: &Rc<ColorDescription>,
        _sync: &[FdSync],
    ) -> Result<Option<FdSync>, GfxError> {
        if self.fail_render.get() {
            return Err(TestGfxError::RenderDisabled.into());
        }
        let fb_points_unclamped = |width: i32, height: i32, rect: &FramebufferRect| {
            let points = rect.to_points();
            let x1 = points[1][0];
            let y1 = points[1][1];
            let x2 = points[2][0];
            let y2 = points[2][1];
            let x1 = ((x1 + 1.0) * width as f32 / 2.0).round() as i32;
            let x2 = ((x2 + 1.0) * width as f32 / 2.0).round() as i32;
            let y1 = ((y1 + 1.0) * height as f32 / 2.0).round() as i32;
            let y2 = ((y2 + 1.0) * height as f32 / 2.0).round() as i32;
            (x1, y1, x2, y2)
        };
        let fb_points = |width: i32, height: i32, rect: &FramebufferRect| {
            let (x1, y1, x2, y2) = fb_points_unclamped(width, height, rect);
            (
                x1.max(0).min(width),
                y1.max(0).min(height),
                x2.max(0).min(width),
                y2.max(0).min(height),
            )
        };
        let apply = |data: *mut u8,
                     width: i32,
                     height: i32,
                     stride: i32,
                     format: &Format|
         -> Result<(), GfxError> {
            let copy_to_staging = |staging: &mut [Color]| match clear {
                Some(clear) => {
                    staging.fill(*clear);
                }
                None => unsafe {
                    let mut data = data;
                    for y in 0..height {
                        for x in 0..width {
                            let [b, g, r, mut a] =
                                data.add((x * 4) as usize).cast::<[u8; 4]>().read();
                            if !format.has_alpha {
                                a = 255;
                            }
                            staging[(y * width + x) as usize] =
                                Color::from_srgba_premultiplied(r, g, b, a);
                        }
                        data = data.add(stride as usize);
                    }
                },
            };
            let copy_from_staging = |staging: &mut [Color]| unsafe {
                let mut data = data;
                for y in 0..height {
                    for x in 0..width {
                        let [r, g, b, a] =
                            staging[(y * width + x) as usize].to_srgba_premultiplied();
                        data.add((x * 4) as usize)
                            .cast::<[u8; 4]>()
                            .write([b, g, r, a]);
                    }
                    data = data.add(stride as usize);
                }
            };
            let fill_rect = |f: &FillRect, staging: &mut [Color]| {
                let color = f.effective_color();
                let (x1, y1, x2, y2) = fb_points(width, height, &f.rect);
                for y in y1..y2 {
                    for x in x1..x2 {
                        let dst = &mut staging[(y * width + x) as usize];
                        *dst = dst.and_then(&color);
                    }
                }
            };
            let copy_texture = |c: &CopyTexture, staging: &mut [Color]| -> Result<(), GfxError> {
                let (fb_x1, fb_y1, fb_x2, fb_y2) = fb_points(width, height, &c.target);
                if fb_x1 >= fb_x2 || fb_y1 >= fb_y2 {
                    return Ok(());
                }
                let (ufb_x1, ufb_y1, ufb_x2, ufb_y2) =
                    fb_points_unclamped(width, height, &c.target);
                let mut copy = |t_data: *const u8,
                                t_width: i32,
                                t_height: i32,
                                t_stride: i32,
                                t_format: &Format| unsafe {
                    if t_width == 0 || t_height == 0 {
                        return;
                    }
                    let points = c.source.to_points();
                    let t_x1 = points[1][0];
                    let t_y1 = points[1][1];
                    let t_x2 = points[2][0];
                    let t_y2 = points[2][1];
                    let nearest =
                        |fb_i: i32, fb_lo: i32, fb_hi: i32, t_lo: f32, t_hi: f32, t_size: i32| {
                            ((((fb_i - fb_lo) as f32 / (fb_hi - fb_lo) as f32 * (t_hi - t_lo)
                                + t_lo)
                                * t_size as f32)
                                .round() as i32)
                                .max(0)
                                .min(t_size - 1)
                        };
                    for f_y in fb_y1..fb_y2 {
                        let t_y = nearest(f_y, ufb_y1, ufb_y2, t_y1, t_y2, t_height);
                        for f_x in fb_x1..fb_x2 {
                            let t_x = nearest(f_x, ufb_x1, ufb_x2, t_x1, t_x2, t_width);
                            let [b, g, r, mut a] = t_data
                                .add((t_y * t_stride + t_x * 4) as usize)
                                .cast::<[u8; 4]>()
                                .read();
                            if !t_format.has_alpha {
                                a = 255;
                            }
                            let mut color = Color::from_srgba_premultiplied(r, g, b, a);
                            if let Some(alpha) = c.alpha {
                                color = color * alpha;
                            }
                            let dst = &mut staging[(f_y * width + f_x) as usize];
                            *dst = dst.and_then(&color);
                        }
                    }
                };
                match c.tex.as_native() {
                    TestGfxImage::Shm(s) => copy(
                        s.data.borrow().as_ptr(),
                        s.width,
                        s.height,
                        s.stride,
                        s.format,
                    ),
                    TestGfxImage::DmaBuf(d) => {
                        copy(
                            d.map.ptr.cast(),
                            d.buf.width,
                            d.buf.height,
                            d.stride,
                            d.buf.format,
                        );
                    }
                }
                Ok(())
            };
            let staging = &mut *self.staging.borrow_mut();
            copy_to_staging(staging);
            for op in ops {
                match op {
                    GfxApiOp::Sync => {}
                    GfxApiOp::FillRect(f) => fill_rect(&f, staging),
                    GfxApiOp::CopyTexture(c) => copy_texture(&c, staging)?,
                }
            }
            copy_from_staging(staging);
            Ok(())
        };
        match &*self.img {
            TestGfxImage::Shm(s) => apply(
                s.data.borrow_mut().as_mut_ptr(),
                s.width,
                s.height,
                s.stride,
                s.format,
            )?,
            TestGfxImage::DmaBuf(d) => {
                apply(
                    d.map.ptr.cast_mut().cast(),
                    d.buf.width,
                    d.buf.height,
                    d.stride,
                    d.buf.format,
                )?;
            }
        }
        let Some(render_sync) = &self.render_sync else {
            return Ok(None);
        };
        let file = render_sync
            .ctx
            .create_signaled_sync_file()
            .map_err(TestGfxError::CreateSyncFile)?;
        let sync = FdSync::SyncFile(file);
        for op in ops {
            if let GfxApiOp::CopyTexture(ct) = op
                && ct.release_sync != ReleaseSync::None
                && let Some(resv) = &ct.buffer_resv
            {
                resv.set_sync(render_sync.user, &sync);
            }
        }
        Ok(Some(sync))
    }

    fn format(&self) -> &'static Format {
        &ARGB8888
    }
}

impl GfxInternalFramebuffer for TestGfxFb {
    fn stride(&self) -> i32 {
        let TestGfxImage::Shm(shm) = &*self.img else {
            unreachable!();
        };
        shm.stride
    }

    fn staging_size(&self) -> usize {
        0
    }

    fn download(
        self: Rc<Self>,
        _staging: &Rc<dyn GfxStagingBuffer>,
        _callback: Rc<dyn AsyncShmGfxTextureCallback>,
        mem: Rc<dyn ShmMemory>,
        _damage: Region,
    ) -> Result<Option<PendingShmTransfer>, GfxError> {
        let mut res = Ok(());
        mem.access(&mut |mem| res = self.img.deref().read_pixels(mem))
            .map_err(TestGfxError::AccessFailed)?;
        res.map(|_| None)
    }
}

impl dyn GfxTexture {
    fn as_native(&self) -> &TestGfxImage {
        (self as &dyn Any)
            .downcast_ref()
            .expect("Non-test texture passed into vulkan")
    }
}
