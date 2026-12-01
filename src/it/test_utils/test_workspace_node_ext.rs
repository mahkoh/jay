use crate::it::test_error::TestResult;
use crate::tree::ContainerNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNode;
use crate::wire::JayWorkspaceId;
use std::rc::Rc;

pub trait TestWorkspaceNodeExt {
    fn container(&self) -> TestResult<Rc<ContainerNode>>;
    fn first_jay_workspace(&self) -> TestResult<JayWorkspaceId>;
}

impl TestWorkspaceNodeExt for WorkspaceNode {
    fn container(&self) -> TestResult<Rc<ContainerNode>> {
        match self.node_state[LiveTL].container.get() {
            None => bail!("workspace does not have a container"),
            Some(c) => Ok(c),
        }
    }

    fn first_jay_workspace(&self) -> TestResult<JayWorkspaceId> {
        match self.jay_workspaces.lock().values().next() {
            None => bail!("workspace does not have a jay_workspace"),
            Some(jw) => Ok(jw.id),
        }
    }
}
