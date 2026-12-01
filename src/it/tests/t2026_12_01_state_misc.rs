use crate::backend::HardwareCursorUpdate;
use crate::client::NUM_CACHED_SERIAL_RANGES;
use crate::gfx_api::FdSync;
use crate::gfx_api::GfxFramebuffer;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use jay_config::xwayland::XScalingMode;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct RecordingCursorUpdate {
    enabled: Option<bool>,
}

impl HardwareCursorUpdate for RecordingCursorUpdate {
    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = Some(enabled);
    }

    fn get_buffer(&self) -> Rc<dyn GfxFramebuffer> {
        unimplemented!()
    }

    fn set_position(&mut self, x: i32, y: i32) {
        let _ = (x, y);
    }

    fn swap_buffer(&mut self, sync: Option<FdSync>) {
        let _ = sync;
    }

    fn size(&self) -> (i32, i32) {
        (64, 64)
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let state = &run.state;

    let client = run.create_client()?;
    for _ in 0..NUM_CACHED_SERIAL_RANGES + 5 {
        state.next_serial(Some(&**client));
        state.next_serial(None);
    }
    tassert_eq!(client.serials.borrow().len(), NUM_CACHED_SERIAL_RANGES);
    let last = state.next_serial(Some(&**client));
    {
        let serials = client.serials.borrow();
        tassert_eq!(
            serials.front().map(|s| s.lo),
            Some(last - 2 * (NUM_CACHED_SERIAL_RANGES as u64 - 1))
        );
        tassert_eq!(serials.back().map(|s| (s.lo, s.hi)), Some((last, last)));
    }

    let last_tree = state.next_tree_serial().raw();
    tassert_eq!(state.map_tree_serial32(last_tree as u32).raw(), last_tree);
    tassert_eq!(state.map_tree_serial32(u32::MAX).raw(), 0);
    tassert_eq!(
        state.validate_tree_serial(last_tree).map(|s| s.raw()),
        Some(last_tree)
    );
    tassert!(state.validate_tree_serial(u64::MAX).is_none());

    client.send_jay_compositor_seat_events();
    client.sync().await;
    tassert_eq!(state.testers.borrow().len(), 1);
    ds.mouse.scroll(1);
    client.sync().await;

    let xclient = run.create_xwayland_client()?;
    let _xoutput: WlOutputId = xclient.bind_global(ds.output.global.name, WlOutput, 4);
    xclient.create_surface().await?;
    xclient.sync().await;
    tassert!(xclient.is_xwayland);
    tassert_eq!(xclient.wire_scale.get(), None);
    run.cfg.set_x_scaling_mode(XScalingMode::DOWNSCALED)?;
    tassert_eq!(xclient.wire_scale.get(), Some(1));
    tassert_eq!(client.wire_scale.get(), None);
    run.cfg.set_x_scaling_mode(XScalingMode::DEFAULT)?;
    tassert_eq!(xclient.wire_scale.get(), None);
    run.cfg.set_x_scaling_mode(XScalingMode::DOWNSCALED)?;
    run.cfg.set_scale(&ds.output, 2.0)?;
    xclient.sync().await;
    tassert_eq!(xclient.wire_scale.get(), Some(2));
    state.update_xwayland_wire_scale();
    tassert_eq!(xclient.wire_scale.get(), Some(2));
    run.cfg.set_x_scaling_mode(XScalingMode::DEFAULT)?;

    let unknown_connector = state.connector_ids.next();
    state.vblank(unknown_connector);
    state.latch(unknown_connector);
    state.latch_tearing(unknown_connector);
    state.update_prime_scanout_modifiers_id(unknown_connector);
    tassert!(
        state
            .render_ctx_prime_modifiers
            .get(&Some(unknown_connector))
            .is_none()
    );

    tassert!(state.root_visible());
    state.set_backend_idle(false);
    tassert!(state.root_visible());
    state.input_occurred();
    state.input_occurred();
    tassert!(state.idle.input.get());

    let mut update = RecordingCursorUpdate::default();
    state.idle.grace_period_start.set(Some(state.now_nsec()));
    state.present_hardware_cursor(&ds.output, &mut update);
    state.idle.grace_period_start.set(None);
    tassert_eq!(update.enabled, Some(false));
    run.cfg.set_use_hardware_cursor(ds.seat.id(), false)?;
    let mut update = RecordingCursorUpdate::default();
    state.present_hardware_cursor(&ds.output, &mut update);
    tassert_eq!(update.enabled, Some(false));
    run.cfg.set_use_hardware_cursor(ds.seat.id(), true)?;

    let reexec = client.send_jay_compositor_reexec();
    client.send_jay_reexec_arg(reexec, "--version");
    client.send_jay_reexec_exec(reexec, "/nonexistent/jay-it-state-reexec");
    client.sync().await;

    Ok(())
}
