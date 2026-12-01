use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::wire::WlOutputId;
use crate::wire::WlSeatId;
use crate::wire::ZwlrForeignToplevelHandleV1Id;
use crate::wire::zwlr_foreign_toplevel_handle_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub const STATE_ACTIVATED: u32 = 2;
pub const STATE_FULLSCREEN: u32 = 3;

pub struct TestZwlrForeignToplevelHandle {
    pub id: ZwlrForeignToplevelHandleV1Id,
    pub client: Rc<Client>,
    pub closed: Cell<bool>,
    pub done: Cell<u32>,
    pub title: Cell<Option<String>>,
    pub app_id: Cell<Option<String>>,
    pub states: RefCell<Vec<u32>>,
}

impl TestZwlrForeignToplevelHandle {
    fn destroy(&self) {
        self.client
            .send_zwlr_foreign_toplevel_handle_v1_destroy(self.id);
    }

    pub fn activate(&self, seat: WlSeatId) {
        self.client
            .send_zwlr_foreign_toplevel_handle_v1_activate(self.id, seat);
    }

    pub fn close(&self) {
        self.client
            .send_zwlr_foreign_toplevel_handle_v1_close(self.id);
    }

    pub fn set_fullscreen(&self) {
        self.client
            .send_zwlr_foreign_toplevel_handle_v1_set_fullscreen(self.id, WlOutputId::NONE);
    }

    pub fn unset_fullscreen(&self) {
        self.client
            .send_zwlr_foreign_toplevel_handle_v1_unset_fullscreen(self.id);
    }

    pub fn has_state(&self, state: u32) -> bool {
        self.states.borrow().contains(&state)
    }
}

synthetic_event_handler!(TestZwlrForeignToplevelHandle);

impl ZwlrForeignToplevelHandleV1EventHandler for TestZwlrForeignToplevelHandle {
    type Error = TestErrorError;

    fn title(&self, ev: Title<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.title.set(Some(ev.title.to_string()));
        Ok(())
    }

    fn app_id(&self, ev: AppId<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.app_id.set(Some(ev.app_id.to_string()));
        Ok(())
    }

    fn output_enter(&self, _ev: OutputEnter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn output_leave(&self, _ev: OutputLeave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn state(&self, ev: State<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.states.borrow_mut() = ev.state.to_vec();
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(self.done.get() + 1);
        Ok(())
    }

    fn closed(&self, _ev: Closed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.closed.set(true);
        self.destroy();
        Ok(())
    }

    fn parent(&self, _ev: Parent, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}
