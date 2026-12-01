use crate::client::Client;
use crate::fixed::Fixed;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_wlr_output_mode::TestWlrOutputMode;
use crate::wire::ZwlrOutputHeadV1Id;
use crate::wire::ZwlrOutputModeV1Id;
use crate::wire::zwlr_output_head_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestWlrOutputSize {
    pub width: i32,
    pub height: i32,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestWlrOutputPosition {
    pub x: i32,
    pub y: i32,
}

pub struct TestWlrOutputHead {
    pub id: ZwlrOutputHeadV1Id,
    pub client: Rc<Client>,
    pub name: RefCell<Option<String>>,
    pub description: RefCell<Option<String>>,
    pub physical_size: Cell<Option<TestWlrOutputSize>>,
    pub modes: RefCell<Vec<Rc<TestWlrOutputMode>>>,
    pub enabled: Cell<Option<i32>>,
    pub current_mode: Cell<Option<ZwlrOutputModeV1Id>>,
    pub position: Cell<Option<TestWlrOutputPosition>>,
    pub transform: Cell<Option<i32>>,
    pub scale: Cell<Option<Fixed>>,
    pub make: RefCell<Option<String>>,
    pub model: RefCell<Option<String>>,
    pub serial_number: RefCell<Option<String>>,
    pub adaptive_sync: Cell<Option<u32>>,
    pub finished: Cell<bool>,
}

impl TestWlrOutputHead {
    fn release(&self) {
        self.client.request(Release { self_id: self.id });
    }
}

synthetic_event_handler!(TestWlrOutputHead);

impl ZwlrOutputHeadV1EventHandler for TestWlrOutputHead {
    type Error = TestErrorError;

    fn name(&self, ev: Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.name.borrow_mut() = Some(ev.name.to_string());
        Ok(())
    }

    fn description(&self, ev: Description<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.description.borrow_mut() = Some(ev.description.to_string());
        Ok(())
    }

    fn physical_size(&self, ev: PhysicalSize, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.physical_size.set(Some(TestWlrOutputSize {
            width: ev.width,
            height: ev.height,
        }));
        Ok(())
    }

    fn mode(&self, ev: Mode, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let mode = Rc::new(TestWlrOutputMode {
            id: ev.mode,
            client: self.client.clone(),
            size: Cell::new(None),
            refresh: Cell::new(None),
            preferred: Cell::new(false),
            finished: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(ev.mode, &mode);
        self.modes.borrow_mut().push(mode);
        Ok(())
    }

    fn enabled(&self, ev: Enabled, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.enabled.set(Some(ev.enabled));
        Ok(())
    }

    fn current_mode(&self, ev: CurrentMode, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.current_mode.set(Some(ev.mode));
        Ok(())
    }

    fn position(&self, ev: Position, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.position
            .set(Some(TestWlrOutputPosition { x: ev.x, y: ev.y }));
        Ok(())
    }

    fn transform(&self, ev: Transform, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.transform.set(Some(ev.transform));
        Ok(())
    }

    fn scale(&self, ev: Scale, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.scale.set(Some(ev.scale));
        Ok(())
    }

    fn finished(&self, _ev: Finished, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if !self.finished.replace(true) {
            self.release();
        }
        Ok(())
    }

    fn make(&self, ev: Make<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.make.borrow_mut() = Some(ev.make.to_string());
        Ok(())
    }

    fn model(&self, ev: Model<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.model.borrow_mut() = Some(ev.model.to_string());
        Ok(())
    }

    fn serial_number(&self, ev: SerialNumber<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.serial_number.borrow_mut() = Some(ev.serial_number.to_string());
        Ok(())
    }

    fn adaptive_sync(&self, ev: AdaptiveSync, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.adaptive_sync.set(Some(ev.state));
        Ok(())
    }
}
