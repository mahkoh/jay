use crate::globals::Global;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeId;
use crate::tree::TreeTimeline::LiveTL;
use kbvm::Keycode;
use std::rc::Rc;

testcase!();

const KEY_ESC: u32 = 1;
const KEY_1: u32 = 2;
const KEY_2: u32 = 3;
const KEY_3: u32 = 4;
const KEY_4: u32 = 5;
const KEY_5: u32 = 6;
const KEY_6: u32 = 7;

fn kc(key: u32) -> Keycode {
    Keycode::from_evdev(key)
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    let dir = seat.clone().debugfs(&run.state);
    let focus = || seat.get_keyboard_node().node_id();
    let num_marks = || dfs_read(&dir, &["num_marks"]);

    let client = run.create_client()?;
    run.cfg.show_workspace(seat.id(), "1")?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    let s1: NodeId = w1.surface.server.node_id();
    let s2: NodeId = w2.surface.server.node_id();
    tassert_eq!(focus(), s2);

    seat.create_mark(kc(KEY_1));
    seat.create_mark(kc(KEY_1));
    tassert_eq!(num_marks()?, "1\n");
    seat.jump_to_mark(kc(KEY_1));
    seat.jump_to_mark(kc(KEY_2));
    tassert_eq!(focus(), s2);

    seat.focus_toplevel(w1.tl.server.clone());
    client.sync().await;
    tassert_eq!(focus(), s1);
    seat.jump_to_mark(kc(KEY_1));
    client.sync().await;
    tassert_eq!(focus(), s2);

    seat.copy_mark(kc(KEY_1), kc(KEY_2));
    seat.copy_mark(kc(KEY_3), kc(KEY_4));
    tassert_eq!(num_marks()?, "2\n");
    seat.focus_toplevel(w1.tl.server.clone());
    client.sync().await;
    seat.jump_to_mark(kc(KEY_2));
    client.sync().await;
    tassert_eq!(focus(), s2);

    seat.focus_toplevel(w1.tl.server.clone());
    client.sync().await;
    seat.create_mark(kc(KEY_2));
    seat.jump_to_mark(kc(KEY_1));
    client.sync().await;
    tassert_eq!(focus(), s2);
    seat.jump_to_mark(kc(KEY_2));
    client.sync().await;
    tassert_eq!(focus(), s1);

    seat.create_mark_interactive();
    ds.kb.press(KEY_ESC);
    client.sync().await;
    tassert_eq!(num_marks()?, "2\n");
    seat.create_mark_interactive();
    ds.kb.press(KEY_3);
    client.sync().await;
    tassert_eq!(num_marks()?, "3\n");
    seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    tassert_eq!(focus(), s2);
    seat.jump_to_mark_interactive();
    ds.kb.press(KEY_3);
    client.sync().await;
    tassert_eq!(focus(), s1);

    run.cfg.show_workspace(seat.id(), "2")?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    let s3 = w3.surface.server.node_id();
    tassert_eq!(focus(), s3);
    seat.create_mark(kc(KEY_5));
    run.cfg.show_workspace(seat.id(), "1")?;
    client.sync().await;
    tassert!(!w3.surface.server.node_visible(LiveTL));
    seat.jump_to_mark(kc(KEY_5));
    client.sync().await;
    tassert_eq!(focus(), s3);
    tassert!(w3.surface.server.node_visible(LiveTL));

    run.cfg.show_workspace(seat.id(), "1")?;
    seat.focus_toplevel(w2.tl.server.clone());
    client.sync().await;
    tassert_eq!(focus(), s2);
    seat.create_mark(kc(KEY_6));
    tassert_eq!(num_marks()?, "5\n");
    w1.tl.core.destroy();
    client.sync().await;
    tassert_eq!(num_marks()?, "3\n");
    seat.jump_to_mark(kc(KEY_2));
    seat.jump_to_mark(kc(KEY_3));
    client.sync().await;
    tassert_eq!(focus(), s2);

    Ok(())
}
