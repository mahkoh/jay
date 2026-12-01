use crate::format::XRGB8888;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_mem::TestMem;
use crate::video::LINEAR_MODIFIER;
use crate::wire::JayCompositor;
use crate::wire::JayCompositorId;
use crate::wire::JayScreencastId;
use crate::wire::WlBufferId;
use crate::wire::jay_compositor::CreateScreencast;
use crate::wire::jay_screencast::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TestJayScreencastEvent {
    Plane {
        offset: u32,
        stride: u32,
    },
    Buffer {
        format: u32,
        modifier: u64,
        width: i32,
        height: i32,
    },
    BuffersDone {
        serial: u32,
    },
    Ready {
        idx: u32,
    },
    Destroyed,
    MissedFrame,
    ConfigOutput {
        linear_id: u32,
    },
    ConfigAllowAllWorkspaces {
        allow_all: bool,
    },
    ConfigAllowWorkspace {
        linear_id: u32,
    },
    ConfigUseLinearBuffers {
        use_linear: bool,
    },
    ConfigRunning {
        running: bool,
    },
    ConfigDone {
        serial: u32,
    },
    ConfigSize {
        width: i32,
        height: i32,
    },
}

pub struct TestDmabufBuffer {
    pub id: WlBufferId,
    pub _mem: Rc<TestMem>,
}

pub struct TestJayScreencast {
    pub id: JayScreencastId,
    pub events: RefCell<Vec<TestJayScreencastEvent>>,
}

impl TestJayScreencast {
    pub fn take(&self) -> Vec<TestJayScreencastEvent> {
        self.events.take()
    }

    fn push(&self, event: TestJayScreencastEvent) -> Result<(), TestErrorError> {
        self.events.borrow_mut().push(event);
        Ok(())
    }
}

impl TestClient {
    pub fn create_jay_screencast(&self) -> Rc<TestJayScreencast> {
        let id = self.client.send_jay_compositor_create_screencast();
        self.wrap_jay_screencast(id)
    }

    pub fn create_jay_screencast_with_version(&self, version: u32) -> Rc<TestJayScreencast> {
        let name = self.client.state.globals.singletons[Singleton::JayCompositor].name;
        let compositor: JayCompositorId = self.client.bind_global(name, JayCompositor, version);
        let id = self.client.new_synthetic_id();
        self.client.request(CreateScreencast {
            self_id: compositor,
            id,
        });
        self.wrap_jay_screencast(id)
    }

    pub fn create_dmabuf_buffer(&self, width: i32, height: i32) -> TestResult<TestDmabufBuffer> {
        let mem = TestMem::new((width * height * 4) as usize)?;
        let params = self.client.send_zwp_linux_dmabuf_v1_create_params();
        self.client.send_zwp_linux_buffer_params_v1_add(
            params,
            &mem.fd,
            0,
            0,
            (width * 4) as u32,
            LINEAR_MODIFIER,
        );
        let id = self.client.send_zwp_linux_buffer_params_v1_create_immed(
            params,
            width,
            height,
            XRGB8888.drm,
            0,
        );
        Ok(TestDmabufBuffer { id, _mem: mem })
    }

    fn wrap_jay_screencast(&self, id: JayScreencastId) -> Rc<TestJayScreencast> {
        let sc = Rc::new(TestJayScreencast {
            id,
            events: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &sc);
        sc
    }
}

synthetic_event_handler!(TestJayScreencast);

impl JayScreencastEventHandler for TestJayScreencast {
    type Error = TestErrorError;

    fn plane(&self, ev: Plane, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::Plane {
            offset: ev.offset,
            stride: ev.stride,
        })
    }

    fn buffer(&self, ev: Buffer, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::Buffer {
            format: ev.format,
            modifier: ev.modifier,
            width: ev.width,
            height: ev.height,
        })
    }

    fn buffers_done(&self, ev: BuffersDone, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::BuffersDone { serial: ev.serial })
    }

    fn ready(&self, ev: Ready, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::Ready { idx: ev.idx })
    }

    fn destroyed(&self, _ev: Destroyed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::Destroyed)
    }

    fn missed_frame(&self, _ev: MissedFrame, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::MissedFrame)
    }

    fn config_output(&self, ev: ConfigOutput, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigOutput {
            linear_id: ev.linear_id,
        })
    }

    fn config_allow_all_workspaces(
        &self,
        ev: ConfigAllowAllWorkspaces,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigAllowAllWorkspaces {
            allow_all: ev.allow_all,
        })
    }

    fn config_allow_workspace(
        &self,
        ev: ConfigAllowWorkspace,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigAllowWorkspace {
            linear_id: ev.linear_id,
        })
    }

    fn config_use_linear_buffers(
        &self,
        ev: ConfigUseLinearBuffers,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigUseLinearBuffers {
            use_linear: ev.use_linear,
        })
    }

    fn config_running(&self, ev: ConfigRunning, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigRunning {
            running: ev.running,
        })
    }

    fn config_done(&self, ev: ConfigDone, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigDone { serial: ev.serial })
    }

    fn config_size(&self, ev: ConfigSize, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.push(TestJayScreencastEvent::ConfigSize {
            width: ev.width,
            height: ev.height,
        })
    }
}
