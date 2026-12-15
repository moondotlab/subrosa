//! A caller owns delivery. A worker owns a native claim through publication.
//! The machine keeps a disconnected caller's worker only while another caller needs a held claim.
//! Only the store can authorize reuse.

use std::{
    collections::BTreeMap,
    io,
    path::Path,
    sync::{OnceLock, mpsc},
    time::{Duration, Instant},
};

use super::{Message, connect, host, receive, send};
use crate::{
    digest::{B3, B3Stream},
    sys::{
        fs,
        rt::{self, Mutex},
    },
};

pub(crate) const WORKER: &str = "--sr-coordinator-worker";
/// Each request has a caller and a worker. Each side has one connection.
const CLIENTS: usize = 64;
const CLAIMS: usize = 4096;
pub(crate) const LIMIT: Duration = Duration::from_secs(15 * 60);
const HANDSHAKE: Duration = Duration::from_secs(10);

struct Request {
    caller: Option<host::Stream>,
    worker: Option<host::Stream>,
    started: Instant,
    /// False while waiting. True from acquisition through publication.
    claims: BTreeMap<B3, bool>,
}

#[derive(Default)]
pub(super) struct State(BTreeMap<B3, Request>);

impl State {
    fn attach(&mut self, role: &Message, stream: &host::Stream) -> io::Result<B3> {
        match *role {
            Message::Caller(id) if self.0.len() < CLIENTS && !self.0.contains_key(&id) => {
                self.0.insert(
                    id,
                    Request {
                        caller: Some(host::copy(stream)?),
                        worker: None,
                        started: Instant::now(),
                        claims: BTreeMap::new(),
                    },
                );
                Ok(id)
            }
            Message::Worker(id)
                if let Some(entry) = self.0.get_mut(&id)
                    && entry.caller.is_some()
                    && entry.worker.is_none() =>
            {
                entry.worker = Some(host::copy(stream)?);
                Ok(id)
            }
            _ => Err(io::Error::other("the coordinator cannot admit this request")),
        }
    }

    fn change(&mut self, id: B3, message: &Message) -> io::Result<()> {
        let request = self.0.get_mut(&id).ok_or(io::ErrorKind::NotConnected)?;
        match *message {
            // A retained worker can enter another wait before it publishes the shared result.
            Message::Need(key) if request.claims.len() < CLAIMS && !request.claims.contains_key(&key) => {
                request.claims.insert(key, false);
            }
            Message::Hold(key) if request.claims.get(&key) == Some(&false) => {
                request.claims.insert(key, true);
            }
            Message::Release(key) if request.claims.remove(&key).is_some() => self.stop_unused(),
            _ => return Err(io::Error::other("invalid coordinator claim transition")),
        }
        Ok(())
    }

    fn detach(&mut self, id: B3, caller: bool) {
        if let Some(entry) = self.0.get_mut(&id) {
            if caller {
                entry.caller = None;
            } else {
                entry.worker = None;
                entry.claims.clear();
            }
            if entry.caller.is_none() && entry.worker.is_none() {
                self.0.remove(&id);
            }
            self.stop_unused();
        }
    }

    /// Only a live caller can retain another worker. Closing a worker is final.
    fn stop_unused(&self) {
        for request in self.0.values().filter(|r| r.caller.is_none()) {
            let shared = request.claims.iter().any(|(key, held)| {
                *held
                    && self
                        .0
                        .values()
                        .any(|other| other.caller.is_some() && other.claims.contains_key(key))
            });
            if !shared && let Some(worker) = &request.worker {
                host::close(worker);
            }
        }
    }

    /// Bound the caller's interest independently of later readers of the same action.
    pub(super) fn expire(&self) {
        for request in self.0.values() {
            if let Some(caller) = &request.caller
                && request.started.elapsed() >= LIMIT
            {
                host::close(caller);
            }
        }
    }
}

/// The first message selects this role for the connection. Echo each accepted transition in order.
/// Only the peer thread performs blocking I/O, outside the lock that orders transitions.
pub(super) fn peer(state: &Mutex<State>, stream: &mut host::Stream, role: &Message) -> io::Result<()> {
    let id = state.lock().attach(role, stream)?;
    let caller = matches!(role, Message::Caller(_));
    let result = (|| {
        send(stream, role)?;
        if caller {
            // The only further caller event is EOF, including after an abrupt exit.
            return io::Read::read_exact(stream, &mut [0]);
        }
        loop {
            let message = receive(stream)?;
            state.lock().change(id, &message)?;
            send(stream, &message)?;
        }
    })();
    state.lock().detach(id, caller);
    result
}

/// One client stream stays open until delivery, interruption or process exit.
pub(crate) struct Client {
    pub(crate) id: B3,
    _stream: host::Stream,
}

pub(crate) async fn client() -> io::Result<Client> {
    let (ready, mut pending) = rt::channel();
    rt::io_thread()
        .name("sr-coordinator-connect".to_owned())
        .spawn(move || {
            // The receiver leaves on a timeout or interruption.
            ready.send(super::reached(register));
        })?;
    rt::until(rt::sleep(HANDSHAKE), pending.next())
        .await
        .map_err(|()| io::Error::from(io::ErrorKind::TimedOut))?
        .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?
}

fn register() -> io::Result<Client> {
    let mut stream = connect(&host::Namespace::open()?)?;
    let id = B3::of(fs::operation_id().as_bytes());
    let role = Message::Caller(id);
    send(&mut stream, &role)?;
    if receive(&mut stream)? != role {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid coordinator acknowledgement",
        ));
    }
    Ok(Client { id, _stream: stream })
}

struct Control {
    stream: host::Stream,
    replies: mpsc::Receiver<Message>,
}

impl Control {
    fn change(&mut self, message: Message) -> io::Result<()> {
        send(&mut self.stream, &message)?;
        match self.replies.recv_timeout(HANDSHAKE) {
            Ok(reply) if reply == message => Ok(()),
            _ => Err(io::Error::other("the coordinator did not acknowledge the request")),
        }
    }
}

/// The private worker runs one command. Its claim helpers share the same ordered connection.
static CONTROL: OnceLock<Mutex<Control>> = OnceLock::new();
static DRAFT: OnceLock<B3> = OnceLock::new();

pub(crate) fn worker(id: &B3) -> io::Result<rt::Receiver<()>> {
    // Only the service with this caller's live registration can accept its worker.
    let stream = host::Namespace::open()?.connect("control")?;
    let mut reader = host::copy(&stream)?;
    let (reply, replies) = mpsc::sync_channel(1);
    let (closed, stop) = rt::channel::<()>();
    rt::io_thread().name("sr-coordinator-watch".to_owned()).spawn(move || {
        while let Ok(message) = receive(&mut reader) {
            if reply.try_send(message).is_err() {
                break;
            }
        }
        // A lost service also cancels the worker. The store can recover any unpublished claim.
        drop(closed);
    })?;
    let mut control = Control { stream, replies };
    control.change(Message::Worker(*id))?;
    CONTROL
        .set(Mutex::new(control))
        .map_err(|_| io::Error::other("duplicate coordinator worker"))?;
    Ok(stop)
}

/// The invocation claim already identifies the real workspace and the relative document.
/// A second hash of the caller's path would separate two names of the same workspace.
pub(crate) fn draft(digest: B3) {
    if CONTROL.get().is_some() {
        DRAFT.get_or_init(|| digest);
    }
}

/// An interest covers the native wait and, for a holder, publication.
#[derive(Debug)]
pub(crate) struct Interest(B3);

impl Interest {
    pub(crate) fn register(store: &Path, claim: &B3) -> io::Result<Option<Self>> {
        let (Some(control), Some(draft)) = (CONTROL.get(), DRAFT.get()) else {
            return Ok(None);
        };
        let mut hash = B3Stream::default();
        hash.update(draft.as_bytes());
        hash.update(claim.as_bytes());
        hash.update(store.as_os_str().as_encoded_bytes());
        let id = hash.digest();
        control.lock().change(Message::Need(id))?;
        Ok(Some(Self(id)))
    }

    pub(crate) fn held(&self) -> io::Result<()> {
        CONTROL
            .get()
            .expect("a registered interest has a worker")
            .lock()
            .change(Message::Hold(self.0))
    }
}

impl Drop for Interest {
    fn drop(&mut self) {
        let mut control = CONTROL.get().expect("a registered interest has a worker").lock();
        if control.change(Message::Release(self.0)).is_err() {
            // A lost acknowledgement makes the worker's registrations uncertain. Stop it.
            host::close(&control.stream);
        }
    }
}
