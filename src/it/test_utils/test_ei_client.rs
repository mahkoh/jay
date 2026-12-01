use crate::ei::ei_client::EiClient;
use crate::ei::ei_client::EiEventFormatter;
use crate::ei::ei_client::EiRequestParser;
use crate::ei::ei_object::EiInterface;
use crate::ei::ei_object::EiObjectId;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::utils::buffd::BufFdError;
use crate::utils::buffd::BufFdIn;
use crate::utils::buffd::BufFdOut;
use crate::utils::buffd::EiMsgFormatter;
use crate::utils::buffd::EiMsgParser;
use crate::utils::buffd::OutBuffer;
use crate::wire_ei;
use crate::wire_ei::EiCallbackId;
use crate::wire_ei::EiConnectionId;
use crate::wire_ei::EiDeviceId;
use crate::wire_ei::EiHandshakeId;
use crate::wire_ei::EiSeatId;
use crate::wire_ei::ei_callback;
use crate::wire_ei::ei_connection;
use crate::wire_ei::ei_device;
use crate::wire_ei::ei_handshake;
use crate::wire_ei::ei_keyboard;
use crate::wire_ei::ei_seat;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::fmt;
use std::fmt::Debug;
use std::rc::Rc;
use std::rc::Weak;
use uapi::OwnedFd;
use uapi::c;

pub const EI_CONTEXT_RECEIVER: u32 = 1;
pub const EI_CONTEXT_SENDER: u32 = 2;

pub const EI_HANDSHAKE: EiHandshakeId = EiHandshakeId::from_raw(0);

pub const EI_ALL_VERSIONS: &[(&str, u32)] = &[
    ("ei_button", 1),
    ("ei_callback", 1),
    ("ei_connection", 1),
    ("ei_device", 2),
    ("ei_keyboard", 1),
    ("ei_pingpong", 1),
    ("ei_pointer", 1),
    ("ei_pointer_absolute", 1),
    ("ei_scroll", 1),
    ("ei_seat", 1),
    ("ei_touchscreen", 1),
];

const INTERFACES: &[EiInterface] = &[
    wire_ei::EiButton,
    wire_ei::EiCallback,
    wire_ei::EiConnection,
    wire_ei::EiDevice,
    wire_ei::EiHandshake,
    wire_ei::EiKeyboard,
    wire_ei::EiPingpong,
    wire_ei::EiPointer,
    wire_ei::EiPointerAbsolute,
    wire_ei::EiScroll,
    wire_ei::EiSeat,
    wire_ei::EiTouchscreen,
];

pub struct TestEiMsg {
    pub id: EiObjectId,
    pub interface: EiInterface,
    pub opcode: u32,
    pub data: Vec<u32>,
    pub fd: Option<Rc<OwnedFd>>,
}

impl Debug for TestEiMsg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}@{:x}.{} {:?}",
            self.interface.name(),
            self.id,
            self.opcode,
            self.data,
        )
    }
}

pub struct TestEiSeat {
    pub id: EiSeatId,
    pub version: u32,
    pub name: String,
    pub capabilities: Vec<(String, u64)>,
}

pub struct TestEiInterface {
    pub id: EiObjectId,
    pub name: String,
    pub version: u32,
}

#[derive(Debug, PartialEq)]
pub struct TestEiRegion {
    pub mapping_id: Option<String>,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

pub struct TestEiKeymap {
    pub keymap_type: u32,
    pub size: u32,
    pub fd: Rc<OwnedFd>,
}

impl TestEiKeymap {
    pub fn read(&self) -> TestResult<String> {
        let mut buf = vec![0u8; self.size as usize];
        let n = uapi::pread(self.fd.raw(), &mut buf[..], 0)
            .with_context(|| "Could not read the keymap")?;
        tassert_eq!(n.len(), buf.len());
        let keymap = std::str::from_utf8(&buf)?;
        Ok(keymap.trim_end_matches('\0').to_string())
    }
}

#[derive(Debug, PartialEq)]
pub struct TestEiModifiers {
    pub depressed: u32,
    pub locked: u32,
    pub latched: u32,
    pub group: u32,
}

pub struct TestEiDevice {
    pub id: EiDeviceId,
    pub version: u32,
    pub device_type: u32,
    pub interfaces: Vec<TestEiInterface>,
    pub regions: Vec<TestEiRegion>,
    pub keymap: Option<TestEiKeymap>,
    pub start_emulating: Option<u32>,
    pub modifiers: Option<TestEiModifiers>,
}

impl TestEiDevice {
    pub fn interface_names(&self) -> Vec<&str> {
        self.interfaces.iter().map(|i| &*i.name).collect()
    }

    pub fn get<T: From<EiObjectId>>(&self, name: &str) -> TestResult<T> {
        for i in &self.interfaces {
            if i.name == name {
                return Ok(i.id.into());
            }
        }
        bail!("Device has no {} interface", name)
    }

    pub fn forget(&mut self, name: &str) {
        self.interfaces.retain(|i| i.name != name);
    }
}

pub struct TestEiClient {
    pub run: Rc<TestRun>,
    pub server: Option<Weak<EiClient>>,
    pub socket: Rc<OwnedFd>,
    input: BufFdIn,
    output: BufFdOut,
    out_buf: OutBuffer,
    next_id: u64,
    objects: HashMap<u64, EiInterface>,
    pub events: VecDeque<TestEiMsg>,
    pub connection: EiConnectionId,
    pub interface_versions: Vec<(String, u32)>,
}

impl TestEiClient {
    pub fn new(run: &Rc<TestRun>) -> TestResult<Self> {
        Self::new2(run, None)
    }

    pub fn new2(run: &Rc<TestRun>, send_buffer_size: Option<c::c_int>) -> TestResult<Self> {
        let (server, client) = uapi::socketpair(c::AF_UNIX, c::SOCK_STREAM | c::SOCK_CLOEXEC, 0)
            .with_context(|| "Could not create a socketpair")?;
        if let Some(size) = send_buffer_size {
            uapi::setsockopt(server.raw(), c::SOL_SOCKET, c::SO_SNDBUF, &size)
                .with_context(|| "Could not set the send buffer size")?;
            uapi::setsockopt(client.raw(), c::SOL_SOCKET, c::SO_RCVBUF, &size)
                .with_context(|| "Could not set the receive buffer size")?;
        }
        let server = run.state.ei_clients.spawn2(
            &run.state,
            Rc::new(server),
            None,
            Some("ei-test".to_string()),
        );
        let mut slf = Self::from_socket(run, Rc::new(client));
        slf.server = Some(Rc::downgrade(&server));
        Ok(slf)
    }

    pub fn from_socket(run: &Rc<TestRun>, socket: Rc<OwnedFd>) -> Self {
        let mut objects = HashMap::new();
        objects.insert(0, wire_ei::EiHandshake);
        Self {
            run: run.clone(),
            server: None,
            input: BufFdIn::new(&socket, &run.state.ring),
            output: BufFdOut::new(&socket, &run.state.ring),
            socket,
            out_buf: Default::default(),
            next_id: 1,
            objects,
            events: Default::default(),
            connection: EiConnectionId::from_raw(0),
            interface_versions: Default::default(),
        }
    }

    pub async fn connect(run: &Rc<TestRun>, context: u32) -> TestResult<Self> {
        let mut slf = Self::new(run)?;
        slf.handshake(context, EI_ALL_VERSIONS).await?;
        Ok(slf)
    }

    pub fn server_alive(&self) -> bool {
        match &self.server {
            Some(s) => s.strong_count() > 0,
            None => false,
        }
    }

    pub fn new_id<T: From<EiObjectId>>(&mut self, interface: EiInterface) -> T {
        let id = self.next_id;
        self.next_id += 1;
        self.objects.insert(id, interface);
        EiObjectId::from_raw(id).into()
    }

    pub fn send<T: EiEventFormatter>(&mut self, msg: T) {
        let mut fds = vec![];
        let mut fmt = EiMsgFormatter::new(&mut self.out_buf, &mut fds);
        msg.format(&mut fmt);
        fmt.write_len();
    }

    pub async fn flush(&mut self) -> TestResult {
        self.output
            .flush_no_timeout(&mut self.out_buf)
            .await
            .with_context(|| "Could not flush the ei messages")?;
        Ok(())
    }

    pub async fn send_raw(&mut self, words: &[u32]) -> TestResult {
        self.flush().await?;
        let bytes = uapi::as_bytes(words);
        let n = uapi::write(self.socket.raw(), bytes)
            .with_context(|| "Could not write to the ei socket")?;
        tassert_eq!(n, bytes.len());
        Ok(())
    }

    pub async fn recv(&mut self) -> TestResult<TestEiMsg> {
        match self.try_recv().await? {
            Some(msg) => Ok(msg),
            None => bail!("The server closed the connection"),
        }
    }

    async fn try_recv(&mut self) -> TestResult<Option<TestEiMsg>> {
        let mut hdr = [0u32; 4];
        match self.input.read_full(&mut hdr[..]).await {
            Ok(()) => {}
            Err(BufFdError::Closed) => return Ok(None),
            Err(e) => return Err(e.into()),
        }
        let id = (hdr[0] as u64) | ((hdr[1] as u64) << 32);
        let len = hdr[2] as usize;
        if len < 16 || len % 4 != 0 {
            bail!("The server sent a message of invalid size {}", len);
        }
        let mut data = vec![0u32; (len - 16) / 4];
        self.input.read_full(&mut data[..]).await?;
        let Some(&interface) = self.objects.get(&id) else {
            bail!("The server sent an event for the unknown object {:x}", id);
        };
        let mut msg = TestEiMsg {
            id: EiObjectId::from_raw(id),
            interface,
            opcode: hdr[3],
            data,
            fd: None,
        };
        self.handle_new_objects(&mut msg)?;
        Ok(Some(msg))
    }

    fn handle_new_objects(&mut self, msg: &mut TestEiMsg) -> TestResult {
        let (interface, opcode) = (msg.interface, msg.opcode);
        if interface == wire_ei::EiHandshake && opcode == ei_handshake::CONNECTION {
            let ev = self.parse::<ei_handshake::Connection>(msg)?;
            self.objects
                .insert(ev.connection.raw(), wire_ei::EiConnection);
        } else if interface == wire_ei::EiConnection && opcode == ei_connection::SEAT {
            let ev = self.parse::<ei_connection::Seat>(msg)?;
            self.objects.insert(ev.seat.raw(), wire_ei::EiSeat);
        } else if interface == wire_ei::EiSeat && opcode == ei_seat::DEVICE {
            let ev = self.parse::<ei_seat::Device>(msg)?;
            self.objects.insert(ev.device.raw(), wire_ei::EiDevice);
        } else if interface == wire_ei::EiDevice && opcode == ei_device::INTERFACE {
            let ev = self.parse::<ei_device::Interface<'static>>(msg)?;
            let Some(&interface) = INTERFACES.iter().find(|i| i.name() == ev.interface_name) else {
                bail!(
                    "The server announced unknown interface {}",
                    ev.interface_name
                );
            };
            self.objects.insert(ev.object.raw(), interface);
        } else if interface == wire_ei::EiKeyboard && opcode == ei_keyboard::KEYMAP {
            msg.fd = Some(self.input.get_fd()?);
        }
        Ok(())
    }

    pub fn parse<'a, T>(&mut self, msg: &'a TestEiMsg) -> TestResult<T::Generic<'a>>
    where
        T: EiRequestParser<'static>,
        T::Generic<'a>: EiEventFormatter,
    {
        let mut parser = EiMsgParser::new(&mut self.input, &msg.data);
        let res = <T::Generic<'a> as EiRequestParser<'a>>::parse(&mut parser)
            .with_context(|| format!("Could not parse {:?}", msg))?;
        parser
            .eof()
            .with_context(|| format!("Could not parse {:?}", msg))?;
        if res.interface() != msg.interface {
            bail!("Expected a {} event, got {:?}", res.interface().name(), msg);
        }
        Ok(res)
    }

    pub fn expect_msg<'a, T>(
        &mut self,
        msg: &'a TestEiMsg,
        opcode: u32,
    ) -> TestResult<T::Generic<'a>>
    where
        T: EiRequestParser<'static>,
        T::Generic<'a>: EiEventFormatter,
    {
        if msg.opcode != opcode {
            bail!("Expected opcode {}, got {:?}", opcode, msg);
        }
        self.parse::<T>(msg)
    }

    pub fn next(&mut self) -> TestResult<TestEiMsg> {
        match self.events.pop_front() {
            Some(msg) => Ok(msg),
            None => bail!("There are no more events"),
        }
    }

    pub fn next_ev<T>(&mut self, opcode: u32) -> TestResult<(EiObjectId, T)>
    where
        T: for<'a> EiRequestParser<'a> + EiEventFormatter,
    {
        let msg = self.next()?;
        if msg.opcode != opcode {
            bail!("Expected opcode {}, got {:?}", opcode, msg);
        }
        let mut parser = EiMsgParser::new(&mut self.input, &msg.data);
        let ev = T::parse(&mut parser).with_context(|| format!("Could not parse {:?}", msg))?;
        parser
            .eof()
            .with_context(|| format!("Could not parse {:?}", msg))?;
        if ev.interface() != msg.interface {
            bail!("Expected a {} event, got {:?}", ev.interface().name(), msg);
        }
        Ok((msg.id, ev))
    }

    pub fn next_ev_of<T>(&mut self, id: impl Into<EiObjectId>, opcode: u32) -> TestResult<T>
    where
        T: for<'a> EiRequestParser<'a> + EiEventFormatter,
    {
        let id = id.into();
        let (actual, ev) = self.next_ev::<T>(opcode)?;
        tassert_eq!(actual, id);
        Ok(ev)
    }

    pub fn none(&self) -> TestResult {
        if let Some(msg) = self.events.front() {
            bail!("Unexpected event {:?}", msg);
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    pub async fn roundtrip(&mut self) -> TestResult {
        self.run.state.idle().await;
        let callback: EiCallbackId = self.new_id(wire_ei::EiCallback);
        self.send(ei_connection::Sync {
            self_id: self.connection,
            callback,
            version: 1,
        });
        self.flush().await?;
        loop {
            let msg = self.recv().await?;
            if msg.id == callback.into() {
                let ev = self.expect_msg::<ei_callback::Done>(&msg, ei_callback::DONE)?;
                tassert_eq!(ev.callback_data, 0);
                return Ok(());
            }
            self.events.push_back(msg);
        }
    }

    pub async fn begin_handshake(&mut self) -> TestResult {
        let msg = self.recv().await?;
        let ev = self.expect_msg::<ei_handshake::ServerHandshakeVersion>(
            &msg,
            ei_handshake::SERVER_HANDSHAKE_VERSION,
        )?;
        tassert_eq!(ev.version, 1);
        Ok(())
    }

    pub async fn handshake(&mut self, context: u32, versions: &[(&str, u32)]) -> TestResult {
        self.begin_handshake().await?;
        self.continue_handshake(context, versions).await
    }

    pub async fn continue_handshake(
        &mut self,
        context: u32,
        versions: &[(&str, u32)],
    ) -> TestResult {
        self.send(ei_handshake::ClientHandshakeVersion {
            self_id: EI_HANDSHAKE,
            version: 1,
        });
        self.send(ei_handshake::ContextType {
            self_id: EI_HANDSHAKE,
            context_type: context,
        });
        self.send(ei_handshake::Name {
            self_id: EI_HANDSHAKE,
            name: "ei-test",
        });
        for &(name, version) in versions {
            self.send(ei_handshake::ClientInterfaceVersion {
                self_id: EI_HANDSHAKE,
                name,
                version,
            });
        }
        self.finish_handshake().await
    }

    pub async fn finish_handshake(&mut self) -> TestResult {
        self.send(ei_handshake::Finish {
            self_id: EI_HANDSHAKE,
        });
        self.flush().await?;
        loop {
            let msg = self.recv().await?;
            if msg.opcode == ei_handshake::SERVER_INTERFACE_VERSION {
                let ev = self.parse::<ei_handshake::ServerInterfaceVersion<'static>>(&msg)?;
                self.interface_versions
                    .push((ev.name.to_string(), ev.version));
                continue;
            }
            let ev = self.expect_msg::<ei_handshake::Connection>(&msg, ei_handshake::CONNECTION)?;
            self.connection = ev.connection;
            return Ok(());
        }
    }

    pub async fn expect_closed(&mut self) -> TestResult {
        if let Some(msg) = self.try_recv().await? {
            bail!("Expected the connection to be closed, got {:?}", msg);
        }
        Ok(())
    }

    pub async fn drain_until_closed(&mut self) -> TestResult<usize> {
        let mut n = 0;
        while self.try_recv().await?.is_some() {
            n += 1;
        }
        Ok(n)
    }

    pub async fn expect_disconnected(&mut self) -> TestResult<String> {
        let msg = self.recv().await?;
        let ev = self.expect_msg::<ei_connection::Disconnected<'static>>(
            &msg,
            ei_connection::DISCONNECTED,
        )?;
        tassert_eq!(ev.reason, 1);
        let Some(explanation) = ev.explanation else {
            bail!("Disconnected event has no explanation");
        };
        Ok(explanation.to_string())
    }

    pub fn expect_seat(&mut self) -> TestResult<TestEiSeat> {
        let (_, ev) = self.next_ev::<ei_connection::Seat>(ei_connection::SEAT)?;
        let mut seat = TestEiSeat {
            id: ev.seat,
            version: ev.version,
            name: String::new(),
            capabilities: vec![],
        };
        loop {
            let msg = self.next()?;
            tassert_eq!(msg.id, seat.id.into());
            match msg.opcode {
                ei_seat::CAPABILITY => {
                    let ev = self.parse::<ei_seat::Capability<'static>>(&msg)?;
                    seat.capabilities.push((ev.interface.to_string(), ev.mask));
                }
                ei_seat::NAME => {
                    let ev = self.parse::<ei_seat::Name<'static>>(&msg)?;
                    seat.name = ev.name.to_string();
                }
                _ => {
                    self.expect_msg::<ei_seat::Done>(&msg, ei_seat::DONE)?;
                    return Ok(seat);
                }
            }
        }
    }

    pub fn bind(&mut self, seat: &TestEiSeat, capabilities: u64) {
        self.send(ei_seat::Bind {
            self_id: seat.id,
            capabilities,
        });
    }

    pub fn expect_device(&mut self, seat: &TestEiSeat) -> TestResult<TestEiDevice> {
        let ev = self.next_ev_of::<ei_seat::Device>(seat.id, ei_seat::DEVICE)?;
        let mut device = TestEiDevice {
            id: ev.device,
            version: ev.version,
            device_type: 0,
            interfaces: vec![],
            regions: vec![],
            keymap: None,
            start_emulating: None,
            modifiers: None,
        };
        let mut mapping_id = None;
        loop {
            let msg = self.next()?;
            if msg.interface == wire_ei::EiKeyboard {
                tassert!(device.keymap.is_none());
                let Some(fd) = msg.fd.clone() else {
                    bail!("Expected a keymap, got {:?}", msg);
                };
                tassert_eq!(msg.opcode, ei_keyboard::KEYMAP);
                tassert_eq!(msg.data.len(), 2);
                device.keymap = Some(TestEiKeymap {
                    keymap_type: msg.data[0],
                    size: msg.data[1],
                    fd,
                });
                continue;
            }
            tassert_eq!(msg.id, device.id.into());
            match msg.opcode {
                ei_device::DEVICE_TYPE => {
                    let ev = self.parse::<ei_device::DeviceType>(&msg)?;
                    device.device_type = ev.device_type;
                }
                ei_device::INTERFACE => {
                    let ev = self.parse::<ei_device::Interface<'static>>(&msg)?;
                    device.interfaces.push(TestEiInterface {
                        id: ev.object,
                        name: ev.interface_name.to_string(),
                        version: ev.version,
                    });
                }
                ei_device::REGION_MAPPING_ID => {
                    let ev = self.parse::<ei_device::RegionMappingId<'static>>(&msg)?;
                    mapping_id = Some(ev.mapping_id.to_string());
                }
                ei_device::REGION => {
                    let ev = self.parse::<ei_device::Region>(&msg)?;
                    device.regions.push(TestEiRegion {
                        mapping_id: mapping_id.take(),
                        x: ev.offset_x,
                        y: ev.offset_y,
                        width: ev.width,
                        height: ev.hight,
                        scale: ev.scale,
                    });
                }
                _ => {
                    self.expect_msg::<ei_device::Done>(&msg, ei_device::DONE)?;
                    break;
                }
            }
        }
        self.next_ev_of::<ei_device::Resumed>(device.id, ei_device::RESUMED)?;
        if let Some(msg) = self.events.front()
            && msg.id == device.id.into()
            && msg.opcode == ei_device::SERVER_START_EMULATING
        {
            let ev = self.next_ev_of::<ei_device::ServerStartEmulating>(
                device.id,
                ei_device::SERVER_START_EMULATING,
            )?;
            device.start_emulating = Some(ev.sequence);
        }
        if let Ok(kb) = device.get::<EiObjectId>("ei_keyboard")
            && let Some(msg) = self.events.front()
            && msg.id == kb
            && msg.opcode == ei_keyboard::MODIFIERS
        {
            let ev = self.next_ev_of::<ei_keyboard::Modifiers>(kb, ei_keyboard::MODIFIERS)?;
            device.modifiers = Some(TestEiModifiers {
                depressed: ev.depressed,
                locked: ev.locked,
                latched: ev.latched,
                group: ev.group,
            });
        }
        Ok(device)
    }

    pub fn expect_destroyed(&mut self, id: impl Into<EiObjectId>) -> TestResult<u32> {
        let id = id.into();
        let msg = self.next()?;
        tassert_eq!(msg.id, id);
        tassert_eq!(msg.opcode, 0);
        tassert_eq!(msg.data.len(), 1);
        Ok(msg.data[0])
    }

    pub fn expect_device_destroyed(&mut self, device: &TestEiDevice) -> TestResult {
        for interface in &device.interfaces {
            self.expect_destroyed(interface.id)?;
        }
        self.expect_destroyed(device.id)?;
        Ok(())
    }
}
