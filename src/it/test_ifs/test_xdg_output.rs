use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_output::TestOutput;
use crate::it::test_ifs::test_output::TestOutputEvent;
use crate::it::test_ifs::test_output::TestOutputEvents;
use crate::wire::ZxdgOutputManagerV1;
use crate::wire::ZxdgOutputManagerV1Id;
use crate::wire::ZxdgOutputV1Id;
use crate::wire::zxdg_output_manager_v1::Destroy as ManagerDestroy;
use crate::wire::zxdg_output_manager_v1::GetXdgOutput;
use crate::wire::zxdg_output_v1::*;
use std::rc::Rc;

pub struct TestXdgOutputManager {
    pub id: ZxdgOutputManagerV1Id,
    pub client: Rc<Client>,
}

pub struct TestXdgOutput {
    pub id: ZxdgOutputV1Id,
    pub client: Rc<Client>,
    pub events: TestOutputEvents,
}

impl TestClient {
    pub fn bind_xdg_output_manager(&self, version: u32) -> Rc<TestXdgOutputManager> {
        let name = self.client.state.globals.singletons[Singleton::ZxdgOutputManagerV1].name;
        let id = self.client.bind_global(name, ZxdgOutputManagerV1, version);
        Rc::new(TestXdgOutputManager {
            id,
            client: self.client.clone(),
        })
    }
}

impl TestXdgOutputManager {
    pub fn get_xdg_output(&self, output: &TestOutput) -> Rc<TestXdgOutput> {
        let id = self.client.new_synthetic_id();
        self.client.request(GetXdgOutput {
            self_id: self.id,
            id,
            output: output.id,
        });
        let slf = Rc::new(TestXdgOutput {
            id,
            client: self.client.clone(),
            events: output.events.clone(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }

    pub fn destroy(&self) {
        self.client.request(ManagerDestroy { self_id: self.id });
    }
}

impl TestXdgOutput {
    pub fn destroy(&self) {
        self.client.request(Destroy { self_id: self.id });
    }
}

synthetic_event_handler!(TestXdgOutput);

impl ZxdgOutputV1EventHandler for TestXdgOutput {
    type Error = TestErrorError;

    fn logical_position(&self, ev: LogicalPosition, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events
            .borrow_mut()
            .push(TestOutputEvent::XdgLogicalPosition { x: ev.x, y: ev.y });
        Ok(())
    }

    fn logical_size(&self, ev: LogicalSize, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events
            .borrow_mut()
            .push(TestOutputEvent::XdgLogicalSize {
                width: ev.width,
                height: ev.height,
            });
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events.borrow_mut().push(TestOutputEvent::XdgDone);
        Ok(())
    }

    fn name(&self, ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events.borrow_mut().push(TestOutputEvent::XdgName {
            name: ev.name.to_string(),
        });
        Ok(())
    }

    fn description(&self, ev: Description<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events
            .borrow_mut()
            .push(TestOutputEvent::XdgDescription {
                description: ev.description.to_string(),
            });
        Ok(())
    }
}
