//! LAN import worker. It runs on its own thread so the main loop never blocks, and reports
//! back with an `ImportDone` message. A worker exists only while the user has started an
//! import: nothing listens otherwise. The transfer needs the one-time code shown on the
//! device's screen, ends after `TIMEOUT_SECS`, and can be cancelled at any moment.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitlog_core::xfer::{handshake, Handshake, IMPORT_PORT, MAX_ATTEMPTS, MAX_IMPORT_BYTES, TIMEOUT_SECS};

const RUNNING: usize = 0;
const CANCELLED: usize = 2;
const TIMED_OUT: usize = 3;
/// Reads wake this often to notice a cancel or the deadline.
const POLL: Duration = Duration::from_secs(1);
/// How often to look for a caller, a cancel or the deadline. Nothing is woken by a
/// connection to ourselves: without a network there is nothing to connect with.
const LOOK: Duration = Duration::from_millis(250);

pub struct Import {
    pub id: usize,
    stop: Arc<AtomicUsize>,
    payload: Arc<Mutex<Option<Vec<u8>>>>,
}

impl Import {
    /// Start listening. When it ends, `opcode` is sent to `cid` with `(id, ok, value)`;
    /// `value` is the byte count or a failure code for `xfer::failure_text`.
    pub fn start(id: usize, code: String, cid: xous::CID, opcode: usize) -> Import {
        let stop = Arc::new(AtomicUsize::new(RUNNING));
        let payload = Arc::new(Mutex::new(None));
        let (flag, slot) = (stop.clone(), payload.clone());
        std::thread::spawn(move || {
            let result = serve(&code, &flag, &slot);
            let (ok, value) = match result {
                Ok(n) => (1, n),
                Err(code) => (0, code),
            };
            xous::send_message(cid, xous::Message::new_scalar(opcode, id, ok, value, 0)).ok();
        });
        Import { id, stop, payload }
    }

    /// Stop listening. The worker notices within a moment and exits.
    pub fn cancel(&self) {
        self.stop.store(CANCELLED, Ordering::SeqCst);
    }

    /// The received bytes of a finished import.
    pub fn take_payload(&self) -> Option<Vec<u8>> { self.payload.lock().ok().and_then(|mut p| p.take()) }
}

fn stopped(stop: &AtomicUsize, began: Instant) -> Option<usize> {
    match stop.load(Ordering::SeqCst) {
        RUNNING if began.elapsed().as_secs() < TIMEOUT_SECS => None,
        RUNNING => Some(TIMED_OUT),
        reason => Some(reason),
    }
}

/// Returns bytes received, or a failure code for `xfer::failure_text`.
fn serve(code: &str, stop: &AtomicUsize, slot: &Mutex<Option<Vec<u8>>>) -> Result<usize, usize> {
    let listener = TcpListener::bind(("0.0.0.0", IMPORT_PORT)).map_err(|e| {
        log::warn!("import: bind failed: {:?}", e);
        1usize
    })?;
    listener.set_nonblocking(true).map_err(|_| 1usize)?;
    let began = Instant::now();
    let mut attempts = 0;
    loop {
        if let Some(reason) = stopped(stop, began) {
            return Err(reason);
        }
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                std::thread::sleep(LOOK);
                continue;
            }
            Err(_) => return Err(4),
        };
        stream.set_nonblocking(false).ok();
        stream.set_read_timeout(Some(POLL)).ok();
        let mut buf: Vec<u8> = Vec::new();
        let mut body_start = None;
        let mut chunk = [0u8; 1024];
        loop {
            if let Some(reason) = stopped(stop, began) {
                return Err(reason);
            }
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
                Err(_) => break,
            }
            if body_start.is_none() {
                match handshake(&buf, code) {
                    Handshake::Incomplete => continue,
                    Handshake::Wrong => break,
                    Handshake::Ok(off) => body_start = Some(off),
                }
            }
            if buf.len() >= body_start.unwrap_or(0) + MAX_IMPORT_BYTES {
                break;
            }
        }
        let Some(off) = body_start else {
            stream.write_all(b"wrong code\n").ok();
            attempts += 1;
            log::warn!("import: rejected a client ({attempts}/{MAX_ATTEMPTS})");
            if attempts >= MAX_ATTEMPTS {
                return Err(5);
            }
            continue;
        };
        log::info!("import: accepted a client");
        let mut body = buf;
        body.drain(..off); // in place: two copies of 64 KB might not fit
        let capped = body.len() >= MAX_IMPORT_BYTES;
        body.truncate(MAX_IMPORT_BYTES);
        if capped {
            // Drop the partial last line so a cut-off line isn't shown as complete.
            if let Some(nl) = body.iter().rposition(|&b| b == b'\n') {
                body.truncate(nl + 1);
            }
        }
        if body.is_empty() {
            return Err(6);
        }
        let n = body.len();
        if let Ok(mut s) = slot.lock() {
            *s = Some(body);
        }
        stream.write_all(b"ok\n").ok();
        return Ok(n);
    }
}
