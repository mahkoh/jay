use crate::ifs::wp_content_type_v1::ContentType;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::ContainerTarget;
use crate::tree::NodeBase;
use crate::tree::PlaceholderNode;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::ToplevelThemeType;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_create_split;
use crate::tree::toplevel_data_parent_container;
use crate::tree::toplevel_set_floating;
use crate::tree::toplevel_set_target_mono;
use crate::tree::toplevel_set_workspace;
use crate::utils::event_listener::EventListener;
use crate::utils::lazy_event_source::LazyEventSourceListener;
use std::cell::Cell;
use std::rc::Rc;
use std::rc::Weak;

testcase!();

struct PropertyCounter {
    triggered: Cell<u32>,
}

impl LazyEventSourceListener for PropertyCounter {
    fn triggered(self: Rc<Self>) {
        self.triggered.set(self.triggered.get() + 1);
    }
}

/// Test toplevel operations on a toplevel that has not been mapped.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let ws = ds.output.workspace2()?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    let tl = win.tl.server.clone();
    let dyn_tl: Rc<dyn ToplevelNode> = tl.clone();
    let data = tl.tl_data();
    tassert!(data.parent.is_none());
    tassert!(data.workspace[LiveTL].is_none());

    let counter = Rc::new(PropertyCounter {
        triggered: Cell::new(0),
    });
    let _listener = EventListener::attached(
        Rc::downgrade(&counter) as Weak<dyn LazyEventSourceListener>,
        data.property_changed_source(),
    );

    tl.clone().tl_set_fullscreen(true, None);
    tassert!(!data.is_fullscreen[LiveTL].get());
    tl.clone().tl_set_fullscreen(true, Some(ws.clone()));
    tassert!(!data.is_fullscreen[LiveTL].get());
    tassert!(ws.node_state[LiveTL].fullscreen.is_none());
    tl.clone().tl_set_fullscreen(false, None);
    tassert!(!data.is_fullscreen[LiveTL].get());

    tl.tl_extents_changed();
    tl.tl_resize(1, 2, 3, 4);
    tassert!(data.parent.is_none());

    tassert!(!tl.tl_pinned());
    tl.tl_set_pinned(true, true);
    tassert!(data.pinned.get());
    tassert!(!tl.tl_pinned());
    tl.tl_set_pinned(false, false);
    tassert!(data.pinned.get());
    tl.tl_set_pinned(true, false);
    tassert!(!data.pinned.get());

    tassert!(data.output_opt(LiveTL).is_none());
    tassert_eq!(data.output(LiveTL).id, run.state.dummy_output_id);
    tassert_eq!(data.desired_pixel_size(LiveTL), (0, 0));
    tassert!(toplevel_data_parent_container(data).is_none());

    toplevel_set_target_mono(&dyn_tl, ContainerTarget::Auto, true);
    toplevel_create_split(&run.state, dyn_tl.clone(), ContainerSplit::Vertical);
    tassert!(data.parent.is_none());
    toplevel_set_floating(&run.state, dyn_tl.clone(), true);
    tassert!(data.parent.is_none());
    tassert!(!data.parent_is_float.get());
    toplevel_set_workspace(&run.state, dyn_tl.clone(), &ws);
    tassert!(data.workspace[LiveTL].is_none());

    tassert!(!data.visible[LiveTL].get());
    tassert!(!data.wants_attention.get());
    data.request_attention(&*tl);
    tassert!(data.wants_attention.get());
    data.request_attention(&*tl);
    tassert!(data.wants_attention.get());
    tl.tl_set_visible(true);
    tassert!(!data.wants_attention.get());
    data.request_attention(&*tl);
    tassert!(!data.wants_attention.get());
    data.set_wants_attention(false);
    tassert!(!data.wants_attention.get());
    tl.tl_set_visible(false);
    tassert!(!data.visible[LiveTL].get());

    client.sync().await;
    tassert!(counter.triggered.get() > 0);
    let triggered = counter.triggered.get();

    tassert!(data.theme(ToplevelThemeType::SelfTheme).is_none());
    tassert!(data.theme(ToplevelThemeType::ParentTheme).is_none());
    data.modify_theme(ToplevelThemeType::SelfTheme, |_| ());
    data.modify_theme(ToplevelThemeType::ParentTheme, |_| ());
    client.sync().await;
    tassert!(data.theme(ToplevelThemeType::SelfTheme).is_some());
    tassert!(data.theme(ToplevelThemeType::ParentTheme).is_some());
    tassert!(counter.triggered.get() > triggered);

    tl.node_make_visible();
    tassert!(!data.visible[LiveTL].get());

    let placeholder = Rc::new_cyclic(|weak| PlaceholderNode::new_empty(&run.state, weak));
    placeholder
        .tl_data()
        .modify_theme(ToplevelThemeType::SelfTheme, |_| ());
    drop(placeholder);
    client.sync().await;

    let content_type = client.get_surface_content_type(&win.surface);
    content_type.set_content_type(2);
    tassert_eq!(data.content_type.get(), None);
    win.map2().await?;
    tassert_eq!(data.content_type.get(), Some(ContentType::Video));
    tassert!(data.parent.is_some());
    tassert_eq!(data.workspace[LiveTL].get().map(|w| w.id), Some(ws.id));

    Ok(())
}
