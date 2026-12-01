use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::wire::JaySelectWorkspaceId;
use crate::wire::JayWorkspaceId;
use crate::wire::WlSeatId;
use crate::wire::jay_select_workspace::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestJaySelectWorkspace {
    pub id: JaySelectWorkspaceId,
    pub cancelled: Cell<bool>,
    pub selected: Cell<Option<TestJaySelectedWorkspace>>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TestJaySelectedWorkspace {
    pub output: u32,
    pub id: JayWorkspaceId,
}

impl TestClient {
    pub fn select_workspace(&self, seat: WlSeatId) -> Rc<TestJaySelectWorkspace> {
        let id = self.client.send_jay_compositor_select_workspace(seat);
        let obj = Rc::new(TestJaySelectWorkspace {
            id,
            cancelled: Default::default(),
            selected: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &obj);
        obj
    }
}

synthetic_event_handler!(TestJaySelectWorkspace);

impl JaySelectWorkspaceEventHandler for TestJaySelectWorkspace {
    type Error = TestErrorError;

    fn cancelled(&self, _ev: Cancelled, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.cancelled.set(true);
        Ok(())
    }

    fn selected(&self, ev: Selected, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.selected.set(Some(TestJaySelectedWorkspace {
            output: ev.output,
            id: ev.id,
        }));
        Ok(())
    }
}
