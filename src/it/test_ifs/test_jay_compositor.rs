use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_screenshot::TestJayScreenshot;
use crate::utils::clonecell::CloneCell;
use crate::wire::JayCompositor;
use crate::wire::JayCompositorId;
use crate::wire::JayScreenshotId;
use crate::wire::jay_compositor::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::c;

pub struct TestJayCompositor {
    pub id: JayCompositorId,
    pub client: Rc<Client>,
    pub capabilities: RefCell<Option<Vec<u16>>>,
    pub client_id: Cell<Option<u64>>,
    pub seats: RefCell<Vec<TestJayCompositorSeat>>,
    pub pid: Cell<Option<c::pid_t>>,
    pub exe: CloneCell<Option<Rc<OwnedFd>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestJayCompositorSeat {
    pub id: u32,
    pub name: String,
}

impl TestClient {
    pub fn jay_compositor(&self) -> Rc<TestJayCompositor> {
        let id = self
            .client
            .get_synthetic_singleton(Singleton::JayCompositor);
        self.jay_compositor_with_id(id)
    }

    pub fn bind_jay_compositor(&self, version: u32) -> Rc<TestJayCompositor> {
        let name = self.client.state.globals.singletons[Singleton::JayCompositor].name;
        let id = self.client.bind_global(name, JayCompositor, version);
        self.jay_compositor_with_id(id)
    }

    fn jay_compositor_with_id(&self, id: JayCompositorId) -> Rc<TestJayCompositor> {
        let jc = Rc::new(TestJayCompositor {
            id,
            client: self.client.clone(),
            capabilities: Default::default(),
            client_id: Default::default(),
            seats: Default::default(),
            pid: Default::default(),
            exe: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &jc);
        jc
    }
}

impl TestJayCompositor {
    pub fn destroy(&self) {
        self.client.request(Destroy { self_id: self.id });
    }

    pub fn take_screenshot(&self) -> Rc<TestJayScreenshot> {
        let id: JayScreenshotId = self.client.new_synthetic_id();
        self.client.request(TakeScreenshot {
            self_id: self.id,
            id,
        });
        let js = Rc::new(TestJayScreenshot {
            state: self.client.state.clone(),
            result: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &js);
        js
    }
}

synthetic_event_handler!(TestJayCompositor);

impl JayCompositorEventHandler for TestJayCompositor {
    type Error = TestErrorError;

    fn client_id(&self, ev: ClientId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.client_id.set(Some(ev.client_id));
        Ok(())
    }

    fn seat(&self, ev: Seat<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.seats.borrow_mut().push(TestJayCompositorSeat {
            id: ev.id,
            name: ev.name.to_string(),
        });
        Ok(())
    }

    fn capabilities(&self, ev: Capabilities<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.capabilities.borrow_mut() = Some(ev.cap.to_vec());
        Ok(())
    }

    fn pid(&self, ev: Pid, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pid.set(Some(ev.pid));
        Ok(())
    }

    fn exe(&self, ev: Exe, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.exe.set(Some(ev.exe));
        Ok(())
    }
}
