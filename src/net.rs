//! LAN import worker. It runs on its own thread so the main loop never blocks, and reports
//! back with an `ImportDone` message. A worker exists only while the user has started an
//! import: nothing listens otherwise. The transfer needs the one-time code shown on the
//! device's screen, ends after `TIMEOUT_SECS`, and can be cancelled at any moment.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gitlog_core::xfer::{handshake, Handshake, IMPORT_PORT, MAX_ATTEMPTS, MAX_IMPORT_BYTES, TIMEOUT_SECS};

const RUNNING: usize = 0;
const CANCELLED: usize = 2;
const TIMED_OUT: usize = 3;
const DONE: usize = 9;
/// Reads wake this often to notice a cancel or the deadline.
const POLL: Duration = Duration::from_secs(2);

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
            flag.store(DONE, Ordering::SeqCst); // the deadline thread then does nothing
            let (ok, value) = match result {
                Ok(n) => (1, n),
                Err(code) => (0, code),
            };
            xous::send_message(cid, xous::Message::new_scalar(opcode, id, ok, value, 0)).ok();
        });
        let flag = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(TIMEOUT_SECS));
            if flag.compare_exchange(RUNNING, TIMED_OUT, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                wake();
            }
        });
        Import { id, stop, payload }
    }

    /// Stop listening. The worker unblocks within a moment and exits.
    pub fn cancel(&self) {
        if self.stop.compare_exchange(RUNNING, CANCELLED, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            wake();
        }
    }

    /// The received bytes of a finished import.
    pub fn take_payload(&self) -> Option<Vec<u8>> { self.payload.lock().ok().and_then(|mut p| p.take()) }
}

/// Wake a blocking `accept` by connecting to ourselves.
fn wake() { TcpStream::connect(("127.0.0.1", IMPORT_PORT)).ok(); }

fn stopped(stop: &AtomicUsize) -> Option<usize> {
    match stop.load(Ordering::SeqCst) {
        RUNNING => None,
        reason => Some(reason),
    }
}

/// Returns bytes received, or a failure code for `xfer::failure_text`.
fn serve(code: &str, stop: &AtomicUsize, slot: &Mutex<Option<Vec<u8>>>) -> Result<usize, usize> {
    let listener = TcpListener::bind(("0.0.0.0", IMPORT_PORT)).map_err(|e| {
        log::warn!("import: bind failed: {:?}", e);
        1usize
    })?;
    let mut attempts = 0;
    loop {
        let accepted = listener.accept();
        if let Some(reason) = stopped(stop) {
            return Err(reason);
        }
        let Ok((mut stream, peer)) = accepted else { return Err(4) };
        stream.set_read_timeout(Some(POLL)).ok();
        let mut buf: Vec<u8> = Vec::new();
        let mut body_start = None;
        let mut chunk = [0u8; 1024];
        loop {
            if let Some(reason) = stopped(stop) {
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
                stop.store(CANCELLED, Ordering::SeqCst);
                return Err(5);
            }
            continue;
        };
        log::info!("import: accepted {:?}", peer);
        let mut body = buf.split_off(off);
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
