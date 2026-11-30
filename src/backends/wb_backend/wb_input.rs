use crate::backend::AxisSource;
use crate::backend::BackendEvent;
use crate::backend::ButtonState;
use crate::backend::InputDevice;
use crate::backend::InputDeviceAccelProfile;
use crate::backend::InputDeviceCapability;
use crate::backend::InputDeviceClickMethod;
use crate::backend::InputDeviceId;
use crate::backend::InputDeviceScrollMethod;
use crate::backend::InputEvent;
use crate::backend::KeyState;
use crate::backend::ScrollAxis;
use crate::backend::TransformMatrix;
use crate::backends::wb_backend::WaylandBackend;
use crate::backends::wb_backend::WaylandOutput;
use crate::evdev::input_event_codes::InputEventCode;
use crate::fixed::Fixed;
use crate::globals::GlobalName;
use crate::ifs::wl_seat::KEYBOARD;
use crate::ifs::wl_seat::POINTER;
use crate::ifs::wl_seat::wl_keyboard::PRESSED as KEY_PRESSED;
use crate::ifs::wl_seat::wl_keyboard::RELEASED as KEY_RELEASED;
use crate::ifs::wl_seat::wl_pointer::CONTINUOUS;
use crate::ifs::wl_seat::wl_pointer::FINGER;
use crate::ifs::wl_seat::wl_pointer::PRESSED as BUTTON_PRESSED;
use crate::ifs::wl_seat::wl_pointer::PendingScroll;
use crate::object::Version;
use crate::utils::clonecell::CloneCell;
use crate::utils::liveness::Liveness;
use crate::utils::type_view::TypeView;
use crate::utils::type_view::TypeViewExt1;
use crate::utils::type_view::TypeViewExt2;
use crate::wire::WlKeyboardId;
use crate::wire::WlPointerId;
use crate::wire::WlSeat;
use crate::wire::WlSeatId;
use crate::wire::WlSurfaceId;
use crate::wire::wl_keyboard;
use crate::wire::wl_keyboard::WlKeyboardEventHandler;
use crate::wire::wl_pointer;
use crate::wire::wl_pointer::WlPointerEventHandler;
use crate::wire::wl_seat;
use crate::wire::wl_seat::WlSeatEventHandler;
use crate::wl_usr::usr_object::UsrObject;
use jay_proc::GetLiveness;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem;
use std::rc::Rc;
use uapi::c::dev_t;

pub mod wb_input_dfs_g_fuse;

impl WaylandBackend {
    pub fn add_seat(self: &Rc<Self>, name: GlobalName, version: u32) {
        if version < 5 {
            log::warn!("Ignoring wl_seat {name} with unsupported version {version}");
            return;
        }
        let version = Version(version.min(9));
        let seat = Rc::new(WaylandSeat {
            kb_id: self.state.input_device_ids.next(),
            mouse_id: self.state.input_device_ids.next(),
            backend: self.clone(),
            global: name,
            wl: self.bind(name, WlSeat, version),
            version,
            pointer: Cell::new(WlPointerId::NONE),
            keyboard: Cell::new(WlKeyboardId::NONE),
            pointer_output: Default::default(),
            pending_scroll: Default::default(),
            any_scroll_events: Default::default(),
            pressed_keys: Default::default(),
            announced: Default::default(),
            removed: Default::default(),
            kb_cb: Default::default(),
            mouse_cb: Default::default(),
            kb_events: Default::default(),
            mouse_events: Default::default(),
            kb_name: Default::default(),
            mouse_name: Default::default(),
            liveness: Default::default(),
        });
        self.con.add_object(seat.tv_wrap_rc_ref_clone::<SeatView>());
        self.seats.set(name, seat);
    }
}

#[derive(GetLiveness)]
pub struct WaylandSeat {
    kb_id: InputDeviceId,
    mouse_id: InputDeviceId,
    backend: Rc<WaylandBackend>,
    global: GlobalName,
    wl: WlSeatId,
    version: Version,
    pointer: Cell<WlPointerId>,
    keyboard: Cell<WlKeyboardId>,
    pointer_output: CloneCell<Option<Rc<WaylandOutput>>>,
    pending_scroll: PendingScroll,
    any_scroll_events: Cell<bool>,
    pressed_keys: RefCell<Vec<u32>>,
    announced: Cell<bool>,
    removed: Cell<bool>,
    kb_cb: CloneCell<Option<Rc<dyn Fn()>>>,
    mouse_cb: CloneCell<Option<Rc<dyn Fn()>>>,
    kb_events: RefCell<VecDeque<InputEvent>>,
    mouse_events: RefCell<VecDeque<InputEvent>>,
    kb_name: CloneCell<Option<Rc<String>>>,
    mouse_name: CloneCell<Option<Rc<String>>>,
    liveness: Liveness,
}

struct WaylandSeatKeyboardView;

struct WaylandSeatMouseView;

impl WaylandSeat {
    pub fn clear(&self) {
        self.kb_cb.take();
        self.mouse_cb.take();
        self.pointer_output.take();
    }

    fn kb_changed(&self) {
        if let Some(cb) = self.kb_cb.get() {
            cb();
        }
    }

    fn mouse_changed(&self) {
        if let Some(cb) = self.mouse_cb.get() {
            cb();
        }
    }

    fn mouse_event(&self, event: InputEvent) {
        self.mouse_events.borrow_mut().push_back(event);
        self.mouse_changed();
    }

    fn kb_event(&self, event: InputEvent) {
        self.kb_events.borrow_mut().push_back(event);
        self.kb_changed();
    }

    pub fn announce(self: &Rc<Self>) {
        if !self.backend.running.get() || self.kb_name.is_none() {
            return;
        }
        if self.announced.replace(true) {
            return;
        }
        let events = &self.backend.state.backend_events;
        events.push(BackendEvent::NewInputDevice(
            self.tv_wrap_rc_ref_clone::<WaylandSeatMouseView>(),
        ));
        events.push(BackendEvent::NewInputDevice(
            self.tv_wrap_rc_ref_clone::<WaylandSeatKeyboardView>(),
        ));
    }

    fn remove_pointer(&self) {
        if self.pointer.get().is_none() {
            return;
        }
        let con = &self.backend.con;
        con.remove_obj(self.tv_wrap_ref::<PointerView>());
        self.pointer.set(WlPointerId::NONE);
        self.pointer_output.take();
    }

    fn remove_keyboard(&self) {
        if self.keyboard.get().is_none() {
            return;
        }
        let con = &self.backend.con;
        con.remove_obj(self.tv_wrap_ref::<KeyboardView>());
        self.keyboard.set(WlKeyboardId::NONE);
        self.release_keys();
    }

    pub fn remove(&self) {
        self.removed.set(true);
        self.kb_changed();
        self.mouse_changed();
        self.remove_pointer();
        self.remove_keyboard();
        self.backend.con.remove_obj(self.tv_wrap_ref::<SeatView>());
    }

    fn handle_capabilities(self: &Rc<Self>, capabilities: u32) {
        let con = &self.backend.con;
        if capabilities & POINTER == 0 {
            self.remove_pointer();
        } else if self.pointer.get().is_none() {
            self.pointer.set(con.id());
            con.add_object(self.tv_wrap_rc_ref_clone::<PointerView>());
            con.request(wl_seat::GetPointer {
                self_id: self.wl,
                id: self.pointer.get(),
            });
        }
        if capabilities & KEYBOARD == 0 {
            self.remove_keyboard();
        } else if self.keyboard.get().is_none() {
            self.keyboard.set(con.id());
            con.add_object(self.tv_wrap_rc_ref_clone::<KeyboardView>());
            con.request(wl_seat::GetKeyboard {
                self_id: self.wl,
                id: self.keyboard.get(),
            });
        }
    }

    fn handle_name(self: &Rc<Self>, name: &str) {
        self.kb_name.set(Some(Rc::new(format!("{name}-keyboard"))));
        self.mouse_name.set(Some(Rc::new(format!("{name}-mouse"))));
        self.announce();
    }

    fn release_keys(&self) {
        let keys = mem::take(&mut *self.pressed_keys.borrow_mut());
        for key in keys {
            self.kb_event(InputEvent::Key {
                time_usec: self.backend.state.now_usec(),
                key,
                state: KeyState::Released,
            });
        }
    }

    fn handle_key(&self, key: u32, state: u32) {
        let state = match state {
            KEY_PRESSED => {
                self.pressed_keys.borrow_mut().push(key);
                KeyState::Pressed
            }
            KEY_RELEASED => {
                self.pressed_keys.borrow_mut().retain(|k| *k != key);
                KeyState::Released
            }
            _ => return,
        };
        self.kb_event(InputEvent::Key {
            time_usec: self.backend.state.now_usec(),
            key,
            state,
        });
    }

    fn position(&self, x: Fixed, y: Fixed) {
        let Some(output) = self.pointer_output.get() else {
            return;
        };
        let scale = output.scale.get().to_f64();
        self.mouse_event(InputEvent::ConnectorPosition {
            time_usec: self.backend.state.now_usec(),
            connector: output.id,
            x: Fixed::from_f64(x.to_f64() * scale),
            y: Fixed::from_f64(y.to_f64() * scale),
        });
    }

    fn handle_button(&self, button: u32, state: u32) {
        let state = match state {
            BUTTON_PRESSED => ButtonState::Pressed,
            _ => ButtonState::Released,
        };
        self.mouse_event(InputEvent::Button {
            time_usec: self.backend.state.now_usec(),
            button,
            state,
        });
    }

    fn scroll(&self) {
        let ps = &self.pending_scroll;
        if let Some(source) = ps.source.take() {
            let source = match source {
                FINGER => AxisSource::Finger,
                CONTINUOUS => AxisSource::Continuous,
                _ => AxisSource::Wheel,
            };
            self.mouse_event(InputEvent::AxisSource { source });
        }
        for axis in [ScrollAxis::Vertical, ScrollAxis::Horizontal] {
            let idx = axis as usize;
            let v120 = ps.v120[idx].take();
            let px = ps.px[idx].take();
            if let Some(dist) = v120 {
                self.mouse_event(InputEvent::Axis120 {
                    dist,
                    axis,
                    inverted: false,
                });
            } else if let Some(dist) = px {
                self.mouse_event(InputEvent::AxisPx {
                    dist: dist.to_f64(),
                    axis,
                    inverted: false,
                });
            }
            if ps.stop[idx].take() {
                self.mouse_event(InputEvent::AxisStop { axis });
            }
        }
        self.mouse_event(InputEvent::AxisFrame {
            time_usec: self.backend.state.now_usec(),
        });
    }
}

impl InputDevice for TypeView<WaylandSeat, WaylandSeatKeyboardView> {
    fn id(&self) -> InputDeviceId {
        self.kb_id
    }

    fn removed(&self) -> bool {
        self.removed.get()
    }

    fn event(&self) -> Option<InputEvent> {
        self.kb_events.borrow_mut().pop_front()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.kb_cb.set(Some(cb));
    }

    fn grab(&self, _grab: bool) {
        log::error!("Cannot grab wayland keyboard");
    }

    fn has_capability(&self, cap: InputDeviceCapability) -> bool {
        match cap {
            InputDeviceCapability::Keyboard => true,
            _ => false,
        }
    }

    fn set_left_handed(&self, left_handed: bool) {
        let _ = left_handed;
    }

    fn set_accel_profile(&self, profile: InputDeviceAccelProfile) {
        let _ = profile;
    }

    fn set_accel_speed(&self, speed: f64) {
        let _ = speed;
    }

    fn set_transform_matrix(&self, matrix: TransformMatrix) {
        let _ = matrix;
    }

    fn name(&self) -> Rc<String> {
        self.kb_name.get().unwrap_or_default()
    }

    fn dev_t(&self) -> Option<dev_t> {
        None
    }

    fn set_tap_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_drag_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_drag_lock_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_natural_scrolling_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_click_method(&self, method: InputDeviceClickMethod) {
        let _ = method;
    }

    fn set_middle_button_emulation_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_scroll_method(&self, method: InputDeviceScrollMethod) {
        let _ = method;
    }

    fn set_scroll_button(&self, button: Option<InputEventCode>) {
        let _ = button;
    }

    fn set_scroll_button_lock(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_disable_while_typing(&self, enabled: bool) {
        let _ = enabled;
    }
}

impl InputDevice for TypeView<WaylandSeat, WaylandSeatMouseView> {
    fn id(&self) -> InputDeviceId {
        self.mouse_id
    }

    fn removed(&self) -> bool {
        self.removed.get()
    }

    fn event(&self) -> Option<InputEvent> {
        self.mouse_events.borrow_mut().pop_front()
    }

    fn on_change(&self, cb: Rc<dyn Fn()>) {
        self.mouse_cb.set(Some(cb));
    }

    fn grab(&self, _grab: bool) {
        log::error!("Cannot grab wayland mouse");
    }

    fn has_capability(&self, cap: InputDeviceCapability) -> bool {
        match cap {
            InputDeviceCapability::Pointer => true,
            _ => false,
        }
    }

    fn set_left_handed(&self, left_handed: bool) {
        let _ = left_handed;
    }

    fn set_accel_profile(&self, profile: InputDeviceAccelProfile) {
        let _ = profile;
    }

    fn set_accel_speed(&self, speed: f64) {
        let _ = speed;
    }

    fn set_transform_matrix(&self, matrix: TransformMatrix) {
        let _ = matrix;
    }

    fn name(&self) -> Rc<String> {
        self.mouse_name.get().unwrap_or_default()
    }

    fn dev_t(&self) -> Option<dev_t> {
        None
    }

    fn set_tap_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_drag_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_drag_lock_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_natural_scrolling_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_click_method(&self, method: InputDeviceClickMethod) {
        let _ = method;
    }

    fn set_middle_button_emulation_enabled(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_scroll_method(&self, method: InputDeviceScrollMethod) {
        let _ = method;
    }

    fn set_scroll_button(&self, button: Option<InputEventCode>) {
        let _ = button;
    }

    fn set_scroll_button_lock(&self, enabled: bool) {
        let _ = enabled;
    }

    fn set_disable_while_typing(&self, enabled: bool) {
        let _ = enabled;
    }
}

pub struct SeatView;

impl WlSeatEventHandler for TypeView<WaylandSeat, SeatView> {
    type Error = !;

    fn capabilities(&self, ev: wl_seat::Capabilities, slf: &Rc<Self>) -> Result<(), Self::Error> {
        slf.tv_unwrap_rc_ref().handle_capabilities(ev.capabilities);
        Ok(())
    }

    fn name(&self, ev: wl_seat::Name<'_>, slf: &Rc<Self>) -> Result<(), Self::Error> {
        slf.tv_unwrap_rc_ref().handle_name(ev.name);
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandSeat, SeatView> = WlSeat;
    id = self.wl;
    version = self.version;
}

impl UsrObject for TypeView<WaylandSeat, SeatView> {
    fn destroy(&self) {
        self.backend
            .con
            .request(wl_seat::Release { self_id: self.wl });
    }
}

pub struct PointerView;

impl WlPointerEventHandler for TypeView<WaylandSeat, PointerView> {
    type Error = !;

    fn enter(&self, ev: wl_pointer::Enter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.backend.con.request(wl_pointer::SetCursor {
            self_id: self.pointer.get(),
            serial: ev.serial,
            surface: WlSurfaceId::NONE,
            hotspot_x: 0,
            hotspot_y: 0,
        });
        self.pointer_output
            .set(self.backend.outputs.get(&ev.surface));
        self.position(ev.surface_x, ev.surface_y);
        Ok(())
    }

    fn leave(&self, _ev: wl_pointer::Leave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pointer_output.take();
        Ok(())
    }

    fn motion(&self, ev: wl_pointer::Motion, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.position(ev.surface_x, ev.surface_y);
        Ok(())
    }

    fn button(&self, ev: wl_pointer::Button, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.handle_button(ev.button, ev.state);
        Ok(())
    }

    fn axis(&self, ev: wl_pointer::Axis, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if let Some(px) = self.pending_scroll.px.get(ev.axis as usize) {
            px.set(Some(ev.value));
        }
        self.any_scroll_events.set(true);
        Ok(())
    }

    fn frame(&self, _ev: wl_pointer::Frame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if self.any_scroll_events.take() {
            self.scroll();
        }
        Ok(())
    }

    fn axis_source(&self, ev: wl_pointer::AxisSource, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending_scroll.source.set(Some(ev.axis_source));
        self.any_scroll_events.set(true);
        Ok(())
    }

    fn axis_stop(&self, ev: wl_pointer::AxisStop, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if let Some(stop) = self.pending_scroll.stop.get(ev.axis as usize) {
            stop.set(true);
        }
        self.any_scroll_events.set(true);
        Ok(())
    }

    fn axis_discrete(
        &self,
        _ev: wl_pointer::AxisDiscrete,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.any_scroll_events.set(true);
        Ok(())
    }

    fn axis_value120(
        &self,
        ev: wl_pointer::AxisValue120,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        if let Some(v120) = self.pending_scroll.v120.get(ev.axis as usize) {
            v120.set(Some(ev.value120));
        }
        self.any_scroll_events.set(true);
        Ok(())
    }

    fn axis_relative_direction(
        &self,
        _ev: wl_pointer::AxisRelativeDirection,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn warp(&self, ev: wl_pointer::Warp, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.position(ev.surface_x, ev.surface_y);
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandSeat, PointerView> = WlPointer;
    id = self.pointer.get();
    version = self.version;
}

impl UsrObject for TypeView<WaylandSeat, PointerView> {
    fn destroy(&self) {
        self.backend.con.request(wl_pointer::Release {
            self_id: self.pointer.get(),
        });
    }
}

struct KeyboardView;

impl WlKeyboardEventHandler for TypeView<WaylandSeat, KeyboardView> {
    type Error = !;

    fn keymap(&self, _ev: wl_keyboard::Keymap, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn enter(&self, _ev: wl_keyboard::Enter<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn leave(&self, _ev: wl_keyboard::Leave, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.release_keys();
        Ok(())
    }

    fn key(&self, ev: wl_keyboard::Key, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.handle_key(ev.key, ev.state);
        Ok(())
    }

    fn modifiers(&self, _ev: wl_keyboard::Modifiers, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn repeat_info(
        &self,
        _ev: wl_keyboard::RepeatInfo,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

usr_object_base! {
    self = TypeView<WaylandSeat, KeyboardView> = WlKeyboard;
    id = self.keyboard.get();
    version = self.version;
}

impl UsrObject for TypeView<WaylandSeat, KeyboardView> {
    fn destroy(&self) {
        self.backend.con.request(wl_keyboard::Release {
            self_id: self.keyboard.get(),
        });
    }
}
