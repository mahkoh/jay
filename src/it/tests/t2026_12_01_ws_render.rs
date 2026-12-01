use crate::gfx_api::ScalingFilter;
use crate::gfx_api::create_render_pass;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::tree::Node;
use crate::tree::Transform;
use isnt::std_1::vec::IsntVecExt;
use std::rc::Rc;

testcase!();

/// Test rendering a workspace node directly.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let render = |node: &dyn Node| {
        create_render_pass(
            (800, 600),
            node,
            &run.state,
            None,
            Scale::from_int(1),
            ScalingFilter::default(),
            false,
            false,
            false,
            false,
            Transform::None,
            None,
            false,
        )
    };

    let ws = ds.output.workspace2()?;
    tassert!(render(&*ws).ops.is_empty());

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;

    tassert!(render(&*ws).ops.is_not_empty());

    let empty = ds.output.create_normal_workspace("2");
    tassert!(render(&*empty).ops.is_empty());

    Ok(())
}
