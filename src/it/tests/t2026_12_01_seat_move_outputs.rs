use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::input::JcWarpTarget;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);
    let focus = || seat.get_keyboard_node();
    let second = run.create_second_output().await?;
    second.ensure_workspace();

    let client = run.create_client()?;
    run.cfg.show_workspace(seat.id(), "1")?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let ws1 = ds.output.workspace();
    tassert_eq!(focus().node_id(), w2.surface.server.node_id());

    seat.move_focus(Direction::Left);
    client.sync().await;
    tassert_eq!(focus().node_id(), w1.surface.server.node_id());

    seat.focus_parent();
    client.sync().await;
    let c = w1.tl.container_parent()?;
    tassert_eq!(focus().node_id(), c.node_id());
    seat.move_focus(Direction::Down);
    client.sync().await;
    tassert_eq!(focus().node_id(), w1.surface.server.node_id());

    run.cfg.show_workspace(seat.id(), "empty")?;
    client.sync().await;
    let empty = ds.output.workspace();
    tassert_eq!(
        focus().node_id(),
        empty.as_ref().map(|w| w.node_id()).unwrap()
    );
    tassert!(focus().node_into_workspace().is_some());
    run.cfg
        .warp_mouse_to_focus_target(seat.id(), JcWarpTarget::Window)?;
    client.sync().await;
    tassert_eq!(
        seat.pointer_cursor().position_int(),
        focus().node_absolute_position(LiveTL).center()
    );

    seat.set_mouse_follows_focus(true);
    seat.move_focus(Direction::Right);
    client.sync().await;
    tassert_eq!(focus().node_output().map(|o| o.id), Some(second.id));
    tassert!(second.node_absolute_position(LiveTL).contains(
        seat.pointer_cursor().position_int().0,
        seat.pointer_cursor().position_int().1
    ));
    seat.set_mouse_follows_focus(false);
    seat.move_focus(Direction::Up);
    client.sync().await;
    tassert_eq!(focus().node_output().map(|o| o.id), Some(second.id));

    run.cfg.show_workspace(seat.id(), "empty")?;
    client.sync().await;
    let Some(empty) = empty else {
        bail!("no empty workspace");
    };
    seat.focus_node(empty.clone());
    client.sync().await;
    seat.move_focused(Direction::Right);
    client.sync().await;
    tassert_eq!(empty.node_state[LiveTL].output.get().id, second.id);
    seat.move_focused(Direction::Up);
    client.sync().await;
    tassert_eq!(empty.node_state[LiveTL].output.get().id, second.id);

    run.cfg.show_workspace(seat.id(), "1")?;
    client.sync().await;
    tassert_eq!(ds.output.workspace().map(|w| w.id), ws1.map(|w| w.id));
    seat.focus_toplevel(w2.tl.server.clone());
    seat.set_fullscreen(true);
    client.sync().await;
    tassert!(w2.tl.server.tl_data().is_fullscreen[LiveTL].get());
    seat.move_focus(Direction::Right);
    client.sync().await;
    tassert_eq!(focus().node_output().map(|o| o.id), Some(second.id));
    seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    seat.set_mouse_follows_focus(true);
    seat.move_focused(Direction::Right);
    client.sync().await;
    seat.set_mouse_follows_focus(false);
    let ws = w2.tl.server.tl_data().workspace[LiveTL].get();
    tassert_eq!(
        ws.map(|w| w.node_state[LiveTL].output.get().id),
        Some(second.id)
    );
    tassert!(w2.tl.server.tl_data().is_fullscreen[LiveTL].get());

    seat.set_fullscreen(false);
    client.sync().await;
    w2.set_floating(true);
    seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    let fpos = w2.tl.server.node_absolute_position(LiveTL);
    seat.move_focus(Direction::Left);
    seat.move_focused(Direction::Left);
    client.sync().await;
    tassert_eq!(w2.tl.server.node_absolute_position(LiveTL), fpos);
    tassert_eq!(focus().node_id(), w2.surface.server.node_id());
    seat.focus_toplevel(w1.tl.server.clone());
    client.sync().await;
    seat.set_mouse_follows_focus(true);
    seat.move_focused(Direction::Right);
    client.sync().await;
    seat.set_mouse_follows_focus(false);

    Ok(())
}
