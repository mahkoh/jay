use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_ext_workspace_handle::TestExtWorkspaceHandle;
use crate::wire::ExtWorkspaceGroupHandleV1Id;
use crate::wire::ExtWorkspaceHandleV1Id;
use crate::wire::WlOutputId;
use crate::wire::ext_workspace_group_handle_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestExtWorkspaceGroupHandle {
    pub id: ExtWorkspaceGroupHandleV1Id,
    pub client: Rc<Client>,
    pub capabilities: Cell<Option<u32>>,
    pub outputs: RefCell<Vec<WlOutputId>>,
    pub workspaces: RefCell<Vec<ExtWorkspaceHandleV1Id>>,
    pub removed: Cell<bool>,
}

impl TestExtWorkspaceGroupHandle {
    pub fn create_workspace(&self, name: &str) {
        self.client
            .send_ext_workspace_group_handle_v1_create_workspace(self.id, name);
    }

    pub fn contains(&self, ws: &TestExtWorkspaceHandle) -> bool {
        self.workspaces.borrow().contains(&ws.id)
    }

    fn destroy(&self) {
        self.client
            .send_ext_workspace_group_handle_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestExtWorkspaceGroupHandle);

impl ExtWorkspaceGroupHandleV1EventHandler for TestExtWorkspaceGroupHandle {
    type Error = TestErrorError;

    fn capabilities(&self, ev: Capabilities, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.capabilities.set(Some(ev.capabilities));
        Ok(())
    }

    fn output_enter(&self, ev: OutputEnter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let outputs = &mut *self.outputs.borrow_mut();
        if outputs.contains(&ev.output) {
            bail!("Compositor sent output_enter for {} twice", ev.output);
        }
        outputs.push(ev.output);
        Ok(())
    }

    fn output_leave(&self, ev: OutputLeave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let outputs = &mut *self.outputs.borrow_mut();
        let Some(idx) = outputs.iter().position(|o| *o == ev.output) else {
            bail!(
                "Compositor sent output_leave for {} without output_enter",
                ev.output
            );
        };
        outputs.remove(idx);
        Ok(())
    }

    fn workspace_enter(&self, ev: WorkspaceEnter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let workspaces = &mut *self.workspaces.borrow_mut();
        if workspaces.contains(&ev.workspace) {
            bail!("Compositor sent workspace_enter for {} twice", ev.workspace);
        }
        workspaces.push(ev.workspace);
        Ok(())
    }

    fn workspace_leave(&self, ev: WorkspaceLeave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let workspaces = &mut *self.workspaces.borrow_mut();
        let Some(idx) = workspaces.iter().position(|w| *w == ev.workspace) else {
            bail!(
                "Compositor sent workspace_leave for {} without workspace_enter",
                ev.workspace
            );
        };
        workspaces.remove(idx);
        Ok(())
    }

    fn removed(&self, _ev: Removed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.removed.set(true);
        self.destroy();
        Ok(())
    }
}
