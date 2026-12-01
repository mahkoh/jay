use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_ext_session_lock_surface::TestExtSessionLockSurface;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::ExtSessionLockV1Id;
use crate::wire::WlOutputId;
use crate::wire::ext_session_lock_v1::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestExtSessionLock {
    pub id: ExtSessionLockV1Id,
    pub client: Rc<Client>,
    pub locked: Cell<bool>,
    pub finished: Cell<bool>,
}

impl TestClient {
    pub fn lock_session(&self) -> Rc<TestExtSessionLock> {
        let id = self.client.send_ext_session_lock_manager_v1_lock();
        let slf = Rc::new(TestExtSessionLock {
            id,
            client: self.client.clone(),
            locked: Cell::new(false),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestExtSessionLock {
    pub fn destroy(&self) {
        self.client.send_ext_session_lock_v1_destroy(self.id);
    }

    pub fn unlock_and_destroy(&self) {
        self.client
            .send_ext_session_lock_v1_unlock_and_destroy(self.id);
    }

    pub fn get_lock_surface(
        &self,
        surface: &TestSurface,
        output: WlOutputId,
    ) -> Rc<TestExtSessionLockSurface> {
        let id = self
            .client
            .send_ext_session_lock_v1_get_lock_surface(self.id, surface.id, output);
        let ls = Rc::new(TestExtSessionLockSurface {
            id,
            client: self.client.clone(),
            configure: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &ls);
        ls
    }
}

synthetic_event_handler!(TestExtSessionLock);

impl ExtSessionLockV1EventHandler for TestExtSessionLock {
    type Error = TestErrorError;

    fn locked(&self, _ev: Locked, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.locked.set(true);
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.finished.set(true);
        Ok(())
    }
}
