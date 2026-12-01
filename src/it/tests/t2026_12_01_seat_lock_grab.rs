use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_layer_surface::ANCHOR_LEFT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_TOP;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::testrun::TestRun;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use jay_config::keyboard::syms::SYM_a;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KI_EXCLUSIVE: u32 = 1;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    run.cfg.add_shortcut(seat.id(), SYM_a)?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;

    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, TOP, "grab");
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT);
    ls.set_size(50, 20);
    ls.set_keyboard_interactivity(KI_EXCLUSIVE);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    surface.map(50, 20).await?;
    client.sync().await;
    tassert_eq!(seat.get_keyboard_node().node_id(), surface.server.node_id());
    seat.focus_node(win.surface.server.clone() as Rc<dyn Node>);
    client.sync().await;
    tassert_eq!(seat.get_keyboard_node().node_id(), surface.server.node_id());
    seat.grab(surface.server.clone());
    client.sync().await;
    ls.set_keyboard_interactivity(0);
    surface.commit();
    client.sync().await;

    let locker = run.create_client()?;
    let output: WlOutputId = locker.bind_global(ds.output.global.name, WlOutput, 4);
    let lock = locker.lock_session();
    locker.sync().await;
    tassert!(run.state.lock.locked[LiveTL].get());
    let lsurface = locker.create_surface_ext().await?;
    let lsurf = lock.get_lock_surface(&lsurface, output);
    let configures = lsurf.configure.expect()?;
    locker.sync().await;
    let configure = configures.last()?;
    lsurf.ack_configure(configure.serial);
    let rect = ds.output.node_state[LiveTL].pos.get();
    lsurface.map(rect.width(), rect.height()).await?;
    seat.focus_node(lsurface.server.clone() as Rc<dyn Node>);
    locker.sync().await;
    seat.focus_layer_above();
    seat.focus_layer_below();
    locker.sync().await;

    run.cfg.invoked_shortcuts.clear();
    ds.kb.press(KEY_A);
    locker.sync().await;
    tassert!(run.cfg.invoked_shortcuts.is_empty());
    run.state.config_locked_shortcuts.set(true);
    ds.kb.press(KEY_A);
    locker.sync().await;
    tassert!(
        run.cfg
            .invoked_shortcuts
            .contains(&(seat.id(), SYM_a.into()))
    );
    run.state.config_locked_shortcuts.set(false);

    lock.unlock_and_destroy();
    locker.sync().await;
    tassert!(!run.state.lock.locked[LiveTL].get());

    Ok(())
}
