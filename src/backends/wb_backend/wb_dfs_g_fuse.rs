/*
dir backend {
    @inherit dfs_backend,
    render_device: reg,
    drm_dev: reg,
    running: reg,
    num_outputs: reg,
    num_seats: reg,
    outputs: view (key = 0),
    seats: view (key = 0),
}
 */
use crate::backends::wb_backend::WaylandBackend;
use crate::backends::wb_backend::WaylandOutput;
use crate::backends::wb_backend::WaylandSeat;
use crate::backends::wb_backend::wb_dfs_g_fuse::generated::backend;
use crate::backends::wb_backend::wb_input::wb_input_dfs_g_fuse::seat;
use crate::backends::wb_backend::wb_output::wb_output_dfs_g_fuse::output;
use crate::globals::GlobalName;
use crate::utils::copyhashmap::CopyHashMap;
use crate::utils::fuse::fuse_globals::dfs_backend;
use crate::utils::fuse::fuse_inode::FuseInodeExt;
use crate::utils::fuse::fuse_inode::FuseInodeWithKey;
use crate::utils::fuse::fuse_views::CopyHashMapDir;
use crate::utils::fuse::fuse_views::CopyHashMapDirView;
use crate::utils::major_minor::major_minor;
use crate::utils::str_fmt::StrCtx;
use crate::utils::str_fmt::StrFmt;
use crate::utils::type_view::TypeViewExt1;
use crate::wire::WlSurfaceId;
use std::rc::Rc;
use std::str::FromStr;

impl WaylandBackend {
    pub(super) fn debugfs(self: Rc<Self>) -> Option<FuseInodeWithKey> {
        Some(self.tv_wrap_rc::<backend::View>().without_key())
    }
}

impl dfs_backend::Dir for WaylandBackend {
    fn read_backend_name(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        "wayland".str_fmt(buf, ctx);
    }
}

impl backend::Dir for WaylandBackend {
    type ViewOutputs = CopyHashMapDir<Outputs>;
    type ViewSeats = CopyHashMapDir<Seats>;

    fn read_render_device(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        let dev = self.dev.get();
        dev.map(|d| d.drm.id().raw()).str_fmt(buf, ctx);
    }

    fn read_drm_dev(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        let dev = self.dev.get();
        dev.map(|d| major_minor(d.drm.dev())).str_fmt(buf, ctx);
    }

    fn read_running(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.running.get().str_fmt(buf, ctx);
    }

    fn read_num_outputs(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.outputs.len().str_fmt(buf, ctx);
    }

    fn read_num_seats(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.seats.len().str_fmt(buf, ctx);
    }
}

struct Outputs;

impl CopyHashMapDirView<WaylandBackend> for Outputs {
    type Key = WlSurfaceId;
    type Value = WaylandOutput;
    type View = output::View;
    type StringBuf = itoa::Buffer;

    fn get(t: &WaylandBackend, _key: u64) -> &CopyHashMap<Self::Key, Rc<Self::Value>> {
        &t.outputs
    }

    fn format_key<'a>(buf: &'a mut Self::StringBuf, key: &Self::Key) -> &'a str {
        buf.format(key.raw())
    }

    fn parse_name(key: &str) -> Option<Self::Key> {
        u64::from_str(key).ok().map(WlSurfaceId::from_raw)
    }
}

struct Seats;

impl CopyHashMapDirView<WaylandBackend> for Seats {
    type Key = GlobalName;
    type Value = WaylandSeat;
    type View = seat::View;
    type StringBuf = itoa::Buffer;

    fn get(t: &WaylandBackend, _key: u64) -> &CopyHashMap<Self::Key, Rc<Self::Value>> {
        &t.seats
    }

    fn format_key<'a>(buf: &'a mut Self::StringBuf, key: &Self::Key) -> &'a str {
        buf.format(key.raw())
    }

    fn parse_name(key: &str) -> Option<Self::Key> {
        u32::from_str(key).ok().map(GlobalName::from_raw)
    }
}

// FUSE GENERATED START
include!(concat!(
    env!("OUT_DIR"),
    "/fuse/m_c141fd67c6a16ea436fd9860fe545a52450d53466ca63db63d9c2900dceed32c.rs",
));
// FUSE GENERATED STOP
