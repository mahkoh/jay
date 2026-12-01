use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use jay_config::_private::WindowCriterionIpc;
use jay_config::_private::WindowCriterionStringField;
use jay_config::window::Window;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();

    let client = run.create_client()?;

    let win1 = client.create_window().await?;
    win1.map2().await?;
    client.sync().await;
    let window1 = run.cfg.get_keyboard_window(seat)?;

    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    let window2 = run.cfg.get_keyboard_window(seat)?;
    tassert!(window1 != window2);

    let none: [Window; 0] = [];
    let tag_matcher = |tag: &str, regex: bool| {
        run.cfg.create_window_matcher(WindowCriterionIpc::String {
            string: tag.to_string(),
            field: WindowCriterionStringField::Tag,
            regex,
        })
    };
    let editor = tag_matcher("editor", false)?;
    let term = tag_matcher("^term-[0-9]+$", true)?;
    run.cfg.enable_window_matcher_events(editor)?;
    run.cfg.enable_window_matcher_events(term)?;
    client.sync().await;
    tassert_eq!(run.cfg.matched_windows(editor), none);
    tassert_eq!(run.cfg.matched_windows(term), none);

    let tag1 = || win1.tl.server.data.tag.borrow().clone();
    let tag2 = || win2.tl.server.data.tag.borrow().clone();
    tassert_eq!(tag1(), "");
    tassert_eq!(tag2(), "");

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(win1.tl.core.id, "editor");
    client.sync().await;
    tassert_eq!(tag1(), "editor");
    tassert_eq!(tag2(), "");
    tassert_eq!(run.cfg.matched_windows(editor), vec![window1]);
    tassert_eq!(run.cfg.matched_windows(term), none);

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(win2.tl.core.id, "term-1");
    client.sync().await;
    tassert_eq!(tag2(), "term-1");
    tassert_eq!(run.cfg.matched_windows(editor), vec![window1]);
    tassert_eq!(run.cfg.matched_windows(term), vec![window2]);

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(win2.tl.core.id, "editor");
    client.sync().await;
    tassert_eq!(tag2(), "editor");
    tassert_eq!(run.cfg.matched_windows(editor), vec![window1, window2]);
    tassert_eq!(run.cfg.matched_windows(term), none);

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(win1.tl.core.id, "term-x");
    client.sync().await;
    tassert_eq!(tag1(), "term-x");
    tassert_eq!(run.cfg.matched_windows(editor), vec![window2]);
    tassert_eq!(run.cfg.matched_windows(term), none);

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(win1.tl.core.id, "");
    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(win2.tl.core.id, "");
    client.sync().await;
    tassert_eq!(tag1(), "");
    tassert_eq!(tag2(), "");
    tassert_eq!(run.cfg.matched_windows(editor), none);
    tassert_eq!(run.cfg.matched_windows(term), none);

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_description(
        win1.tl.core.id,
        "A text editor",
    );
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    tassert_eq!(tag1(), "");

    let late = client.create_window().await?;
    late.map2().await?;
    client.sync().await;
    let window3 = run.cfg.get_keyboard_window(seat)?;
    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(late.tl.core.id, "term-42");
    client.sync().await;
    tassert_eq!(run.cfg.matched_windows(term), vec![window3]);

    late.tl.core.destroy();
    client.sync().await;
    tassert_eq!(run.cfg.matched_windows(term), none);

    client.send_xdg_toplevel_tag_manager_v1_set_toplevel_tag(late.tl.core.id, "editor");
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());

    Ok(())
}
