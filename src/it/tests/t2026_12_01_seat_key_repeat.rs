use crate::globals::Global;
use crate::ifs::wl_seat::wl_keyboard::REPEATED;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use jay_config::keyboard::mods::Modifiers;
use jay_config::keyboard::syms::SYM_a;
use jay_config::keyboard::syms::SYM_b;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KEY_B: u32 = 48;

async fn flush_ring(run: &TestRun) -> TestResult {
    run.state.ring.timeout(run.state.now_nsec()).await?;
    run.state.idle().await;
    Ok(())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    let dir = seat.clone().debugfs(&run.state);
    let client = run.create_client()?;
    let default_seat = client.get_default_seat2(10).await?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        win.surface.server.node_id()
    );

    seat.set_rate(1_000_000_000, 0);
    let keys = default_seat.kb.key.expect()?;
    let a = ds.kb.press(KEY_A);
    client.sync().await;
    tassert_eq!(dfs_read(&dir, &["has_repeat_key"])?, "true\n");
    tassert_eq!(dfs_read(&dir, &["repeat_key_shortcuts_only"])?, "false\n");
    let (_, ev) = keys.next()?;
    tassert_eq!((ev.key, ev.state), (KEY_A, 1));
    let mut repeated = 0;
    for _ in 0..100 {
        flush_ring(&run).await?;
        while let Ok((_, ev)) = keys.next() {
            tassert_eq!((ev.key, ev.state), (KEY_A, REPEATED));
            repeated += 1;
        }
        if repeated >= 2 {
            break;
        }
    }
    tassert!(repeated >= 2);
    drop(a);
    client.sync().await;
    tassert_eq!(dfs_read(&dir, &["has_repeat_key"])?, "false\n");
    let mut released = false;
    while let Ok((_, ev)) = keys.next() {
        if ev.state == 0 {
            tassert_eq!(ev.key, KEY_A);
            released = true;
        } else {
            tassert!(!released);
        }
    }
    tassert!(released);
    flush_ring(&run).await?;
    flush_ring(&run).await?;
    tassert!(keys.next().is_err());

    run.cfg.add_shortcut(seat.id(), SYM_b)?;
    seat.set_shortcut_repeat(Modifiers(0), SYM_b, true);
    seat.set_shortcut_repeat(Modifiers(0), SYM_a, true);
    let b = ds.kb.press(KEY_B);
    client.sync().await;
    tassert!(
        run.cfg
            .invoked_shortcuts
            .contains(&(seat.id(), SYM_b.into()))
    );
    tassert_eq!(dfs_read(&dir, &["repeat_key_shortcuts_only"])?, "true\n");
    run.cfg.invoked_shortcuts.clear();
    for _ in 0..100 {
        flush_ring(&run).await?;
        if !run.cfg.invoked_shortcuts.is_empty() {
            break;
        }
    }
    tassert!(
        run.cfg
            .invoked_shortcuts
            .contains(&(seat.id(), SYM_b.into()))
    );
    drop(b);
    client.sync().await;
    tassert!(keys.next().is_err());

    seat.set_shortcut_repeat(Modifiers(0), SYM_b, false);
    let b = ds.kb.press(KEY_B);
    client.sync().await;
    run.cfg.invoked_shortcuts.clear();
    flush_ring(&run).await?;
    flush_ring(&run).await?;
    flush_ring(&run).await?;
    tassert!(run.cfg.invoked_shortcuts.is_empty());
    drop(b);
    client.sync().await;

    seat.remove_shortcut(Modifiers(0), SYM_a);
    seat.remove_shortcut(Modifiers(0), SYM_b);
    seat.remove_shortcut(Modifiers(0), SYM_b);
    ds.kb.press(KEY_B);
    client.sync().await;
    tassert!(run.cfg.invoked_shortcuts.is_empty());
    let (_, ev) = keys.next()?;
    tassert_eq!((ev.key, ev.state), (KEY_B, 1));

    run.cfg.add_shortcut(seat.id(), SYM_b)?;
    seat.clear_shortcuts();
    seat.set_rate(25, 250);
    ds.kb.press(KEY_B);
    client.sync().await;
    tassert!(run.cfg.invoked_shortcuts.is_empty());

    Ok(())
}
