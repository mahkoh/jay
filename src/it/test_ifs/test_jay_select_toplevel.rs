use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::wire::JaySelectToplevelId;
use crate::wire::JayToplevelId;
use crate::wire::WlSeatId;
use crate::wire::jay_select_toplevel::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestJaySelectToplevel {
    pub id: JaySelectToplevelId,
    pub done: Cell<Option<JayToplevelId>>,
}

impl TestClient {
    pub fn select_toplevel(&self, seat: WlSeatId) -> Rc<TestJaySelectToplevel> {
        let id = self.client.send_jay_compositor_select_toplevel(seat);
        self.new_jay_select_toplevel(id)
    }

    pub fn get_toplevel(&self, toplevel_id: &str) -> Rc<TestJaySelectToplevel> {
        let id = self.client.send_jay_compositor_get_toplevel(toplevel_id);
        self.new_jay_select_toplevel(id)
    }

    fn new_jay_select_toplevel(&self, id: JaySelectToplevelId) -> Rc<TestJaySelectToplevel> {
        let obj = Rc::new(TestJaySelectToplevel {
            id,
            done: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &obj);
        obj
    }
}

synthetic_event_handler!(TestJaySelectToplevel);

impl JaySelectToplevelEventHandler for TestJaySelectToplevel {
    type Error = TestErrorError;

    fn done(&self, ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(Some(ev.id));
        Ok(())
    }
}
