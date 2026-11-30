/*
dir output {
    id: reg,
    surface: reg,
    width: reg,
    height: reg,
    scale: reg,
    connected: reg,
    configured: reg,
    frame_pending: reg,
    present_scheduled: reg,
    num_images: reg,
    num_idle_images: reg,
    has_cb: reg,
    state_serial: reg,
    enabled: reg,
    active: reg,
    mode_width: reg,
    mode_height: reg,
    refresh_rate_millihz: reg,
    non_desktop_override: reg,
    vrr: reg,
    tearing: reg,
    format: reg,
}
 */
use crate::backends::wb_backend::WaylandOutput;
pub use crate::backends::wb_backend::wb_output::wb_output_dfs_g_fuse::generated::output;
use crate::utils::str_fmt::StrCtx;
use crate::utils::str_fmt::StrFmt;

impl output::Dir for WaylandOutput {
    fn read_id(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.id.raw().str_fmt(buf, ctx);
    }

    fn read_surface(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.surface.raw().str_fmt(buf, ctx);
    }

    fn read_width(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.width.get().str_fmt(buf, ctx);
    }

    fn read_height(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.height.get().str_fmt(buf, ctx);
    }

    fn read_scale(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.scale.get().to_f64().str_fmt(buf, ctx);
    }

    fn read_connected(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.connected.get().str_fmt(buf, ctx);
    }

    fn read_configured(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.configured.get().str_fmt(buf, ctx);
    }

    fn read_frame_pending(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.frame_pending.get().str_fmt(buf, ctx);
    }

    fn read_present_scheduled(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.present_scheduled.get().str_fmt(buf, ctx);
    }

    fn read_num_images(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.images.borrow().len().str_fmt(buf, ctx);
    }

    fn read_num_idle_images(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        let images = self.images.borrow();
        let idle = images.iter().filter(|i| i.idle.get()).count();
        idle.str_fmt(buf, ctx);
    }

    fn read_has_cb(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.cb.get().is_some().str_fmt(buf, ctx);
    }

    fn read_state_serial(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().serial.raw().str_fmt(buf, ctx);
    }

    fn read_enabled(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().enabled.str_fmt(buf, ctx);
    }

    fn read_active(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().active.str_fmt(buf, ctx);
    }

    fn read_mode_width(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().mode.width.str_fmt(buf, ctx);
    }

    fn read_mode_height(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().mode.height.str_fmt(buf, ctx);
    }

    fn read_refresh_rate_millihz(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state
            .borrow()
            .mode
            .refresh_rate_millihz
            .str_fmt(buf, ctx);
    }

    fn read_non_desktop_override(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().non_desktop_override.str_fmt(buf, ctx);
    }

    fn read_vrr(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().vrr.str_fmt(buf, ctx);
    }

    fn read_tearing(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().tearing.str_fmt(buf, ctx);
    }

    fn read_format(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.state.borrow().format.name.str_fmt(buf, ctx);
    }
}

// FUSE GENERATED START
include!(concat!(
    env!("OUT_DIR"),
    "/fuse/m_23441fd40967a19a20c2d2b2acceac527b9b19eae3ffe68a509d23696add0ec3.rs",
));
// FUSE GENERATED STOP
