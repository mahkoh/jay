use crate::it::test_error::TestErrorError;
use crate::wire::jay_workspace::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestJayWorkspace {
    pub linear_id: Cell<u32>,
    pub name: RefCell<String>,
    pub output: Cell<u32>,
    pub visible: Cell<bool>,
    pub destroyed: Cell<bool>,
    pub num_done: Cell<usize>,
}

synthetic_event_handler!(TestJayWorkspace);

impl JayWorkspaceEventHandler for TestJayWorkspace {
    type Error = TestErrorError;

    fn linear_id(&self, ev: LinearId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.linear_id.set(ev.linear_id);
        Ok(())
    }

    fn name(&self, ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.name.borrow_mut() = ev.name.to_string();
        Ok(())
    }

    fn destroyed(&self, _ev: Destroyed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.destroyed.set(true);
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.num_done.set(self.num_done.get() + 1);
        Ok(())
    }

    fn output(&self, ev: Output, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.output.set(ev.global_name);
        Ok(())
    }

    fn visible(&self, ev: Visible, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.visible.set(ev.visible);
        Ok(())
    }
}
