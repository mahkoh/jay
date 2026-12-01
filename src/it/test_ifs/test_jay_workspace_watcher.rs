use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_workspace::TestJayWorkspace;
use crate::wire::jay_workspace_watcher::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestJayWorkspaceWatcher {
    pub client: Rc<Client>,
    pub workspaces: RefCell<Vec<Rc<TestJayWorkspace>>>,
}

impl TestClient {
    pub fn watch_workspaces(&self) -> Rc<TestJayWorkspaceWatcher> {
        let id = self.client.send_jay_compositor_watch_workspaces();
        let watcher = Rc::new(TestJayWorkspaceWatcher {
            client: self.client.clone(),
            workspaces: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &watcher);
        watcher
    }
}

impl TestJayWorkspaceWatcher {
    pub fn get(&self, name: &str) -> TestResult<Rc<TestJayWorkspace>> {
        for ws in &*self.workspaces.borrow() {
            if *ws.name.borrow() == name {
                return Ok(ws.clone());
            }
        }
        bail!("Watcher did not announce workspace {}", name)
    }
}

synthetic_event_handler!(TestJayWorkspaceWatcher);

impl JayWorkspaceWatcherEventHandler for TestJayWorkspaceWatcher {
    type Error = TestErrorError;

    fn new(&self, ev: New, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let ws = Rc::new(TestJayWorkspace {
            linear_id: Default::default(),
            name: Default::default(),
            output: Default::default(),
            visible: Default::default(),
            destroyed: Default::default(),
            num_done: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.id, &ws);
        self.workspaces.borrow_mut().push(ws);
        Ok(())
    }
}
