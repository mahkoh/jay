use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::wire::wl_callback::*;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Default)]
pub struct TestCallback {
    pub handler: Cell<Option<Box<dyn FnOnce()>>>,
    pub done: Cell<bool>,
}

impl TestCallback {
    fn dispatch(&self) {
        self.done.set(true);
        if let Some(handler) = self.handler.take() {
            handler();
        }
    }
}

synthetic_event_handler!(TestCallback);

impl WlCallbackEventHandler for TestCallback {
    type Error = TestErrorError;

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.dispatch();
        Ok(())
    }
}

impl TestClient {
    pub fn display_sync(&self) -> Rc<TestCallback> {
        let id = self.client.send_wl_display_sync();
        let callback = Rc::new(TestCallback::default());
        self.client.set_synthetic_event_handler(id, &callback);
        callback
    }
}
