use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_ext_workspace_group_handle::TestExtWorkspaceGroupHandle;
use crate::it::test_ifs::test_ext_workspace_handle::TestExtWorkspaceHandle;
use crate::wire::ExtWorkspaceManagerV1Id;
use crate::wire::ext_workspace_manager_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestExtWorkspaceManager {
    pub id: ExtWorkspaceManagerV1Id,
    pub client: Rc<Client>,
    pub groups: RefCell<Vec<Rc<TestExtWorkspaceGroupHandle>>>,
    pub workspaces: RefCell<Vec<Rc<TestExtWorkspaceHandle>>>,
    pub done: Cell<u32>,
    pub finished: Cell<bool>,
}

impl TestClient {
    pub fn new_ext_workspace_manager(&self) -> Rc<TestExtWorkspaceManager> {
        let id = self.client.bind(Singleton::ExtWorkspaceManagerV1);
        let slf = Rc::new(TestExtWorkspaceManager {
            id,
            client: self.client.clone(),
            groups: Default::default(),
            workspaces: Default::default(),
            done: Cell::new(0),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestExtWorkspaceManager {
    pub fn commit(&self) {
        self.client.request(Commit { self_id: self.id });
    }

    pub fn stop(&self) {
        self.client.request(Stop { self_id: self.id });
    }

    pub fn workspace(&self, name: &str) -> TestResult<Rc<TestExtWorkspaceHandle>> {
        for ws in self.workspaces.borrow().iter() {
            if !ws.removed.get() && ws.name.borrow().as_deref() == Some(name) {
                return Ok(ws.clone());
            }
        }
        bail!("There is no workspace named {:?}", name)
    }
}

synthetic_event_handler!(TestExtWorkspaceManager);

impl ExtWorkspaceManagerV1EventHandler for TestExtWorkspaceManager {
    type Error = TestErrorError;

    fn workspace_group(&self, ev: WorkspaceGroup, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let group = Rc::new(TestExtWorkspaceGroupHandle {
            id: ev.workspace_group,
            client: self.client.clone(),
            capabilities: Cell::new(None),
            outputs: Default::default(),
            workspaces: Default::default(),
            removed: Cell::new(false),
        });
        self.client
            .set_synthetic_event_handler(ev.workspace_group, &group);
        self.groups.borrow_mut().push(group);
        Ok(())
    }

    fn workspace(&self, ev: Workspace, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let ws = Rc::new(TestExtWorkspaceHandle {
            id: ev.workspace,
            client: self.client.clone(),
            ws_id: Default::default(),
            name: Default::default(),
            coordinates: Default::default(),
            state: Cell::new(None),
            capabilities: Cell::new(None),
            removed: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(ev.workspace, &ws);
        self.workspaces.borrow_mut().push(ws);
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(self.done.get() + 1);
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.finished.set(true);
        Ok(())
    }
}
