use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_presentation_feedback::TestPresentationFeedback;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::WpPresentation;
use crate::wire::WpPresentationId;
use crate::wire::wp_presentation::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestPresentation {
    pub id: WpPresentationId,
    pub client: Rc<Client>,
    pub clock_id: Cell<Option<u32>>,
}

impl TestClient {
    pub fn bind_presentation(&self, version: u32) -> Rc<TestPresentation> {
        let info = self.client.state.globals.singletons[Singleton::WpPresentation];
        let id = self.client.bind_global(info.name, WpPresentation, version);
        let slf = Rc::new(TestPresentation {
            id,
            client: self.client.clone(),
            clock_id: Cell::new(None),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestPresentation {
    pub fn feedback(&self, surface: &TestSurface) -> Rc<TestPresentationFeedback> {
        let callback = self.client.new_synthetic_id();
        self.client.request(Feedback {
            self_id: self.id,
            surface: surface.id,
            callback,
        });
        let fb = Rc::new(TestPresentationFeedback {
            sync_outputs: Default::default(),
            result: Default::default(),
        });
        self.client.set_synthetic_event_handler(callback, &fb);
        fb
    }
}

synthetic_event_handler!(TestPresentation);

impl WpPresentationEventHandler for TestPresentation {
    type Error = TestErrorError;

    fn clock_id(&self, ev: ClockId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if self.clock_id.replace(Some(ev.clk_id)).is_some() {
            bail!("Compositor sent clock_id multiple times");
        }
        Ok(())
    }
}
