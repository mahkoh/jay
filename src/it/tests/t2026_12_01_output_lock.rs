use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::PF_HW_CLOCK;
use crate::tree::PF_LOCKED;
use crate::tree::PF_VSYNC;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::ext_session_lock_surface_v1;
use crate::wire::ext_session_lock_surface_v1::ExtSessionLockSurfaceV1EventHandler;
use crate::wire::ext_session_lock_v1;
use crate::wire::ext_session_lock_v1::ExtSessionLockV1EventHandler;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct Lock {
    locked: Cell<u32>,
}

synthetic_event_handler!(Lock);

impl ExtSessionLockV1EventHandler for Lock {
    type Error = TestErrorError;

    fn locked(&self, _ev: ext_session_lock_v1::Locked, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.locked.set(self.locked.get() + 1);
        Ok(())
    }

    fn finished(
        &self,
        _ev: ext_session_lock_v1::Finished,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[derive(Default)]
struct LockSurface {
    size: Cell<(u32, u32)>,
}

synthetic_event_handler!(LockSurface);

impl ExtSessionLockSurfaceV1EventHandler for LockSurface {
    type Error = TestErrorError;

    fn configure(
        &self,
        ev: ext_session_lock_surface_v1::Configure,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.size.set((ev.width, ev.height));
        Ok(())
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let client = run.create_client()?;
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);

    let lock_id = client.send_ext_session_lock_manager_v1_lock();
    let lock = Rc::new(Lock::default());
    client.set_synthetic_event_handler(lock_id, &lock);
    client.sync().await;
    tassert!(run.state.lock.locked[LiveTL].get());
    tassert_eq!(lock.locked.get(), 1);
    tassert!(output.node_state[LiveTL].lock_surface.is_none());
    run.cfg.show_workspace(ds.seat.id(), "while-locked")?;
    let Some(ws) = output.node_state[LiveTL].workspace.get() else {
        bail!("Output has no workspace");
    };
    tassert_eq!(&*ws.name, "while-locked");
    tassert!(!ws.node_visible(LiveTL));

    output.presented(0, 0, 0, 0, PF_HW_CLOCK | PF_VSYNC | PF_LOCKED, 0);
    client.sync().await;
    tassert_eq!(lock.locked.get(), 1);

    let surface = client.create_surface().await?;
    let ls_id = client.send_ext_session_lock_v1_get_lock_surface(lock_id, surface.id, wl_output);
    let ls = Rc::new(LockSurface::default());
    client.set_synthetic_event_handler(ls_id, &ls);
    client.sync().await;
    let Some(server_ls) = output.node_state[LiveTL].lock_surface.get() else {
        bail!("Output has no lock surface");
    };
    tassert_eq!(server_ls.surface.id, surface.id);
    tassert_eq!(ls.size.get(), (800, 600));

    run.cfg.set_scale(output, 2.0)?;
    client.sync().await;
    tassert_eq!(ls.size.get(), (400, 300));
    output.set_position(100, 50);
    client.sync().await;
    tassert_eq!(
        server_ls.surface.buffer_abs_pos[LiveTL].get().position(),
        (100, 50)
    );

    client.send_ext_session_lock_v1_unlock_and_destroy(lock_id);
    client.sync().await;
    tassert!(!run.state.lock.locked[LiveTL].get());

    Ok(())
}
