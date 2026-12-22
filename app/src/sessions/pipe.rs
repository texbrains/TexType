//! The Windows named pipe the add-ins connect to: `\\.\pipe\<pipe_name>-<Windows session id>`, one pipe instance
//! per connection, messages framed as core/protocol says. Each connection has its own number for the panel, which also
//! knows the host process at the other end (the panel's shortcut goes to the add-in whose host is in front). The pipe's default security lets only this user (and
//! administrators) write to it; remote clients are refused. Another copy of the app asks for the main window on it;
//! with the test door open (`--test-door`, for the Office runs) a test client drives the formula panel.

use super::{
    convert_equations, latex_to_equations, number_equations, set_insert_format, set_number_pattern,
    settings, show_panel, write_formula,
};
use crate::panel::{self, Connection};
use protocol::{
    decode_request, encode_response, frame, welcome, ErrorCode, Hello, Host, Request, RequestBody,
    Response, ResponseBody, MAX_MESSAGE_BYTES, PROTOCOL_VERSION,
};
use std::io::{self, Read, Write};
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

/// Starts listening on the runtime. Fails when the pipe exists already: another copy of the app is running for this
/// user.
pub fn start(runtime: &tokio::runtime::Runtime, test_door: bool) -> io::Result<()> {
    let name = pipe_name();
    // A pipe belongs to the async runtime's reactor, so it is created inside the runtime.
    let _inside = runtime.enter();
    let first = ServerOptions::new()
        .first_pipe_instance(true)
        .create(&name)?;
    runtime.spawn(serve(name, first, test_door));
    Ok(())
}

pub(crate) fn pipe_name() -> String {
    let mut session = 0u32;
    // SAFETY: plain Win32 calls; `session` is a valid out pointer for the call's duration.
    let found = unsafe {
        windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(
            windows_sys::Win32::System::Threading::GetCurrentProcessId(),
            &mut session,
        )
    };
    assert!(found != 0, "a process always has a session id");
    format!(r"\\.\pipe\{}-{session}", protocol::product::PIPE_NAME)
}

async fn serve(name: String, mut listening: NamedPipeServer, test_door: bool) {
    loop {
        if let Err(error) = listening.connect().await {
            eprintln!("an add-in could not connect: {error}");
            continue;
        }
        let connected = listening;
        listening = match ServerOptions::new().create(&name) {
            Ok(next) => next,
            Err(error) => {
                eprintln!("the add-ins' pipe could not be reopened: {error}");
                return;
            }
        };
        tokio::spawn(async move {
            if let Err(error) = connection(connected, test_door).await {
                eprintln!("an add-in connection ended with an error: {error}");
            }
        });
    }
}

/// A connection's end: the panel forgets it (and hides when it worked for it).
struct Ended(Connection);

impl Drop for Ended {
    fn drop(&mut self) {
        panel::disconnected(self.0);
    }
}

/// The process at the other end of the pipe (the add-in's host).
fn client_process(pipe: &NamedPipeServer) -> u32 {
    let mut process = 0u32;
    // SAFETY: a plain Win32 call on the connected pipe's handle; `process` is a valid out pointer for the call.
    let found = unsafe {
        windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId(
            pipe.as_raw_handle(),
            &mut process,
        )
    };
    if found == 0 {
        eprintln!(
            "the add-in's process is not known: {}",
            io::Error::last_os_error()
        );
    }
    process
}

/// One add-in's connection: `hello`, then requests one at a time, until the add-in closes it.
async fn connection(mut pipe: NamedPipeServer, test_door: bool) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let _ended = Ended(id);
    let process = client_process(&pipe);
    let Some(bytes) = read_message(&mut pipe).await? else {
        return Ok(());
    };
    // the host the add-in runs in: a formula for a slide is written in PowerPoint's form
    let mut host = Host::Word;
    let accepted = match decode_request(&bytes) {
        Ok(Request {
            id,
            body: RequestBody::Hello(hello),
        }) => {
            host = hello.host;
            let body = welcome(&hello, env!("CARGO_PKG_VERSION"));
            let accepted = matches!(body, ResponseBody::Welcome { .. });
            write_message(&mut pipe, &Response { id, body }).await?;
            accepted
        }
        Ok(request) => {
            let body = refusal(ErrorCode::BadRequest, "the first message must be hello");
            write_message(
                &mut pipe,
                &Response {
                    id: request.id,
                    body,
                },
            )
            .await?;
            false
        }
        Err(message) => {
            write_message(
                &mut pipe,
                &Response {
                    id: 0,
                    body: refusal(ErrorCode::BadRequest, &message),
                },
            )
            .await?;
            false
        }
    };
    if !accepted {
        return Ok(());
    }
    while let Some(bytes) = read_message(&mut pipe).await? {
        let request = match decode_request(&bytes) {
            Ok(request) => request,
            Err(message) => {
                write_message(
                    &mut pipe,
                    &Response {
                        id: 0,
                        body: refusal(ErrorCode::BadRequest, &message),
                    },
                )
                .await?;
                continue;
            }
        };
        let body = match request.body {
            RequestBody::Hello(_) => {
                refusal(ErrorCode::BadRequest, "hello is sent once per connection")
            }
            RequestBody::GetSettings => settings(),
            RequestBody::SetInsertFormat { format } => set_insert_format(format),
            RequestBody::SetNumberPattern { pattern } => set_number_pattern(pattern),
            RequestBody::ConvertEquations(request) => convert_equations(host, request).await,
            RequestBody::LatexToEquations(request) => latex_to_equations(host, request).await,
            RequestBody::NumberEquations(request) => number_equations(request).await,
            RequestBody::EditorTest(_) if !test_door => {
                refusal(ErrorCode::BadRequest, "the test door is closed")
            }
            RequestBody::EditorTest(action) => match panel::test(action).await {
                Some(state) => ResponseBody::EditorState { state },
                None => refusal(ErrorCode::EditorFailed, "the panel did not answer"),
            },
            RequestBody::ShowMainWindow => {
                panel::show_main();
                ResponseBody::Shown
            }
            RequestBody::Panel(request) => show_panel(process, host, request),
            RequestBody::WriteFormula(request) => write_formula(host, request).await,
            RequestBody::PanelWait { after } => {
                let mut probe = [0u8; 1];
                tokio::select! {
                    body = panel::wait(id, process, host, after) => body,
                    // the add-in sends nothing while it waits: end of file, an error or stray bytes mean it is gone
                    _ = pipe.read(&mut probe) => return Ok(()),
                }
            }
        };
        write_message(
            &mut pipe,
            &Response {
                id: request.id,
                body,
            },
        )
        .await?;
    }
    Ok(())
}

/// Asks the copy of the app that runs already (its pipe exists) to show its main window.
pub fn show_running() -> io::Result<()> {
    let mut pipe = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name())?;
    let hello = RequestBody::Hello(Hello {
        protocol: PROTOCOL_VERSION,
        host: Host::App,
        host_version: String::new(),
        addin_version: env!("CARGO_PKG_VERSION").to_owned(),
    });
    for (id, body) in [(1, hello), (2, RequestBody::ShowMainWindow)] {
        let request = serde_json::to_vec(&Request { id, body }).expect("a request serializes");
        pipe.write_all(&frame(&request))?;
        let mut length = [0u8; 4];
        pipe.read_exact(&mut length)?;
        let mut answer = vec![0; (u32::from_le_bytes(length) as usize).min(MAX_MESSAGE_BYTES)];
        pipe.read_exact(&mut answer)?;
        match serde_json::from_slice::<Response>(&answer) {
            Ok(Response {
                body: ResponseBody::Error { message, .. },
                ..
            }) => return Err(io::Error::other(message)),
            Ok(_) => {}
            Err(error) => return Err(io::Error::new(io::ErrorKind::InvalidData, error)),
        }
    }
    Ok(())
}

fn refusal(code: ErrorCode, message: &str) -> ResponseBody {
    ResponseBody::Error {
        code,
        message: message.to_owned(),
    }
}

/// The next message, or none when the add-in closed the pipe.
async fn read_message(pipe: &mut NamedPipeServer) -> io::Result<Option<Vec<u8>>> {
    let mut length = [0u8; 4];
    match pipe.read_exact(&mut length).await {
        Ok(_) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
            ) =>
        {
            return Ok(None)
        }
        Err(error) => return Err(error),
    }
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a message of {length} bytes is too large"),
        ));
    }
    let mut message = vec![0; length];
    pipe.read_exact(&mut message).await?;
    Ok(Some(message))
}

async fn write_message(pipe: &mut NamedPipeServer, response: &Response) -> io::Result<()> {
    pipe.write_all(&frame(&encode_response(response))).await
}
