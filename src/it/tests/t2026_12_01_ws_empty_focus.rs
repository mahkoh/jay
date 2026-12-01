use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::WorkspaceSelector;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::WorkspaceNode;
use crate::utils::clonecell::CloneCell;
use std::rc::Rc;

testcase!();

/// Test keyboard focus, pointer selection, and graphics context changes on an empty
/// workspace.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;
    run.sync().await;
    let ws = ds.output.workspace2()?;
    tassert_eq!(ws.name.as_str(), "1");
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws.node_id());

    let expected = run.cfg.get_workspace("1")?;
    tassert_eq!(run.cfg.get_seat_keyboard_workspace(ds.seat.id())?, expected);

    run.cfg.focus_tiles(ds.seat.id())?;
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), ws.node_id());

    struct Selector(CloneCell<Option<Rc<WorkspaceNode>>>);
    impl WorkspaceSelector for Rc<Selector> {
        fn set(&self, ws: Rc<WorkspaceNode>) {
            self.0.set(Some(ws));
        }
    }
    let selector = Rc::new(Selector(Default::default()));
    ds.seat.select_workspace(selector.clone());
    ds.move_to(100, 100);
    run.sync().await;
    tassert_eq!(ws.render_highlight.get(), 1);
    ds.mouse.click(BTN_LEFT);
    run.sync().await;
    tassert_eq!(selector.0.get().map(|w| w.id), Some(ws.id));
    tassert_eq!(ws.render_highlight.get(), 0);

    run.state.idle().await;
    tassert!(ws.title_texture.borrow().is_some());
    run.state.set_render_ctx(run.state.render_ctx.get());
    tassert!(ws.title_texture.borrow().is_none());

    Ok(())
}
