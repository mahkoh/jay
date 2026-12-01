use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::wire::JayCompositorId;
use crate::wire::JayRandrId;
use crate::wire::jay_compositor::GetRandr;
use crate::wire::jay_randr::*;
use std::cell::RefCell;
use std::mem;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum TestJayRandrEvent {
    Global {
        default_gfx_api: String,
    },
    DrmDevice {
        id: u64,
        syspath: String,
        vendor: u32,
        vendor_name: String,
        model: u32,
        model_name: String,
        devnode: String,
        gfx_api: String,
        render_device: bool,
    },
    Connector {
        id: u64,
        drm_device: u64,
        name: String,
        enabled: bool,
    },
    Output {
        scale: u32,
        width: i32,
        height: i32,
        x: i32,
        y: i32,
        transform: i32,
        manufacturer: String,
        product: String,
        serial_number: String,
        width_mm: i32,
        height_mm: i32,
    },
    Mode {
        width: i32,
        height: i32,
        refresh_rate_millihz: u32,
        current: bool,
    },
    Error {
        msg: String,
    },
    NonDesktopOutput {
        manufacturer: String,
        product: String,
        serial_number: String,
        width_mm: i32,
        height_mm: i32,
    },
    VrrState {
        capable: bool,
        enabled: bool,
        mode: u32,
    },
    VrrCursorHz {
        hz: f64,
    },
    TearingState {
        mode: u32,
    },
    FbFormat {
        name: String,
        current: bool,
    },
    FlipMargin {
        margin_ns: u64,
    },
    SupportedColorSpace {
        color_space: String,
    },
    CurrentColorSpace {
        color_space: String,
    },
    SupportedEotf {
        eotf: String,
    },
    CurrentEotf {
        eotf: String,
    },
    BrightnessRange {
        min: f64,
        max: f64,
        max_fall: f64,
    },
    Brightness {
        lux: f64,
    },
    BlendSpace {
        blend_space: String,
    },
    NativeGamut {
        r_x: f64,
        r_y: f64,
        g_x: f64,
        g_y: f64,
        b_x: f64,
        b_y: f64,
        w_x: f64,
        w_y: f64,
    },
    UseNativeGamut,
    ArbitraryModes,
    ScalingFilter {
        scaling_filter: u32,
    },
    PlaneColorPipelines {
        enabled: bool,
        supported: bool,
    },
}

pub struct TestJayRandr {
    pub id: JayRandrId,
    pub client: Rc<Client>,
    pub events: RefCell<Vec<TestJayRandrEvent>>,
}

impl TestClient {
    pub fn get_randr(&self) -> Rc<TestJayRandr> {
        let id = self.client.send_jay_compositor_get_randr();
        self.create_test_jay_randr(id)
    }

    pub fn get_randr_with_version(&self, version: u32) -> Rc<TestJayRandr> {
        let info = self.client.state.globals.singletons[Singleton::JayCompositor];
        let compositor: JayCompositorId =
            self.client
                .bind_global(info.name, Singleton::JayCompositor.interface(), version);
        let id = self.client.new_synthetic_id();
        self.client.request(GetRandr {
            self_id: compositor,
            id,
        });
        self.create_test_jay_randr(id)
    }

    fn create_test_jay_randr(&self, id: JayRandrId) -> Rc<TestJayRandr> {
        let slf = Rc::new(TestJayRandr {
            id,
            client: self.client.clone(),
            events: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestJayRandr {
    pub fn take_events(&self) -> Vec<TestJayRandrEvent> {
        mem::take(&mut *self.events.borrow_mut())
    }

    pub fn destroy(&self) {
        self.client.request(Destroy { self_id: self.id });
    }

    pub fn get(&self) {
        self.client.request(Get { self_id: self.id });
    }

    pub fn set_api(&self, dev: &str, api: &str) {
        self.client.request(SetApi {
            self_id: self.id,
            dev,
            api,
        });
    }

    pub fn make_render_device(&self, dev: &str) {
        self.client.request(MakeRenderDevice {
            self_id: self.id,
            dev,
        });
    }

    pub fn set_direct_scanout(&self, dev: &str, enabled: bool) {
        self.client.request(SetDirectScanout {
            self_id: self.id,
            dev,
            enabled,
        });
    }

    pub fn set_transform(&self, output: &str, transform: i32) {
        self.client.request(SetTransform {
            self_id: self.id,
            output,
            transform,
        });
    }

    pub fn set_scale(&self, output: &str, scale: u32) {
        self.client.request(SetScale {
            self_id: self.id,
            output,
            scale,
        });
    }

    pub fn set_mode(&self, output: &str, width: i32, height: i32, refresh_rate_millihz: u32) {
        self.client.request(SetMode {
            self_id: self.id,
            output,
            width,
            height,
            refresh_rate_millihz,
        });
    }

    pub fn set_position(&self, output: &str, x: i32, y: i32) {
        self.client.request(SetPosition {
            self_id: self.id,
            output,
            x,
            y,
        });
    }

    pub fn set_enabled(&self, output: &str, enabled: bool) {
        self.client.request(SetEnabled {
            self_id: self.id,
            output,
            enabled,
        });
    }

    pub fn set_non_desktop(&self, output: &str, non_desktop: u32) {
        self.client.request(SetNonDesktop {
            self_id: self.id,
            output,
            non_desktop,
        });
    }

    pub fn set_vrr_mode(&self, output: &str, mode: u32) {
        self.client.request(SetVrrMode {
            self_id: self.id,
            output,
            mode,
        });
    }

    pub fn set_vrr_cursor_hz(&self, output: &str, hz: f64) {
        self.client.request(SetVrrCursorHz {
            self_id: self.id,
            output,
            hz,
        });
    }

    pub fn set_tearing_mode(&self, output: &str, mode: u32) {
        self.client.request(SetTearingMode {
            self_id: self.id,
            output,
            mode,
        });
    }

    pub fn set_fb_format(&self, output: &str, format: &str) {
        self.client.request(SetFbFormat {
            self_id: self.id,
            output,
            format,
        });
    }

    pub fn set_flip_margin(&self, dev: &str, margin_ns: u64) {
        self.client.request(SetFlipMargin {
            self_id: self.id,
            dev,
            margin_ns,
        });
    }

    pub fn set_colors(&self, output: &str, color_space: &str, eotf: &str) {
        self.client.request(SetColors {
            self_id: self.id,
            output,
            color_space,
            eotf,
        });
    }

    pub fn set_brightness(&self, output: &str, lux: f64) {
        self.client.request(SetBrightness {
            self_id: self.id,
            output,
            lux,
        });
    }

    pub fn unset_brightness(&self, output: &str) {
        self.client.request(UnsetBrightness {
            self_id: self.id,
            output,
        });
    }

    pub fn set_blend_space(&self, output: &str, blend_space: &str) {
        self.client.request(SetBlendSpace {
            self_id: self.id,
            output,
            blend_space,
        });
    }

    pub fn set_use_native_gamut(&self, output: &str, use_native_gamut: bool) {
        self.client.request(SetUseNativeGamut {
            self_id: self.id,
            output,
            use_native_gamut,
        });
    }

    pub fn create_virtual_output(&self, name: &str) {
        self.client.request(CreateVirtualOutput {
            self_id: self.id,
            name,
        });
    }

    pub fn remove_virtual_output(&self, name: &str) {
        self.client.request(RemoveVirtualOutput {
            self_id: self.id,
            name,
        });
    }

    pub fn set_scaling_filter(&self, output: &str, scaling_filter: u32) {
        self.client.request(SetScalingFilter {
            self_id: self.id,
            output,
            scaling_filter,
        });
    }

    pub fn set_plane_color_pipelines(&self, dev: &str, enabled: bool) {
        self.client.request(SetPlaneColorPipelines {
            self_id: self.id,
            dev,
            enabled,
        });
    }

    fn push(&self, ev: TestJayRandrEvent) -> Result<(), TestErrorError> {
        self.events.borrow_mut().push(ev);
        Ok(())
    }
}

synthetic_event_handler!(TestJayRandr);

impl JayRandrEventHandler for TestJayRandr {
    type Error = TestErrorError;

    fn global(&self, ev: Global<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::Global {
            default_gfx_api: ev.default_gfx_api.to_string(),
        })
    }

    fn drm_device(&self, ev: DrmDevice<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::DrmDevice {
            id: ev.id,
            syspath: ev.syspath.to_string(),
            vendor: ev.vendor,
            vendor_name: ev.vendor_name.to_string(),
            model: ev.model,
            model_name: ev.model_name.to_string(),
            devnode: ev.devnode.to_string(),
            gfx_api: ev.gfx_api.to_string(),
            render_device: ev.render_device,
        })
    }

    fn connector(&self, ev: Connector<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::Connector {
            id: ev.id,
            drm_device: ev.drm_device,
            name: ev.name.to_string(),
            enabled: ev.enabled,
        })
    }

    fn output(&self, ev: Output<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::Output {
            scale: ev.scale,
            width: ev.width,
            height: ev.height,
            x: ev.x,
            y: ev.y,
            transform: ev.transform,
            manufacturer: ev.manufacturer.to_string(),
            product: ev.product.to_string(),
            serial_number: ev.serial_number.to_string(),
            width_mm: ev.width_mm,
            height_mm: ev.height_mm,
        })
    }

    fn mode(&self, ev: Mode, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::Mode {
            width: ev.width,
            height: ev.height,
            refresh_rate_millihz: ev.refresh_rate_millihz,
            current: ev.current,
        })
    }

    fn error(&self, ev: Error<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::Error {
            msg: ev.msg.to_string(),
        })
    }

    fn non_desktop_output(
        &self,
        ev: NonDesktopOutput<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::NonDesktopOutput {
            manufacturer: ev.manufacturer.to_string(),
            product: ev.product.to_string(),
            serial_number: ev.serial_number.to_string(),
            width_mm: ev.width_mm,
            height_mm: ev.height_mm,
        })
    }

    fn vrr_state(&self, ev: VrrState, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::VrrState {
            capable: ev.capable,
            enabled: ev.enabled,
            mode: ev.mode,
        })
    }

    fn vrr_cursor_hz(&self, ev: VrrCursorHz, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::VrrCursorHz { hz: ev.hz })
    }

    fn tearing_state(&self, ev: TearingState, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::TearingState { mode: ev.mode })
    }

    fn fb_format(&self, ev: FbFormat<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::FbFormat {
            name: ev.name.to_string(),
            current: ev.current,
        })
    }

    fn flip_margin(&self, ev: FlipMargin, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::FlipMargin {
            margin_ns: ev.margin_ns,
        })
    }

    fn supported_color_space(
        &self,
        ev: SupportedColorSpace<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::SupportedColorSpace {
            color_space: ev.color_space.to_string(),
        })
    }

    fn current_color_space(
        &self,
        ev: CurrentColorSpace<'_>,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::CurrentColorSpace {
            color_space: ev.color_space.to_string(),
        })
    }

    fn supported_eotf(&self, ev: SupportedEotf<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::SupportedEotf {
            eotf: ev.eotf.to_string(),
        })
    }

    fn current_eotf(&self, ev: CurrentEotf<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::CurrentEotf {
            eotf: ev.eotf.to_string(),
        })
    }

    fn brightness_range(&self, ev: BrightnessRange, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::BrightnessRange {
            min: ev.min,
            max: ev.max,
            max_fall: ev.max_fall,
        })
    }

    fn brightness(&self, ev: Brightness, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::Brightness { lux: ev.lux })
    }

    fn blend_space(&self, ev: BlendSpace<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::BlendSpace {
            blend_space: ev.blend_space.to_string(),
        })
    }

    fn native_gamut(&self, ev: NativeGamut, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::NativeGamut {
            r_x: ev.r_x,
            r_y: ev.r_y,
            g_x: ev.g_x,
            g_y: ev.g_y,
            b_x: ev.b_x,
            b_y: ev.b_y,
            w_x: ev.w_x,
            w_y: ev.w_y,
        })
    }

    fn use_native_gamut(&self, _ev: UseNativeGamut, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::UseNativeGamut)
    }

    fn arbitrary_modes(&self, _ev: ArbitraryModes, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::ArbitraryModes)
    }

    fn scaling_filter(&self, ev: ScalingFilter, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::ScalingFilter {
            scaling_filter: ev.scaling_filter,
        })
    }

    fn plane_color_pipelines(
        &self,
        ev: PlaneColorPipelines,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayRandrEvent::PlaneColorPipelines {
            enabled: ev.enabled,
            supported: ev.supported,
        })
    }
}
