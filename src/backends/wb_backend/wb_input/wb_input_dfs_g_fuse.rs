/*
dir seat {
    kb_id: reg,
    mouse_id: reg,
    kb_name: reg,
    mouse_name: reg,
    global: reg,
    announced: reg,
    removed: reg,
    has_pointer: reg,
    has_keyboard: reg,
    num_kb_events: reg,
    num_mouse_events: reg,
    num_pressed_keys: reg,
}
 */
use crate::backends::wb_backend::WaylandSeat;
pub use crate::backends::wb_backend::wb_input::wb_input_dfs_g_fuse::generated::seat;
use crate::utils::str_fmt::StrCtx;
use crate::utils::str_fmt::StrFmt;

impl seat::Dir for WaylandSeat {
    fn read_kb_id(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.kb_id.raw().str_fmt(buf, ctx);
    }

    fn read_mouse_id(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.mouse_id.raw().str_fmt(buf, ctx);
    }

    fn read_kb_name(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.kb_name.get().unwrap_or_default().str_fmt(buf, ctx);
    }

    fn read_mouse_name(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.mouse_name.get().unwrap_or_default().str_fmt(buf, ctx);
    }

    fn read_global(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.global.raw().str_fmt(buf, ctx);
    }

    fn read_announced(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.announced.get().str_fmt(buf, ctx);
    }

    fn read_removed(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.removed.get().str_fmt(buf, ctx);
    }

    fn read_has_pointer(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.pointer.get().is_some().str_fmt(buf, ctx);
    }

    fn read_has_keyboard(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.keyboard.get().is_some().str_fmt(buf, ctx);
    }

    fn read_num_kb_events(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.kb_events.borrow().len().str_fmt(buf, ctx);
    }

    fn read_num_mouse_events(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.mouse_events.borrow().len().str_fmt(buf, ctx);
    }

    fn read_num_pressed_keys(&self, buf: &mut String, ctx: &StrCtx<'_>) {
        self.pressed_keys.borrow().len().str_fmt(buf, ctx);
    }
}

// FUSE GENERATED START
include!(concat!(
    env!("OUT_DIR"),
    "/fuse/m_dc720c93de2c6f7fe90c2328d3429b69213c0b5608ce05927b4c4c1d314f903c.rs",
));
// FUSE GENERATED STOP
