use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::utils::fuse::fuse_dir::FuseDirent;
use crate::utils::str_fmt::StrCtx;
use std::rc::Rc;

testcase!();

fn read(dir: &FuseDirent, name: &str) -> TestResult<String> {
    let Some(file) = dir.inode.clone().lookup(dir.key, name) else {
        bail!("The display does not have a {name} file");
    };
    let mut buf = String::new();
    file.inode.read(file.key, &mut buf, &StrCtx::default());
    Ok(buf)
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let Some(display) = run.state.debugfs().lookup(0, "root") else {
        bail!("The debugfs does not have a root directory");
    };
    tassert_eq!(
        read(&display, "node_id")?.trim(),
        run.state.root.node_id().raw().to_string(),
    );
    tassert_eq!(read(&display, "node_layer")?.trim(), "Display");
    let visible = read(&display, "node_visible")?;
    tassert!(visible.contains("live: true"));
    tassert!(visible.contains("rndr: true"));
    tassert!(
        display
            .inode
            .clone()
            .lookup(display.key, "node_output")
            .is_none()
    );
    tassert!(
        display
            .inode
            .clone()
            .lookup(display.key, "node_workspace")
            .is_none()
    );

    Ok(())
}
