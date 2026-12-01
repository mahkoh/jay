use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::tree::OutputNode;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::wl_output::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutputEvent {
    WlOutputDone,
    XdgLogicalPosition { x: i32, y: i32 },
    XdgLogicalSize { width: i32, height: i32 },
    XdgName { name: String },
    XdgDescription { description: String },
    XdgDone,
}

pub type TestOutputEvents = Rc<RefCell<Vec<TestOutputEvent>>>;

pub struct TestOutput {
    pub id: WlOutputId,
    pub events: TestOutputEvents,
}

impl TestClient {
    pub fn bind_output(&self, output: &OutputNode, version: u32) -> Rc<TestOutput> {
        let id = self
            .client
            .bind_global(output.global.name, WlOutput, version);
        let slf = Rc::new(TestOutput {
            id,
            events: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestOutput {
    pub fn take_events(&self) -> Vec<TestOutputEvent> {
        self.events.take()
    }
}

synthetic_event_handler!(TestOutput);

impl WlOutputEventHandler for TestOutput {
    type Error = TestErrorError;

    fn geometry(&self, _ev: Geometry<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn mode(&self, _ev: Mode, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.events.borrow_mut().push(TestOutputEvent::WlOutputDone);
        Ok(())
    }

    fn scale(&self, _ev: Scale, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn name(&self, _ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn description(&self, _ev: Description<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}
