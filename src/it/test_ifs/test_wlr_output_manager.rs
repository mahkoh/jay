use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_wlr_output_configuration::TestWlrOutputConfiguration;
use crate::it::test_ifs::test_wlr_output_head::TestWlrOutputHead;
use crate::wire::ZwlrOutputManagerV1Id;
use crate::wire::zwlr_output_manager_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestWlrOutputManager {
    pub id: ZwlrOutputManagerV1Id,
    pub client: Rc<Client>,
    pub heads: RefCell<Vec<Rc<TestWlrOutputHead>>>,
    pub done: Cell<Option<u32>>,
    pub finished: Cell<bool>,
}

impl TestClient {
    pub fn new_wlr_output_manager(&self) -> Rc<TestWlrOutputManager> {
        let id = self.client.bind(Singleton::ZwlrOutputManagerV1);
        let slf = Rc::new(TestWlrOutputManager {
            id,
            client: self.client.clone(),
            heads: Default::default(),
            done: Cell::new(None),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestWlrOutputManager {
    pub fn create_configuration(&self, serial: u32) -> Rc<TestWlrOutputConfiguration> {
        let id = self.client.new_synthetic_id();
        self.client.request(CreateConfiguration {
            self_id: self.id,
            id,
            serial,
        });
        let configuration = Rc::new(TestWlrOutputConfiguration {
            id,
            client: self.client.clone(),
            result: Cell::new(None),
        });
        self.client.set_synthetic_event_handler(id, &configuration);
        configuration
    }

    pub fn stop(&self) {
        self.client.request(Stop { self_id: self.id });
    }
}

synthetic_event_handler!(TestWlrOutputManager);

impl ZwlrOutputManagerV1EventHandler for TestWlrOutputManager {
    type Error = TestErrorError;

    fn head(&self, ev: Head, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let head = Rc::new(TestWlrOutputHead {
            id: ev.head,
            client: self.client.clone(),
            name: Default::default(),
            description: Default::default(),
            physical_size: Cell::new(None),
            modes: Default::default(),
            enabled: Cell::new(None),
            current_mode: Cell::new(None),
            position: Cell::new(None),
            transform: Cell::new(None),
            scale: Cell::new(None),
            make: Default::default(),
            model: Default::default(),
            serial_number: Default::default(),
            adaptive_sync: Cell::new(None),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(ev.head, &head);
        self.heads.borrow_mut().push(head);
        Ok(())
    }

    fn done(&self, ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(Some(ev.serial));
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.finished.set(true);
        Ok(())
    }
}
