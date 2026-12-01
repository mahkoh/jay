use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_zwlr_foreign_toplevel_handle::TestZwlrForeignToplevelHandle;
use crate::wire::ZwlrForeignToplevelManagerV1Id;
use crate::wire::zwlr_foreign_toplevel_manager_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestZwlrForeignToplevelManager {
    pub id: ZwlrForeignToplevelManagerV1Id,
    pub client: Rc<Client>,
    pub toplevels: RefCell<Vec<Rc<TestZwlrForeignToplevelHandle>>>,
    pub finished: Cell<bool>,
}

impl TestClient {
    pub fn new_zwlr_foreign_toplevel_manager(&self) -> Rc<TestZwlrForeignToplevelManager> {
        let id = self.client.bind(Singleton::ZwlrForeignToplevelManagerV1);
        let slf = Rc::new(TestZwlrForeignToplevelManager {
            id,
            client: self.client.clone(),
            toplevels: Default::default(),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestZwlrForeignToplevelManager {
    pub fn stop(&self) {
        self.client.request(Stop { self_id: self.id });
    }
}

synthetic_event_handler!(TestZwlrForeignToplevelManager);

impl ZwlrForeignToplevelManagerV1EventHandler for TestZwlrForeignToplevelManager {
    type Error = TestErrorError;

    fn toplevel(&self, ev: Toplevel, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let tl = Rc::new(TestZwlrForeignToplevelHandle {
            id: ev.toplevel,
            client: self.client.clone(),
            closed: Cell::new(false),
            done: Cell::new(0),
            title: Cell::new(None),
            app_id: Cell::new(None),
            states: Default::default(),
        });
        self.client.set_synthetic_event_handler(ev.toplevel, &tl);
        self.toplevels.borrow_mut().push(tl);
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.finished.set(true);
        Ok(())
    }
}
