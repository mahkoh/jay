use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_ext_workspace_group_handle::TestExtWorkspaceGroupHandle;
use crate::wire::ExtWorkspaceHandleV1Id;
use crate::wire::ext_workspace_handle_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub const STATE_ACTIVE: u32 = 1;

pub const CAP_ACTIVATE: u32 = 1;
pub const CAP_ASSIGN: u32 = 8;

pub struct TestExtWorkspaceHandle {
    pub id: ExtWorkspaceHandleV1Id,
    pub client: Rc<Client>,
    pub ws_id: RefCell<Option<String>>,
    pub name: RefCell<Option<String>>,
    pub coordinates: RefCell<Option<Vec<u32>>>,
    pub state: Cell<Option<u32>>,
    pub capabilities: Cell<Option<u32>>,
    pub removed: Cell<bool>,
}

impl TestExtWorkspaceHandle {
    pub fn activate(&self) {
        self.client.send_ext_workspace_handle_v1_activate(self.id);
    }

    pub fn assign(&self, group: &TestExtWorkspaceGroupHandle) {
        self.client
            .send_ext_workspace_handle_v1_assign(self.id, group.id);
    }

    fn destroy(&self) {
        self.client.send_ext_workspace_handle_v1_destroy(self.id);
    }
}

synthetic_event_handler!(TestExtWorkspaceHandle);

impl ExtWorkspaceHandleV1EventHandler for TestExtWorkspaceHandle {
    type Error = TestErrorError;

    fn id_(&self, ev: Id<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.ws_id.borrow_mut() = Some(ev.id.to_string());
        Ok(())
    }

    fn name(&self, ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.name.borrow_mut() = Some(ev.name.to_string());
        Ok(())
    }

    fn coordinates(&self, ev: Coordinates<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.coordinates.borrow_mut() = Some(ev.coordinates.to_vec());
        Ok(())
    }

    fn state(&self, ev: State, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.state.set(Some(ev.state));
        Ok(())
    }

    fn capabilities(&self, ev: Capabilities, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.capabilities.set(Some(ev.capabilities));
        Ok(())
    }

    fn removed(&self, _ev: Removed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.removed.set(true);
        self.destroy();
        Ok(())
    }
}
