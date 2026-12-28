// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The resident Arke's named pipe (`instance.rs` has the protocol): the first Arke holds its first
//! instance and serves it on a thread; later launches connect, send one message and read the reply.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use arke_indexd::sec::{
    OwnedHandle, SecurityDescriptor, current_user_sid, is_plain_sid, token_user_sid,
};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ,
    GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows::Win32::Security::{
    GetTokenInformation, RevertToSelf, SECURITY_ATTRIBUTES, TOKEN_QUERY, TokenSessionId,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_SHARE_MODE, FILE_WRITE_ATTRIBUTES,
    FILE_WRITE_DATA, FlushFileBuffers, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
    ImpersonateNamedPipeClient, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_MESSAGE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, SetNamedPipeHandleState,
    WaitNamedPipeW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{Owned, PCWSTR};

use super::elevation;
use crate::instance::{
    Asked, CLIENT_TIMEOUT, QUITS_LATER, Quit, Reply, Request, STAYS_FOR_UPDATE, SendOutcome,
    same_file,
};

/// Max message size: paths up to 32767 UTF-16 units plus the other fields.
const MAX_MESSAGE_BYTES: usize = 128 * 1024 + frame::HEADER;

const BUSY_WAIT: Duration = Duration::from_millis(1000);

mod frame;

fn own_session() -> Option<u32> {
    let mut session = 0;
    // SAFETY: the session ID is a valid out parameter for this process.
    unsafe { ProcessIdToSessionId(std::process::id(), &raw mut session) }.ok()?;
    Some(session)
}

fn pipe_name() -> Option<Vec<u16>> {
    let session = own_session()?;
    let sid = current_user_sid().filter(|sid| is_plain_sid(sid))?;
    let user = arke_core::hash::fnv1a(sid.as_bytes());
    let profile = if cfg!(debug_assertions) { "-dbg" } else { "" };
    // A portable copy is an Arke of its own (#345): it neither takes nor hands over the folders
    // another copy is asked to open.
    let portable = crate::platform::paths::portable_dir().map_or_else(String::new, |dir| {
        let key = dir.to_string_lossy().to_lowercase();
        format!("-p{:016x}", arke_core::hash::fnv1a(key.as_bytes()))
    });
    let name = format!(r"\\.\pipe\LingRan1715.Limen.v1{profile}{portable}.{session}.{user}");
    Some(arke_core::wide(name))
}

/// Owns a pipe HANDLE, closed on drop.
struct Pipe(Owned<HANDLE>);

// SAFETY: a HANDLE is a kernel object reference usable from any thread; only the owner uses it at a
// time.
unsafe impl Send for Pipe {}

impl Pipe {
    /// Takes ownership of `handle`.
    ///
    /// # Safety
    /// `handle` is an open pipe handle that nothing else closes.
    unsafe fn new(handle: HANDLE) -> Self {
        // SAFETY: the caller hands over sole ownership of an open handle.
        Self(unsafe { Owned::new(handle) })
    }
}

/// The first pipe instance; holding it means this process is the resident one.
pub(crate) struct Listener {
    first: Pipe,
    name: Vec<u16>,
    /// Only clients running as this user may deliver requests.
    sid: String,
    policy: Policy,
    /// Reuse the same access policy for the first instance and every later one.
    sddl: String,
}

#[derive(Clone, Copy)]
enum Policy {
    Standard(u32),
    ElevatedDesktop(u32),
}

impl Policy {
    fn allows_token(self, session: u32, elevated: Option<bool>) -> bool {
        match self {
            Self::Standard(own) => session == own,
            Self::ElevatedDesktop(own) => session == own && elevated == Some(true),
        }
    }

    fn descriptor(self, sid: &str) -> Option<String> {
        let mut sddl = pipe_sddl(sid)?;
        if let Self::ElevatedDesktop(_) = self {
            // Mandatory high integrity on every instance, even for the same user.
            sddl.push_str("S:(ML;;NWNR;;;HI)");
        }
        Some(sddl)
    }

    fn accepts(self, req: &Request) -> bool {
        match self {
            Self::Standard(_) => true,
            Self::ElevatedDesktop(_) => match req {
                Request::Open(open) => open.bench.is_none() && open.bench_out.is_none(),
                Request::Reveal(_)
                | Request::Select { .. }
                | Request::Search(_)
                | Request::Quit => true,
                Request::Api(_) | Request::Properties(_) => false,
            },
        }
    }
}

/// Ordinary sessions grant access to SYSTEM and the current user only.
fn pipe_sddl(sid: &str) -> Option<String> {
    // The SID goes into SDDL text, so nothing but a plain numeric SID may through.
    is_plain_sid(sid).then(|| format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})"))
}

/// Whether a client running as `client` may use the pipe of the user `own`.
fn client_allowed(own: &str, client: &str) -> bool {
    own == client
}

fn create_instance(name: &[u16], first: bool, sddl: &str) -> Option<Pipe> {
    let mut open_mode = PIPE_ACCESS_DUPLEX;
    if first {
        open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // Built per instance (microseconds) so the listener stays `Send` without wrapping the raw
    // descriptor pointer.
    let sd = match SecurityDescriptor::from_sddl(sddl) {
        Ok(sd) => sd,
        Err(err) => {
            log::error!("resident pipe: bad security descriptor: {err}");
            return None;
        }
    };
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: name is a NUL-terminated UTF-16 string valid for the call; attrs and sd outlive it.
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            open_mode,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            4096,
            MAX_MESSAGE_BYTES as u32,
            0,
            Some(&raw const attrs),
        )
    };
    if handle.is_invalid() || handle == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: CreateNamedPipeW returned a new handle that only this function holds.
    Some(unsafe { Pipe::new(handle) })
}

/// Whether a resident process runs (its pipe exists), without connecting to it or creating it.
pub(crate) fn resident_exists() -> bool {
    let Some(name) = pipe_name() else {
        return false;
    };
    // SAFETY: name is NUL-terminated and outlives the call; waits 1 ms at most.
    if unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 1) }.as_bool() {
        return true;
    }
    // Busy (every instance taken) means it exists too.
    // SAFETY: no arguments; reads this thread's last error, set by the call above.
    let error = unsafe { GetLastError() };
    error != ERROR_FILE_NOT_FOUND
}

/// Try to become the resident process. Returns `None` if another one already is.
pub(crate) fn listen() -> Option<Listener> {
    // Check again at the point of acquiring residency, including simultaneous launches.
    let session = own_session()?;
    let policy = match elevation::plan() {
        elevation::Plan::Normal => Policy::Standard(session),
        elevation::Plan::ElevatedDesktop => Policy::ElevatedDesktop(session),
        _ => return None,
    };
    listen_with(pipe_name()?, policy)
}

#[cfg(test)]
fn listen_at(name: Vec<u16>) -> Option<Listener> {
    listen_with(name, Policy::Standard(own_session()?))
}

fn listen_with(name: Vec<u16>, policy: Policy) -> Option<Listener> {
    let Some(sid) = current_user_sid() else {
        log::error!("resident pipe: cannot read this user's SID, not serving");
        return None;
    };
    let sddl = policy.descriptor(&sid)?;
    let first = create_instance(&name, true, &sddl)?;
    Some(Listener {
        first,
        name,
        sid,
        policy,
        sddl,
    })
}

/// The user SID of the process on the other end of a connected server pipe, read by impersonating
/// it for an instant (identification only; the thread reverts before anything else runs). Only
/// works once data has been read from the pipe.
fn client_sid(pipe: &Pipe, policy: Policy) -> Option<String> {
    // SAFETY: pipe.0 is a valid, connected pipe handle.
    unsafe { ImpersonateNamedPipeClient(*pipe.0) }.ok()?;
    let mut token = HANDLE::default();
    // SAFETY: no arguments; the pseudo handle of this thread needs no closing.
    let thread = unsafe { GetCurrentThread() };
    // SAFETY: this thread is impersonating the client; asks for query access only and opens the
    // token as this process itself (OpenAsSelf).
    let opened = unsafe { OpenThreadToken(thread, TOKEN_QUERY, true, &raw mut token) };
    // SAFETY: plain Win32 call. If reverting fails the thread would keep the client's identity,
    // so go no further.
    if unsafe { RevertToSelf() }.is_err() {
        std::process::abort();
    }
    opened.ok()?;
    let token = OwnedHandle(token);
    {
        // Use the token of the message just read, never a PID supplied by the sender.
        let mut client = 0u32;
        let mut len = 0;
        // SAFETY: the token is queryable and both outputs are valid DWORD buffers.
        unsafe {
            GetTokenInformation(
                token.0,
                TokenSessionId,
                Some((&raw mut client).cast()),
                size_of::<u32>() as u32,
                &raw mut len,
            )
        }
        .ok()?;
        if !policy.allows_token(client, elevation::token_elevated(token.0)) {
            return None;
        }
    }
    token_user_sid(token.0)
}

/// Handle requests on a background thread. `handler` returns `true` when handled (e.g. the window
/// opened), or the reply to an API request.
pub(crate) fn serve<R: Into<Reply>>(
    listener: Listener,
    handler: impl Fn(Request) -> R + Send + 'static,
) {
    let own = listener.sid.clone();
    serve_for(listener, own, handler);
}

/// [`serve`], answering only clients that run as the user `allowed`; the others are dropped.
fn serve_for<R: Into<Reply>>(
    listener: Listener,
    allowed: String,
    handler: impl Fn(Request) -> R + Send + 'static,
) {
    let spawned = std::thread::Builder::new()
        .name("arke-instance".into())
        .spawn(move || {
            let Listener {
                first,
                name,
                sddl,
                policy,
                ..
            } = listener;
            let mut inbox = frame::Inbox::default();
            let mut current = first;
            loop {
                // SAFETY: current.0 is a valid pipe HANDLE; synchronous mode needs no OVERLAPPED.
                let connected = unsafe { ConnectNamedPipe(*current.0, None) };
                if let Err(err) = connected
                    && err.code() != ERROR_PIPE_CONNECTED.to_hresult()
                {
                    // A client opened and closed the pending instance before ConnectNamedPipe.
                    // Retrying that same instance keeps returning ERROR_NO_DATA forever.
                    // Replace it before dropping it to keep the single-resident name reserved.
                    if err.code() == ERROR_NO_DATA.to_hresult()
                        && let Some(next) = create_instance(&name, false, &sddl)
                    {
                        current = next;
                        continue;
                    }
                    log::warn!("resident pipe connect failed: {err}");
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                // Create the next instance before handling this connection so the pipe name always
                // exists; otherwise an Arke launched in the gap would see no server and become a
                // second resident.
                let Some(next) = create_instance(&name, false, &sddl) else {
                    log::error!("cannot create next pipe instance, stopping resident service");
                    return;
                };
                handle_connection(&current, &allowed, policy, &mut inbox, &handler);
                // Logged only: the next connection goes to the next instance either way, and this
                // one is closed below.
                // SAFETY: current.0 is a valid, connected pipe HANDLE.
                if let Err(err) = unsafe { FlushFileBuffers(*current.0) } {
                    log::debug!("resident pipe flush failed: {err}");
                }
                // SAFETY: current.0 is a valid, connected pipe HANDLE.
                if let Err(err) = unsafe { DisconnectNamedPipe(*current.0) } {
                    log::debug!("resident pipe disconnect failed: {err}");
                }
                current = next;
            }
        });
    if let Err(err) = spawned {
        log::error!("cannot start resident service thread: {err}");
    }
}

// This prefix is distinct from normal frames. A probe must go through
// authentication and request parsing but *never* open a real directory.
const PROBE: &[u8] = b"Limen/open-probe/v1\0";

fn sample() -> Request {
    Request::Open(crate::instance::OpenRequest {
        // Fixed UTF-16 round trip, independent of the selected UI language.
        path: Some(PathBuf::from(r"C:\Limen sample").join("\u{76ee}\u{5f55}")),
        bench: None,
        bench_out: None,
        launched_unix_ms: 0,
        page: None,
        new_window: false,
        from_handler: true,
    })
}

pub(super) fn accepts_folders(exe: &Path) -> bool {
    use arke_platform::windows::own_exe;
    if !matches!(
        elevation::plan(),
        elevation::Plan::Normal | elevation::Plan::ElevatedDesktop
    ) {
        return false;
    }
    own_exe::hold();
    if !exe.is_absolute()
        || !exe.is_file()
        || own_exe::image_now().is_none_or(|open| !same_file(&open, exe))
    {
        return false;
    }
    pipe_name().is_some_and(|name| probe(name, std::process::id(), Duration::from_secs(2)))
}

fn probe(name: Vec<u16>, expected: u32, timeout: Duration) -> bool {
    let Some(body) = frame::wrap(&sample(), timeout) else {
        return false;
    };
    let (tx, rx) = flume::bounded(1);
    if std::thread::Builder::new()
        .name("limen-folder-check".into())
        .spawn(move || {
            let confirmed = connect(&name, BUSY_WAIT.min(timeout)).is_ok_and(|pipe| {
                server_pid(&pipe) == Some(expected)
                    && talk_for_status(&pipe, &[PROBE, &body].concat()) == Some(1)
            });
            let _ = tx.send(confirmed);
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(timeout).unwrap_or(false)
}

fn handle_connection<R: Into<Reply>>(
    pipe: &Pipe,
    allowed: &str,
    policy: Policy,
    inbox: &mut frame::Inbox,
    handler: &impl Fn(Request) -> R,
) {
    let mut buf = vec![0u8; MAX_MESSAGE_BYTES];
    let mut read = 0u32;
    // SAFETY: buf is valid and writable for the call; read is a valid out pointer.
    let ok = unsafe { ReadFile(*pipe.0, Some(&mut buf), Some(&raw mut read), None) };
    // The client can only be identified after something was read from the pipe. Whoever isn't the
    // user (or can't be told) gets no reply and nothing is handled.
    if ok.is_ok() {
        match client_sid(pipe, policy) {
            Some(sid) if client_allowed(allowed, &sid) => {}
            Some(_) => {
                log::warn!("resident pipe: rejected another account");
                return;
            }
            None => {
                log::warn!("resident pipe: dropped a client that could not be identified");
                return;
            }
        }
    }
    let reply = if let Err(err) = ok {
        log::warn!("resident pipe read failed: {err}");
        Reply::Status(false)
    } else if let Some(body) = buf[..read as usize].strip_prefix(PROBE) {
        Reply::Status(
            inbox
                .read(body)
                .is_some_and(|req| req == sample() && policy.accepts(&req)),
        )
    } else if let Some(req) = inbox.read(&buf[..read as usize]) {
        if policy.accepts(&req) {
            handler(req).into()
        } else {
            Reply::Status(false)
        }
    } else {
        log::warn!("resident pipe got an unparsable message ({read} bytes)");
        Reply::Status(false)
    };
    let bytes = match reply {
        Reply::Status(status) => vec![u8::from(status)],
        Reply::Data(data) => data,
    };
    let mut written = 0u32;
    // Logged only: a client that gets no reply opens its own window, and there is no one else to
    // tell.
    // SAFETY: bytes is valid for the call; written is a valid out pointer.
    if let Err(err) = unsafe { WriteFile(*pipe.0, Some(&bytes), Some(&raw mut written), None) } {
        log::debug!("resident pipe reply failed: {err}");
    }
}

/// Hand the request to the resident process. The exchange runs on a helper thread and the main
/// thread waits at most `timeout`; if the resident process hangs, the helper is abandoned and this
/// process opens its own window.
pub(crate) fn send(req: &Request, timeout: Duration) -> SendOutcome {
    pipe_name().map_or(SendOutcome::Failed, |name| send_to(name, req, timeout))
}

fn send_to(name: Vec<u16>, req: &Request, timeout: Duration) -> SendOutcome {
    let Some(message) = frame::wrap(req, timeout) else {
        return SendOutcome::Failed;
    };
    // The selection and the folder open race for a single pipe at a cold
    // start. Let either half of the pair wait within the caller's budget.
    let busy = match req {
        Request::Select { .. }
        | Request::Open(crate::instance::OpenRequest {
            from_handler: true, ..
        }) => timeout,
        _ => BUSY_WAIT.min(timeout),
    };
    let (tx, rx) = flume::bounded(1);
    let spawned = std::thread::Builder::new()
        .name("arke-instance-client".into())
        .spawn(move || {
            let _ = tx.send(exchange(&name, &message, busy));
        });
    if spawned.is_err() {
        return SendOutcome::Failed;
    }
    rx.recv_timeout(timeout).unwrap_or(SendOutcome::Failed)
}

fn exchange(name: &[u16], message: &[u8], busy: Duration) -> SendOutcome {
    match connect(name, busy) {
        Ok(pipe) => talk(&pipe, message),
        Err(outcome) => outcome,
    }
}

/// Opens a client end of the resident pipe in message mode, waiting at most `busy` while every
/// instance of it is taken.
fn connect(name: &[u16], busy: Duration) -> Result<Pipe, SendOutcome> {
    let started = std::time::Instant::now();
    let pipe = loop {
        // SAFETY: name is a NUL-terminated UTF-16 string valid for the call.
        let opened = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_READ.0 | FILE_WRITE_DATA.0 | FILE_WRITE_ATTRIBUTES.0,
                FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        };
        match opened {
            Ok(handle) => {
                // SAFETY: CreateFileW returned a new handle that only this function holds.
                break unsafe { Pipe::new(handle) };
            }
            Err(err) if err.code() == ERROR_FILE_NOT_FOUND.to_hresult() => {
                return Err(SendOutcome::NoServer);
            }
            Err(err) if err.code() == ERROR_PIPE_BUSY.to_hresult() => {
                // Another client can take the pipe between the wait and the
                // open. Never renew the budget or pass the special 0/INFINITE.
                let left = busy.saturating_sub(started.elapsed());
                if left.is_zero() {
                    return Err(SendOutcome::Failed);
                }
                let ms = u32::try_from(left.as_millis())
                    .unwrap_or(u32::MAX)
                    .clamp(1, u32::MAX - 1);
                // SAFETY: same as above.
                if unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), ms) }.as_bool() {
                    continue;
                }
                return Err(SendOutcome::Failed);
            }
            Err(err) => {
                log::warn!("resident pipe connect failed: {err}");
                return Err(SendOutcome::Failed);
            }
        }
    };
    let mut server_session = 0;
    // SAFETY: the connected pipe is live and server_session is writable.
    if unsafe {
        windows::Win32::System::Pipes::GetNamedPipeServerSessionId(*pipe.0, &raw mut server_session)
    }
    .is_err()
        || Some(server_session) != own_session()
    {
        return Err(SendOutcome::Failed);
    }
    let mode = PIPE_READMODE_MESSAGE;
    // Logged, not returned: the exchange is still tried, as before.
    // SAFETY: pipe.0 is a valid pipe HANDLE; mode is valid for the call.
    if let Err(err) = unsafe { SetNamedPipeHandleState(*pipe.0, Some(&raw const mode), None, None) }
    {
        log::debug!("resident pipe: could not set message mode: {err}");
    }

    Ok(pipe)
}

/// The process at the other end of a connected client pipe.
fn server_pid(pipe: &Pipe) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: pipe.0 is a valid pipe HANDLE; pid is a valid out pointer.
    unsafe { GetNamedPipeServerProcessId(*pipe.0, &raw mut pid) }
        .is_ok()
        .then_some(pid)
}

/// Sends one message on a connected pipe and reads the reply.
fn talk(pipe: &Pipe, message: &[u8]) -> SendOutcome {
    match talk_for_status(pipe, message) {
        Some(1) => SendOutcome::Delivered,
        _ => SendOutcome::Failed,
    }
}

/// [`talk`], with the status byte the reply is; `None` when there was none.
fn talk_for_status(pipe: &Pipe, message: &[u8]) -> Option<u8> {
    // This process was just launched by the user and holds foreground rights; pass them to the
    // resident process so its new window can come to front.
    if let Some(pid) = server_pid(pipe) {
        // Ignored: only a hint; when refused, the resident's window opens behind the foreground
        // one.
        // SAFETY: plain Win32 call with no pointer arguments.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }

    let mut written = 0u32;
    // SAFETY: message is valid for the call; written is a valid out pointer.
    if unsafe { WriteFile(*pipe.0, Some(message), Some(&raw mut written), None) }.is_err() {
        return None;
    }
    let mut reply = [0u8; 1];
    let mut read = 0u32;
    // SAFETY: reply is valid and writable for the call; read is a valid out pointer.
    let ok = unsafe { ReadFile(*pipe.0, Some(&mut reply), Some(&raw mut read), None) };
    (ok.is_ok() && read == 1).then_some(reply[0])
}

/// Sends an integration API request (`arke.exe --api <json>`) to the resident process and waits
/// at most `timeout` for its reply, on a helper thread like [`send`].
pub(crate) fn ask(json: &str, timeout: Duration) -> Asked {
    pipe_name().map_or(Asked::Failed, |name| ask_at(name, json, timeout))
}

fn ask_at(name: Vec<u16>, json: &str, timeout: Duration) -> Asked {
    let Some(message) = frame::wrap(&Request::Api(json.to_owned()), timeout) else {
        return Asked::Failed;
    };
    let (tx, rx) = flume::bounded(1);
    let spawned = std::thread::Builder::new()
        .name("arke-instance-api".into())
        .spawn(move || {
            let asked = match connect(&name, BUSY_WAIT) {
                Ok(pipe) => talk_for_reply(&pipe, &message),
                Err(SendOutcome::NoServer) => Asked::NoServer,
                Err(_) => Asked::Failed,
            };
            let _ = tx.send(asked);
        });
    if spawned.is_err() {
        return Asked::Failed;
    }
    rx.recv_timeout(timeout).unwrap_or(Asked::Failed)
}

/// Sends one message on a connected pipe and reads a reply of any length.
fn talk_for_reply(pipe: &Pipe, message: &[u8]) -> Asked {
    // As in `talk`: an `open` may bring a window to the front.
    if let Some(pid) = server_pid(pipe) {
        // Ignored: only a hint; when refused, the resident's window opens behind the foreground
        // one.
        // SAFETY: plain Win32 call with no pointer arguments.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    let mut written = 0u32;
    // SAFETY: message is valid for the call; written is a valid out pointer.
    if unsafe { WriteFile(*pipe.0, Some(message), Some(&raw mut written), None) }.is_err() {
        return Asked::Failed;
    }
    match read_message(pipe) {
        // A single status byte: an older Arke, which can't read API requests.
        Some(reply) if reply.len() > 1 => Asked::Replied(reply),
        _ => Asked::Failed,
    }
}

/// Reads one whole message, however long (a `state` reply can list many selected paths).
fn read_message(pipe: &Pipe) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::ERROR_MORE_DATA;
    let mut out = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let mut read = 0u32;
        // SAFETY: chunk is valid and writable for the call; read is a valid out pointer.
        let ok = unsafe { ReadFile(*pipe.0, Some(&mut chunk), Some(&raw mut read), None) };
        out.extend_from_slice(&chunk[..read as usize]);
        match ok {
            Ok(()) => return Some(out),
            Err(err) if err.code() == ERROR_MORE_DATA.to_hresult() => {}
            Err(_) => return None,
        }
    }
}

/// Whether a resident process's pipe exists. Only waits on the name, never connects, so the
/// resident process sees nothing.
fn pipe_exists(name: &[u16]) -> bool {
    use windows::Win32::Foundation::{ERROR_SEM_TIMEOUT, GetLastError};
    // SAFETY: name is a NUL-terminated UTF-16 string valid for the call.
    let free = unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 1) }.as_bool();
    // SAFETY: reads this thread's last error, set by the call above.
    free || unsafe { GetLastError() } == ERROR_SEM_TIMEOUT
}

/// Asks the resident Arke to quit and waits up to `timeout` for it to be gone (`--quit`, the
/// installer, uninstall), but only when it runs `exe`. The pipe is per user, not per copy: with a
/// second copy of Arke installed, the resident one may be the other copy, which must keep running.
/// While file operations run in it, it waits as long as they take: stopping them would leave
/// broken files (#1078).
pub(crate) fn quit_resident_of(exe: &Path, timeout: Duration) -> Quit {
    pipe_name().map_or(Quit::StillRunning, |name| quit_at(&name, exe, timeout))
}

/// What the resident process [`quit_at`] asks is, or answered.
enum Answer {
    /// It runs this other exe.
    Other(PathBuf),
    /// It quits once its file operations are done; its process id.
    Later(u32),
    /// It stays: the update it started as administrator, which asks, is running (#2165).
    Stays,
    /// Anything else.
    Plain,
}

fn quit_at(name: &[u16], exe: &Path, timeout: Duration) -> Quit {
    if !pipe_exists(name) {
        return Quit::Gone;
    }
    let (tx, rx) = flume::bounded(1);
    let (pipe_name, exe) = (name.to_vec(), exe.to_path_buf());
    let spawned = std::thread::Builder::new()
        .name("arke-instance-quit".into())
        .spawn(move || {
            let Ok(pipe) = connect(&pipe_name, BUSY_WAIT) else {
                let _ = tx.send(Answer::Plain);
                return;
            };
            let server = server_pid(&pipe);
            let other = server
                .and_then(process_exe)
                .filter(|server| !same_file(server, &exe));
            // Dropping the pipe without a message makes the other copy log one warning.
            let answer = match (other, server) {
                (Some(other), _) => Answer::Other(other),
                (None, server) => match (
                    frame::wrap(&Request::Quit, timeout)
                        .and_then(|bytes| talk_for_status(&pipe, &bytes)),
                    server,
                ) {
                    (Some(QUITS_LATER), Some(pid)) => Answer::Later(pid),
                    (Some(STAYS_FOR_UPDATE), _) => Answer::Stays,
                    _ => Answer::Plain,
                },
            };
            let _ = tx.send(answer);
        });
    if spawned.is_err() {
        return Quit::StillRunning;
    }
    let mut finishing = None;
    match rx.recv_timeout(CLIENT_TIMEOUT) {
        Ok(Answer::Other(other)) => return Quit::OtherCopy(other),
        Ok(Answer::Stays) => return Quit::StillRunning,
        Ok(Answer::Later(pid)) => finishing = Some(pid),
        Ok(Answer::Plain) | Err(_) => {}
    }
    let deadline = std::time::Instant::now() + timeout;
    // Only while that process is there: another Arke may take the pipe over right after it.
    while std::time::Instant::now() < deadline
        || finishing.is_some_and(|pid| process_exe(pid).is_some())
    {
        if !pipe_exists(name) {
            // The pipe closes as the process exits; give it a moment to finish.
            std::thread::sleep(Duration::from_millis(300));
            return Quit::Gone;
        }
        // The answer may come after `CLIENT_TIMEOUT`.
        if let Ok(Answer::Later(pid)) = rx.try_recv() {
            finishing = Some(pid);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Quit::StillRunning
}

/// The full path of the exe process `pid` runs, if it can be read.
pub(crate) fn process_exe(pid: u32) -> Option<PathBuf> {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    // SAFETY: plain Win32 call; no pointers.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    // SAFETY: OpenProcess returned a new handle that only this function holds.
    let process = unsafe { Owned::new(process) };
    let mut buf = [0u16; 1024];
    let mut len = u32::try_from(buf.len()).unwrap_or(0);
    // SAFETY: `buf` is writable for `len` characters; the handle has query access.
    let named = unsafe {
        QueryFullProcessImageNameW(
            *process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &raw mut len,
        )
    };
    named.ok()?;
    Some(PathBuf::from(OsString::from_wide(&buf[..len as usize])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::instance::OpenRequest;

    #[test]
    fn ordinary_pipe_requires_a_valid_account_descriptor() {
        use windows::Win32::Security::IsValidSecurityDescriptor;
        let user = current_user_sid().unwrap();
        assert!(pipe_sddl("invalid").is_none());
        let policy = pipe_sddl(&user).expect("per-user pipe policy");
        let descriptor = SecurityDescriptor::from_sddl(&policy).unwrap();
        // SAFETY: the descriptor owns the allocation for the whole call.
        assert!(unsafe { IsValidSecurityDescriptor(descriptor.0) }.as_bool());
        assert!(!client_allowed(&user, "S-1-5-18"));
    }

    /// Each test uses its own pipe name so it never touches a running Arke.
    fn test_pipe(tag: &str) -> Vec<u16> {
        arke_core::wide(format!(r"\\.\pipe\arke-test.{tag}.{}", std::process::id()))
    }

    fn open_req(ms: u64) -> Request {
        Request::Open(OpenRequest {
            // Non-ASCII on purpose: paths must survive the pipe intact.
            path: Some(PathBuf::from(r"C:\測試")),
            bench: None,
            bench_out: None,
            launched_unix_ms: ms,
            page: None,
            new_window: false,
            from_handler: false,
        })
    }

    #[test]
    fn elevated_desktop_requires_high_integrity_and_a_verified_session() {
        let policy = Policy::ElevatedDesktop(7);
        let user = current_user_sid().unwrap();
        let sddl = policy.descriptor(&user).unwrap();
        assert!(sddl.ends_with("S:(ML;;NWNR;;;HI)"));
        assert!(SecurityDescriptor::from_sddl(&sddl).is_ok());
        assert!(policy.descriptor("invalid").is_none());
        assert!(policy.allows_token(7, Some(true)));
        assert!(!policy.allows_token(8, Some(true)));
        assert!(!policy.allows_token(7, Some(false)));
        assert!(!policy.allows_token(7, None));
    }

    #[test]
    fn elevated_desktop_accepts_navigation_but_no_automation_or_bench_output() {
        let policy = Policy::ElevatedDesktop(7);
        assert!(policy.accepts(&open_req(1)));
        assert!(policy.accepts(&Request::Search("query".into())));
        assert!(policy.accepts(&Request::select(
            PathBuf::from(r"C:\folder"),
            vec![PathBuf::from(r"C:\folder\a")],
        )));
        assert!(policy.accepts(&Request::Quit));
        assert!(!policy.accepts(&Request::Properties(vec![])));
        let api = Request::Api("{}".into());
        assert!(!policy.accepts(&api));
        assert!(Policy::Standard(7).accepts(&api));
        assert!(Policy::Standard(7).allows_token(7, Some(false)));
        assert!(Policy::Standard(7).allows_token(7, Some(true)));
        assert!(!Policy::Standard(7).allows_token(8, Some(false)));
        let Request::Open(mut open) = open_req(1) else {
            unreachable!()
        };
        open.bench_out = Some(PathBuf::from("output"));
        assert!(!policy.accepts(&Request::Open(open.clone())));
        open.bench_out = None;
        open.bench = Some(crate::bench::BenchMode::Startup);
        assert!(!policy.accepts(&Request::Open(open)));
    }

    #[test]
    fn restricted_resident_checks_the_actual_pipe_client_before_dispatch() {
        let name = test_pipe("restricted");
        let mut session = 0;
        // SAFETY: the session ID is a valid out parameter for this process.
        unsafe { ProcessIdToSessionId(std::process::id(), &raw mut session) }.unwrap();
        let policy = Policy::ElevatedDesktop(session);
        let elevated = elevation::is_elevated();
        let listener = if elevated {
            listen_with(name.clone(), policy).unwrap()
        } else {
            // Allow a standard test client to connect so the token check itself is exercised.
            let mut listener = listen_at(name.clone()).unwrap();
            listener.policy = policy;
            listener
        };
        let (tx, rx) = flume::unbounded();
        serve(listener, move |req| tx.send(req).is_ok());
        let timeout = Duration::from_secs(3);
        assert_eq!(ask_at(name.clone(), "{}", timeout), Asked::Failed);
        let result = send_to(name, &open_req(1), timeout);
        if elevated {
            assert_eq!(result, SendOutcome::Delivered);
            assert_eq!(rx.try_recv().unwrap(), open_req(1));
        } else {
            assert_eq!(result, SendOutcome::Failed);
        }
        assert!(rx.is_empty());
    }

    #[test]
    fn registration_probe_needs_our_live_listener_and_opens_no_window() {
        let name = test_pipe("registration");
        let timeout = Duration::from_secs(2);
        let pid = std::process::id();
        assert!(!probe(name.clone(), pid, timeout));
        let listener = listen_at(name.clone()).unwrap();
        let (tx, rx) = flume::unbounded();
        serve(listener, move |req| tx.send(req).is_ok());
        assert!(!probe(name.clone(), pid.wrapping_add(1), timeout));
        assert!(probe(name.clone(), pid, timeout));
        assert!(rx.is_empty());
        assert_eq!(send_to(name, &open_req(9), timeout), SendOutcome::Delivered);
        assert_eq!(rx.try_recv().unwrap(), open_req(9));
        assert!(rx.is_empty());
    }

    #[test]
    fn early_disconnect_does_not_block_following_open_and_quit() {
        let name = test_pipe("early-disconnect");
        let listener = listen_at(name.clone()).unwrap();
        // A launcher can disappear between CreateNamedPipe and ConnectNamedPipe.
        drop(connect(&name, BUSY_WAIT).unwrap());
        let (tx, rx) = flume::unbounded();
        serve(listener, move |req| tx.send(req).is_ok());
        assert_eq!(
            send_to(name.clone(), &open_req(1), Duration::from_secs(3)),
            SendOutcome::Delivered
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            open_req(1)
        );
        let me = std::env::current_exe().unwrap();
        // The fake resident records the request without terminating this test process.
        assert_eq!(
            quit_at(&name, &me, Duration::from_millis(100)),
            Quit::StillRunning
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Request::Quit
        );
    }

    #[test]
    fn pipe_single_instance_and_delivery() {
        let name = test_pipe("deliver");
        assert_eq!(
            send_to(name.clone(), &open_req(1), Duration::from_secs(2)),
            SendOutcome::NoServer
        );
        let listener = listen_at(name.clone()).unwrap();
        // With a resident process present, a second one can't become resident.
        assert!(listen_at(name.clone()).is_none());

        let (tx, rx) = flume::unbounded();
        serve(listener, move |req| {
            let _ = tx.send(req);
            true
        });
        // Send several times: the pipe name must persist after each handled connection.
        for ms in 1..=5 {
            assert_eq!(
                send_to(name.clone(), &open_req(ms), Duration::from_secs(2)),
                SendOutcome::Delivered
            );
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(1)).unwrap(),
                open_req(ms)
            );
        }
        assert!(listen_at(name).is_none());
    }

    /// A client that connects and is gone before the server gets to it doesn't stop the server from
    /// answering the ones after it.
    #[test]
    fn a_client_gone_before_its_turn_is_passed_over() {
        let name = test_pipe("gone");
        let listener = listen_at(name.clone()).unwrap();
        drop(connect(&name, BUSY_WAIT).ok().unwrap());
        serve(listener, |_| true);
        assert_eq!(
            send_to(name, &open_req(1), Duration::from_secs(10)),
            SendOutcome::Delivered
        );
    }

    /// "Show in folder" starts Arke: the folder takes the pipe before anyone serves it, and the
    /// selection waits behind it for as long as the start takes (#3060).
    #[test]
    fn a_selection_waits_for_an_arke_that_is_starting() {
        let name = test_pipe("starting");
        let listener = listen_at(name.clone()).unwrap();
        let opened = {
            let name = name.clone();
            std::thread::spawn(move || send_to(name, &open_req(1), Duration::from_secs(20)))
        };
        // Until the folder has the pipe.
        // SAFETY: name is NUL-terminated and outlives the call.
        while unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), 1) }.as_bool() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let (tx, rx) = flume::unbounded();
        let starts = std::thread::spawn(move || {
            std::thread::sleep(BUSY_WAIT + Duration::from_millis(500));
            serve(listener, move |req| {
                let _ = tx.send(req);
                true
            });
        });
        let end = std::time::Instant::now() + Duration::from_secs(20);
        let select = Request::select(
            PathBuf::from(r"C:\測試"),
            vec![PathBuf::from(r"C:\測試\a.txt")],
        );
        assert_eq!(
            send_to(name, &select, Duration::from_secs(20)),
            SendOutcome::Delivered
        );
        starts.join().unwrap();
        assert_eq!(opened.join().unwrap(), SendOutcome::Delivered);
        assert_eq!(rx.recv().unwrap(), open_req(1), "the folder first");
        let mut received = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let Request::Select { deadline, .. } = &mut received else {
            panic!("expected the accompanying selection");
        };
        let expires = deadline
            .take()
            .expect("the original expiry travels with the selection");
        assert!(expires > std::time::Instant::now() && expires <= end + Duration::from_millis(100));
        assert_eq!(received, select);
        assert!(
            rx.try_recv().is_err(),
            "each request was delivered only once"
        );
    }

    /// `--quit` from one copy of Arke leaves another copy's resident process running.
    #[test]
    fn quit_only_asks_the_same_exe() {
        let name = test_pipe("quit");
        let (tx, rx) = flume::unbounded();
        serve(listen_at(name.clone()).unwrap(), move |req| {
            let _ = tx.send(req);
            true
        });
        // The resident process is this test binary.
        let me = std::env::current_exe().unwrap();
        let other = Path::new(r"C:\Program Files\Arke\arke.exe");
        match quit_at(&name, other, Duration::from_millis(100)) {
            Quit::OtherCopy(exe) => assert!(same_file(&exe, &me), "{}", exe.display()),
            outcome => panic!("expected another copy, got {outcome:?}"),
        }
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        // Its own exe is asked; this server only records the request and keeps running.
        assert_eq!(
            quit_at(&name, &me, Duration::from_millis(100)),
            Quit::StillRunning
        );
        // `quit_at` stops waiting for its pipe thread after `CLIENT_TIMEOUT`; on a busy CI runner
        // the request can still be on its way then, longer than that again.
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(10)).unwrap(),
            Request::Quit
        );
    }

    /// An Arke that finishes its file operations first is waited for past the timeout (#1078).
    #[test]
    fn quit_waits_for_file_operations() {
        let name = test_pipe("quit-later");
        serve(listen_at(name.clone()).unwrap(), |_| {
            Reply::Data(vec![QUITS_LATER])
        });
        let (tx, rx) = flume::bounded(1);
        std::thread::spawn(move || {
            let me = std::env::current_exe().unwrap();
            let _ = tx.send(quit_at(&name, &me, Duration::from_millis(10)));
        });
        // Longer than the wait for the answer, for a busy CI runner.
        assert!(
            rx.recv_timeout(CLIENT_TIMEOUT + Duration::from_secs(1))
                .is_err(),
            "still waiting"
        );
    }

    #[test]
    fn pipe_rejection_and_hang_fall_back() {
        let name = test_pipe("hang");
        let listener = listen_at(name.clone()).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls;
        serve(listener, move |_| {
            // First reports failure, second simulates a hung resident process.
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                false
            } else {
                std::thread::sleep(Duration::from_secs(5));
                true
            }
        });
        assert_eq!(
            send_to(name.clone(), &open_req(1), Duration::from_secs(2)),
            SendOutcome::Failed
        );
        let started = std::time::Instant::now();
        assert_eq!(
            send_to(name, &open_req(2), Duration::from_millis(300)),
            SendOutcome::Failed
        );
        // The sender doesn't hang with it.
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    /// The resident process's reply to an API request comes back whole, also when it is longer
    /// than one read.
    #[test]
    fn api_replies_come_back_whole() {
        let name = test_pipe("api");
        assert_eq!(
            ask_at(name.clone(), "{}", Duration::from_secs(2)),
            Asked::NoServer
        );
        let long = "x".repeat(300 * 1024);
        let reply = format!(r#"{{"v":1,"long":"{long}"}}"#);
        let expected = reply.clone().into_bytes();
        serve(listen_at(name.clone()).unwrap(), move |req| match req {
            Request::Api(json) if json == "{}" => Reply::Data(reply.clone().into_bytes()),
            _ => Reply::Status(false),
        });
        assert_eq!(
            ask_at(name.clone(), "{}", Duration::from_secs(5)),
            Asked::Replied(expected)
        );
        // Old kinds still get their status byte.
        assert_eq!(
            send_to(name, &Request::Quit, Duration::from_secs(2)),
            SendOutcome::Failed
        );
    }

    /// An Arke from before the API answers with one status byte, which is no reply.
    #[test]
    fn an_older_resident_is_no_reply() {
        let name = test_pipe("api-old");
        serve(listen_at(name.clone()).unwrap(), |_| false);
        assert_eq!(
            ask_at(name, r#"{"v":1,"cmd":"state"}"#, Duration::from_secs(2)),
            Asked::Failed
        );
    }

    #[test]
    fn the_acl_names_only_system_and_the_user() {
        let sid = "S-1-5-21-1-2-3-1001";
        assert_eq!(
            pipe_sddl(sid).as_deref(),
            Some("D:P(A;;GA;;;SY)(A;;GA;;;S-1-5-21-1-2-3-1001)")
        );
        assert!(
            pipe_sddl("S-1-5-18)(A;;GA;;;WD").is_none(),
            "no SDDL injection"
        );
        assert!(pipe_sddl("").is_none());
        assert!(SecurityDescriptor::from_sddl(&pipe_sddl(sid).unwrap()).is_ok());
    }

    #[test]
    fn only_the_same_user_is_allowed() {
        assert!(client_allowed("S-1-5-21-1-2-3-1001", "S-1-5-21-1-2-3-1001"));
        assert!(!client_allowed(
            "S-1-5-21-1-2-3-1001",
            "S-1-5-21-1-2-3-1002"
        ));
        assert!(!client_allowed("S-1-5-21-1-2-3-1001", "S-1-5-18"));
    }

    /// The user's own Arke is still served with the ACL in place.
    #[test]
    fn the_acl_still_serves_the_user() {
        let name = test_pipe("acl-own");
        let me = current_user_sid().unwrap();
        let listener = listen_at(name.clone()).unwrap();
        assert_eq!(listener.sid, me);
        let (tx, rx) = flume::unbounded();
        serve(listener, move |req| {
            let _ = tx.send(req);
            true
        });
        assert_eq!(
            send_to(name, &open_req(7), Duration::from_secs(2)),
            SendOutcome::Delivered
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            open_req(7)
        );
    }

    /// A client running as anyone else gets no answer and nothing is handled.
    #[test]
    fn another_user_is_dropped() {
        let name = test_pipe("acl-other");
        let (tx, rx) = flume::unbounded();
        serve_for(
            listen_at(name.clone()).unwrap(),
            "S-1-5-21-1-2-3-1002".to_owned(),
            move |req| {
                let _ = tx.send(req);
                true
            },
        );
        assert_eq!(
            send_to(name.clone(), &open_req(1), Duration::from_secs(2)),
            SendOutcome::Failed
        );
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        assert_eq!(ask_at(name, "{}", Duration::from_secs(2)), Asked::Failed);
    }

    #[test]
    fn sees_a_pipe_without_connecting() {
        let name = test_pipe("exists");
        assert!(!pipe_exists(&name));
        assert_eq!(
            quit_at(
                &name,
                Path::new(r"C:\x\arke.exe"),
                Duration::from_millis(10)
            ),
            Quit::Gone,
            "nothing to quit"
        );
        let listener = listen_at(name.clone()).unwrap();
        assert!(pipe_exists(&name));
        drop(listener);
        assert!(!pipe_exists(&name));
    }
}
