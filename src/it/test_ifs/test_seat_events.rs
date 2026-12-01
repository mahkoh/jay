use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::jay_seat_events::*;
use std::rc::Rc;

pub struct TestSeatEvents {
    pub key: TEEH<Key>,
    pub pointer_abs: TEEH<PointerAbs>,
    pub pointer_rel: TEEH<PointerRel>,
    pub button: TEEH<Button>,
    pub axis_source: TEEH<AxisSource>,
    pub axis_px: TEEH<AxisPx>,
    pub axis_stop: TEEH<AxisStop>,
    pub axis_120: TEEH<Axis120>,
    pub axis_frame: TEEH<AxisFrame>,
    pub modifiers: TEEH<Modifiers>,
    pub swipe_begin: TEEH<SwipeBegin>,
    pub swipe_update: TEEH<SwipeUpdate>,
    pub swipe_end: TEEH<SwipeEnd>,
    pub pinch_begin: TEEH<PinchBegin>,
    pub pinch_update: TEEH<PinchUpdate>,
    pub pinch_end: TEEH<PinchEnd>,
    pub hold_begin: TEEH<HoldBegin>,
    pub hold_end: TEEH<HoldEnd>,
    pub switch_event: TEEH<SwitchEvent>,
    pub touch_down: TEEH<TouchDown>,
    pub touch_up: TEEH<TouchUp>,
    pub touch_motion: TEEH<TouchMotion>,
    pub touch_cancel: TEEH<TouchCancel>,
    pub tablet_pad_mode_switch: TEEH<TabletPadModeSwitch>,
    pub tablet_pad_button: TEEH<TabletPadButton>,
    pub tablet_pad_strip_frame: TEEH<TabletPadStripFrame>,
    pub tablet_pad_ring_frame: TEEH<TabletPadRingFrame>,
    pub tablet_pad_dial_frame: TEEH<TabletPadDialFrame>,
}

pub trait TestSeatEventsExt {
    fn create_seat_events(self: &Rc<Self>) -> Rc<TestSeatEvents>;
}

impl TestSeatEventsExt for Client {
    fn create_seat_events(self: &Rc<Self>) -> Rc<TestSeatEvents> {
        let id = self.send_jay_compositor_seat_events();
        let se = Rc::new(TestSeatEvents {
            key: Default::default(),
            pointer_abs: Default::default(),
            pointer_rel: Default::default(),
            button: Default::default(),
            axis_source: Default::default(),
            axis_px: Default::default(),
            axis_stop: Default::default(),
            axis_120: Default::default(),
            axis_frame: Default::default(),
            modifiers: Default::default(),
            swipe_begin: Default::default(),
            swipe_update: Default::default(),
            swipe_end: Default::default(),
            pinch_begin: Default::default(),
            pinch_update: Default::default(),
            pinch_end: Default::default(),
            hold_begin: Default::default(),
            hold_end: Default::default(),
            switch_event: Default::default(),
            touch_down: Default::default(),
            touch_up: Default::default(),
            touch_motion: Default::default(),
            touch_cancel: Default::default(),
            tablet_pad_mode_switch: Default::default(),
            tablet_pad_button: Default::default(),
            tablet_pad_strip_frame: Default::default(),
            tablet_pad_ring_frame: Default::default(),
            tablet_pad_dial_frame: Default::default(),
        });
        self.set_synthetic_event_handler(id, &se);
        se
    }
}

synthetic_event_handler!(TestSeatEvents);

impl JaySeatEventsEventHandler for TestSeatEvents {
    type Error = TestErrorError;

    fn key(&self, ev: Key, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.key.push(ev);
        Ok(())
    }

    fn pointer_abs(&self, ev: PointerAbs, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pointer_abs.push(ev);
        Ok(())
    }

    fn pointer_rel(&self, ev: PointerRel, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pointer_rel.push(ev);
        Ok(())
    }

    fn button(&self, ev: Button, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.button.push(ev);
        Ok(())
    }

    fn unused(&self, _ev: Unused, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn axis_source(&self, ev: AxisSource, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.axis_source.push(ev);
        Ok(())
    }

    fn axis_px(&self, ev: AxisPx, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.axis_px.push(ev);
        Ok(())
    }

    fn axis_stop(&self, ev: AxisStop, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.axis_stop.push(ev);
        Ok(())
    }

    fn axis_120(&self, ev: Axis120, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.axis_120.push(ev);
        Ok(())
    }

    fn axis_frame(&self, ev: AxisFrame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.axis_frame.push(ev);
        Ok(())
    }

    fn modifiers(&self, ev: Modifiers, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.modifiers.push(ev);
        Ok(())
    }

    fn axis_inverted(&self, _ev: AxisInverted, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn swipe_begin(&self, ev: SwipeBegin, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.swipe_begin.push(ev);
        Ok(())
    }

    fn swipe_update(&self, ev: SwipeUpdate, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.swipe_update.push(ev);
        Ok(())
    }

    fn swipe_end(&self, ev: SwipeEnd, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.swipe_end.push(ev);
        Ok(())
    }

    fn pinch_begin(&self, ev: PinchBegin, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pinch_begin.push(ev);
        Ok(())
    }

    fn pinch_update(&self, ev: PinchUpdate, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pinch_update.push(ev);
        Ok(())
    }

    fn pinch_end(&self, ev: PinchEnd, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pinch_end.push(ev);
        Ok(())
    }

    fn hold_begin(&self, ev: HoldBegin, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.hold_begin.push(ev);
        Ok(())
    }

    fn hold_end(&self, ev: HoldEnd, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.hold_end.push(ev);
        Ok(())
    }

    fn switch_event(&self, ev: SwitchEvent, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.switch_event.push(ev);
        Ok(())
    }

    fn tablet_tool_proximity_in(
        &self,
        _ev: TabletToolProximityIn,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_proximity_out(
        &self,
        _ev: TabletToolProximityOut,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_down(&self, _ev: TabletToolDown, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_up(&self, _ev: TabletToolUp, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_motion(
        &self,
        _ev: TabletToolMotion,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_pressure(
        &self,
        _ev: TabletToolPressure,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_distance(
        &self,
        _ev: TabletToolDistance,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_tilt(&self, _ev: TabletToolTilt, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_rotation(
        &self,
        _ev: TabletToolRotation,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_slider(
        &self,
        _ev: TabletToolSlider,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_wheel(&self, _ev: TabletToolWheel, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_button(
        &self,
        _ev: TabletToolButton,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_tool_frame(&self, _ev: TabletToolFrame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_mode_switch(
        &self,
        ev: TabletPadModeSwitch,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.tablet_pad_mode_switch.push(ev);
        Ok(())
    }

    fn tablet_pad_button(&self, ev: TabletPadButton, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.tablet_pad_button.push(ev);
        Ok(())
    }

    fn tablet_pad_strip_source(
        &self,
        _ev: TabletPadStripSource,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_strip_position(
        &self,
        _ev: TabletPadStripPosition,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_strip_stop(
        &self,
        _ev: TabletPadStripStop,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_strip_frame(
        &self,
        ev: TabletPadStripFrame,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.tablet_pad_strip_frame.push(ev);
        Ok(())
    }

    fn tablet_pad_ring_source(
        &self,
        _ev: TabletPadRingSource,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_ring_angle(
        &self,
        _ev: TabletPadRingAngle,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_ring_stop(
        &self,
        _ev: TabletPadRingStop,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_ring_frame(
        &self,
        ev: TabletPadRingFrame,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.tablet_pad_ring_frame.push(ev);
        Ok(())
    }

    fn touch_down(&self, ev: TouchDown, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.touch_down.push(ev);
        Ok(())
    }

    fn touch_up(&self, ev: TouchUp, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.touch_up.push(ev);
        Ok(())
    }

    fn touch_motion(&self, ev: TouchMotion, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.touch_motion.push(ev);
        Ok(())
    }

    fn touch_cancel(&self, ev: TouchCancel, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.touch_cancel.push(ev);
        Ok(())
    }

    fn tablet_pad_dial_delta(
        &self,
        _ev: TabletPadDialDelta,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tablet_pad_dial_frame(
        &self,
        ev: TabletPadDialFrame,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.tablet_pad_dial_frame.push(ev);
        Ok(())
    }
}
