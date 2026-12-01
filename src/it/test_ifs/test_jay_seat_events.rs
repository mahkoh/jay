use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::wire::JaySeatEventsId;
use crate::wire::jay_seat_events::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

pub struct TestJaySeatEvents {
    pub id: JaySeatEventsId,
    pub events: RefCell<VecDeque<TestSeatEvent>>,
}

impl TestClient {
    pub fn seat_events(&self) -> Rc<TestJaySeatEvents> {
        let id = self.client.send_jay_compositor_seat_events();
        let slf = Rc::new(TestJaySeatEvents {
            id,
            events: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

pub trait TestSeatEventType: Sized {
    const NAME: &'static str;

    fn from_event(ev: TestSeatEvent) -> Option<Self>;
}

impl TestJaySeatEvents {
    pub fn next<T: TestSeatEventType>(&self) -> TestResult<T> {
        let Some(ev) = self.events.borrow_mut().pop_front() else {
            bail!("Expected {} but there are no events", T::NAME);
        };
        let name = ev.name();
        match T::from_event(ev) {
            Some(ev) => Ok(ev),
            None => bail!("Expected {} but got {}", T::NAME, name),
        }
    }

    pub fn none(&self) -> TestResult {
        if let Some(ev) = self.events.borrow().front() {
            bail!("Unexpected event {}", ev.name());
        }
        Ok(())
    }
}

macro_rules! events {
    ($($method:ident: $ty:ident,)*) => {
        pub enum TestSeatEvent {
            $($ty($ty),)*
        }

        impl TestSeatEvent {
            fn name(&self) -> &'static str {
                match self {
                    $(Self::$ty(_) => stringify!($ty),)*
                }
            }
        }

        $(
            impl TestSeatEventType for $ty {
                const NAME: &'static str = stringify!($ty);

                fn from_event(ev: TestSeatEvent) -> Option<Self> {
                    match ev {
                        TestSeatEvent::$ty(ev) => Some(ev),
                        _ => None,
                    }
                }
            }
        )*

        impl JaySeatEventsEventHandler for TestJaySeatEvents {
            type Error = TestErrorError;

            $(
                fn $method(&self, ev: $ty, _slf: &Rc<Self>) -> Result<(), Self::Error> {
                    self.events.borrow_mut().push_back(TestSeatEvent::$ty(ev));
                    Ok(())
                }
            )*
        }
    };
}

events! {
    key: Key,
    pointer_abs: PointerAbs,
    pointer_rel: PointerRel,
    button: Button,
    unused: Unused,
    axis_source: AxisSource,
    axis_px: AxisPx,
    axis_stop: AxisStop,
    axis_120: Axis120,
    axis_frame: AxisFrame,
    modifiers: Modifiers,
    axis_inverted: AxisInverted,
    swipe_begin: SwipeBegin,
    swipe_update: SwipeUpdate,
    swipe_end: SwipeEnd,
    pinch_begin: PinchBegin,
    pinch_update: PinchUpdate,
    pinch_end: PinchEnd,
    hold_begin: HoldBegin,
    hold_end: HoldEnd,
    switch_event: SwitchEvent,
    tablet_tool_proximity_in: TabletToolProximityIn,
    tablet_tool_proximity_out: TabletToolProximityOut,
    tablet_tool_down: TabletToolDown,
    tablet_tool_up: TabletToolUp,
    tablet_tool_motion: TabletToolMotion,
    tablet_tool_pressure: TabletToolPressure,
    tablet_tool_distance: TabletToolDistance,
    tablet_tool_tilt: TabletToolTilt,
    tablet_tool_rotation: TabletToolRotation,
    tablet_tool_slider: TabletToolSlider,
    tablet_tool_wheel: TabletToolWheel,
    tablet_tool_button: TabletToolButton,
    tablet_tool_frame: TabletToolFrame,
    tablet_pad_mode_switch: TabletPadModeSwitch,
    tablet_pad_button: TabletPadButton,
    tablet_pad_strip_source: TabletPadStripSource,
    tablet_pad_strip_position: TabletPadStripPosition,
    tablet_pad_strip_stop: TabletPadStripStop,
    tablet_pad_strip_frame: TabletPadStripFrame,
    tablet_pad_ring_source: TabletPadRingSource,
    tablet_pad_ring_angle: TabletPadRingAngle,
    tablet_pad_ring_stop: TabletPadRingStop,
    tablet_pad_ring_frame: TabletPadRingFrame,
    touch_down: TouchDown,
    touch_up: TouchUp,
    touch_motion: TouchMotion,
    touch_cancel: TouchCancel,
    tablet_pad_dial_delta: TabletPadDialDelta,
    tablet_pad_dial_frame: TabletPadDialFrame,
}

synthetic_event_handler!(TestJaySeatEvents);
