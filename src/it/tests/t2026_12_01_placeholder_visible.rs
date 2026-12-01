use crate::format::XRGB8888;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::ToplevelSelector;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::test_utils::test_placeholder_node_ext::TestPlaceholderNodeExt;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::tree::NodeBase;
use crate::tree::NodeLayer;
use crate::tree::NodeLocation;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::utils::clonecell::CloneCell;
use crate::utils::str_fmt::StrCtx;
use crate::video::dmabuf::DmaBuf;
use jay_algorithms::mmap::mmap;
use jay_config::window::PLACEHOLDER;
use std::rc::Rc;
use uapi::c;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws1 = ds.output.workspace2()?;
    let ws2 = ds.output.create_normal_workspace("2");

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    let win2 = client.create_window().await?;
    win2.tl.core.set_title("two");
    win2.map2().await?;
    let win3 = client.create_window().await?;
    win3.map2().await?;
    client.sync().await;
    let container = win1.tl.container_parent()?;

    win2.tl
        .server
        .clone()
        .tl_set_fullscreen(true, Some(ws2.clone()));
    client.sync().await;
    tassert!(win2.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert_eq!(
        ws2.node_state[LiveTL].fullscreen.get().map(|n| n.node_id()),
        Some(win2.tl.server.node_id()),
    );

    let placeholder = container.placeholder()?;
    tassert_eq!(
        container.child_ids(),
        vec![
            win1.tl.server.node_id(),
            placeholder.node_id(),
            win3.tl.server.node_id(),
        ],
    );
    tassert!(placeholder.node_is_placeholder());
    tassert!(placeholder.node_visible(LiveTL));
    tassert!(!placeholder.is_destroyed());
    tassert_eq!(placeholder.tl_data().title.borrow().as_str(), "two");
    tassert_eq!(placeholder.node_client().map(|c| c.id), Some(client.id));
    tassert_eq!(placeholder.node_output().map(|o| o.id), Some(ds.output.id));
    tassert_eq!(placeholder.node_workspace().map(|w| w.id), Some(ws1.id));
    tassert!(placeholder.node_location() == Some(NodeLocation::Workspace(ds.output.id, ws1.id)));
    tassert_eq!(placeholder.node_layer().layer(), NodeLayer::Tiled);
    tassert!(placeholder.has_texture(Scale::from_int(1)));

    win2.tl.core.set_title("three");
    client.sync().await;
    tassert_eq!(placeholder.tl_data().title.borrow().as_str(), "three");
    let dfs = placeholder.clone().node_debugfs();
    let Some(title) = dfs.inode.clone().lookup(dfs.key, "title") else {
        bail!("placeholder debugfs has no title file");
    };
    let mut buf = String::new();
    title.inode.read(title.key, &mut buf, &StrCtx::default());
    tassert_eq!(buf.as_str(), "three\n");

    let body = placeholder.node_absolute_position(LiveTL);
    let screenshot = client.take_screenshot(false).await?;
    tassert_eq!(
        read_pixel(&screenshot, body.x1() + 1, body.y1() + 1)?,
        [20, 20, 20],
    );
    tassert_eq!(
        read_pixel(&screenshot, body.x2() - 2, body.y2() - 2)?,
        [20, 20, 20],
    );
    let win1_body = win1.tl.server.node_absolute_position(LiveTL);
    tassert_ne!(
        read_pixel(&screenshot, win1_body.x1() + 1, win1_body.y1() + 1)?,
        [20, 20, 20]
    );

    let (x, y) = win1.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    tassert!(!placeholder.tl_data().active());
    let (x, y) = body.center();
    ds.move_to(x, y);
    client.sync().await;
    tassert_eq!(
        ds.seat.pointer_node().map(|n| n.node_id()),
        Some(placeholder.node_id()),
    );
    tassert_eq!(ds.seat.get_keyboard_node().node_id(), placeholder.node_id());
    tassert!(placeholder.tl_data().active());
    let window = run.cfg.get_keyboard_window(ds.seat.id())?;
    tassert_eq!(run.cfg.get_window_type(window)?, PLACEHOLDER);

    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(!placeholder.tl_data().is_fullscreen[LiveTL].get());
    tassert!(ws1.node_state[LiveTL].fullscreen.is_none());

    let win4 = client.create_window().await?;
    win4.map2().await?;
    client.sync().await;
    tassert_eq!(
        container.child_ids(),
        vec![
            win1.tl.server.node_id(),
            placeholder.node_id(),
            win4.tl.server.node_id(),
            win3.tl.server.node_id(),
        ],
    );
    tassert!(!placeholder.tl_data().active());

    struct Selector(CloneCell<Option<Rc<dyn ToplevelNode>>>);
    impl ToplevelSelector for Rc<Selector> {
        fn set(&self, toplevel: Rc<dyn ToplevelNode>) {
            self.0.set(Some(toplevel));
        }
    }
    let selector = Rc::new(Selector(Default::default()));
    ds.seat.select_toplevel(selector.clone());
    let (x, y) = placeholder.node_absolute_position(LiveTL).center();
    ds.move_to(x, y);
    client.sync().await;
    ds.mouse.click(BTN_LEFT);
    client.sync().await;
    tassert_eq!(
        selector.0.get().map(|tl| tl.node_id()),
        Some(placeholder.node_id()),
    );

    win2.tl.server.clone().tl_set_fullscreen(false, None);
    client.sync().await;
    tassert!(placeholder.is_destroyed());
    tassert_eq!(
        container.child_ids(),
        vec![
            win1.tl.server.node_id(),
            win2.tl.server.node_id(),
            win4.tl.server.node_id(),
            win3.tl.server.node_id(),
        ],
    );

    Ok(())
}

fn read_pixel(buf: &DmaBuf, x: i32, y: i32) -> TestResult<[u8; 3]> {
    tassert_eq!(buf.format.drm, XRGB8888.drm);
    let plane = &buf.planes[0];
    let map = mmap(
        buf.height as usize * plane.stride as usize,
        c::PROT_READ,
        c::MAP_SHARED,
        plane.fd.raw(),
        0,
    )?;
    let data = unsafe { &*map.ptr };
    let offset = y as usize * plane.stride as usize + x as usize * 4;
    Ok([data[offset + 2], data[offset + 1], data[offset]])
}
