use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::theme::sized::BORDER_WIDTH;
use std::rc::Rc;

testcase!();

/// Test that the pixels left over after dividing the width of a horizontal
/// container among its children are distributed among the children.
async fn test(run: Rc<TestRun>) -> TestResult {
    run.create_default_setup().await?;

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let c = w1.tl.container_parent()?;
    tassert_eq!(c.node_state[LiveTL].split.get(), ContainerSplit::Horizontal);
    let width = c.node_state[LiveTL].width.get();
    let Some(bw) = (1..10).find(|bw| (width - 2 * bw) % 3 == 1) else {
        bail!("no suitable border width");
    };
    run.cfg.set_size(BORDER_WIDTH, bw)?;
    client.sync().await;
    tassert_eq!(c.node_state[LiveTL].theme.sizes.border_width.get(), bw);

    let bodies = [
        c.child_body(&*w1.tl.server)?,
        c.child_body(&*w2.tl.server)?,
        c.child_body(&*w3.tl.server)?,
    ];
    let content_width = width - 2 * bw;
    let per_child = content_width / 3;
    tassert_eq!(bodies[0].x1(), 0);
    tassert_eq!(bodies[0].width(), per_child + 1);
    tassert_eq!(bodies[1].x1(), bodies[0].x2() + bw);
    tassert_eq!(bodies[1].width(), per_child);
    tassert_eq!(bodies[2].x1(), bodies[1].x2() + bw);
    tassert_eq!(bodies[2].width(), per_child);
    tassert_eq!(bodies[2].x2(), width);

    Ok(())
}
