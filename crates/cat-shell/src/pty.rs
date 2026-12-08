//! A real pty per engine, so interactive programs still see a terminal.
//!
//! The child pty echoes injected input. Every command is followed by a
//! machine marker on its own line; the echo line is stripped before relay.
//! Marker format: `@@CAT@:<status>:<pwd>@@`.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const MARK: &[u8] = b"@@CAT@:";
const END: &[u8] = b"@@";

/// Run a short-lived program with stdout attached to a pty so it keeps its
/// colours, then return whatever it printed.
pub fn capture_tty(
    prog: &Path,
    args: &[&str],
    cwd: &Path,
    envs: &[(&str, String)],
) -> io::Result<Vec<u8>> {
    let (master, slave) = openpty()?;
    let mut master = File::from(master);
    let slave = File::from(slave);
    let mut cmd = Command::new(prog);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::null());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn()?;
    drop(slave);
    unsafe {
        let flags = libc::fcntl(master.as_raw_fd(), libc::F_GETFL);
        libc::fcntl(master.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
    }
    let mut out = Vec::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
    loop {
        let mut fd = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let n = unsafe { libc::poll(&mut fd, 1, 30) };
        if n > 0 {
            let mut buf = [0u8; 4096];
            match master.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            break;
        }
    }
    let _ = child.wait();
    Ok(out)
}

pub struct Outcome {
    pub status: i32,
    pub pwd: String,
    pub typeahead: Vec<u8>,
}

pub struct Pty {
    master: File,
    child: Child,
    pending: Vec<u8>,
    pub is_fish: bool,
}
impl Pty {
    pub fn spawn(
        prog: &str,
        args: &[&str],
        is_fish: bool,
        envs: &[(&str, String)],
    ) -> io::Result<Self> {
        let (master, slave) = openpty()?;
        let master = File::from(master);
        let slave = File::from(slave);
        let slave_fd = slave.as_raw_fd();
        if let Some(ws) = terminal_size() {
            unsafe {
                libc::ioctl(slave_fd, libc::TIOCSWINSZ, &ws);
            }
        }
        let mut cmd = Command::new(prog);
        cmd.args(args)
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave))
            .env(
                "TERM",
                std::env::var("TERM").unwrap_or_else(|_| "xterm-256color".into()),
            );
        for (k, v) in envs {
            cmd.env(k, v);
        }
        unsafe {
            cmd.pre_exec(move || {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY, 0);
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        unsafe {
            let flags = libc::fcntl(master.as_raw_fd(), libc::F_GETFL);
            libc::fcntl(master.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
        Ok(Self {
            master,
            child,
            pending: Vec::new(),
            is_fish,
        })
    }

    /// Discard startup chatter, answering terminal capability queries.
    pub fn drain(&mut self, ms: u64) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        let mut seen = Vec::new();
        let mut da_sent = 0usize;
        let mut cpr_sent = 0usize;
        let mut answered_bg = false;
        let mut answered_kitty = false;
        while std::time::Instant::now() < deadline {
            let mut fd = libc::pollfd {
                fd: self.master.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let n = unsafe { libc::poll(&mut fd, 1, 50) };
            if n > 0 {
                let mut buf = [0u8; 4096];
                if let Ok(n) = self.master.read(&mut buf) {
                    seen.extend_from_slice(&buf[..n]);
                }
                let da = count(&seen, b"\x1b[0c") + count(&seen, b"\x1b[c");
                while da_sent < da {
                    let _ = self.master.write_all(b"\x1b[?1;2c");
                    da_sent += 1;
                }
                let cpr = count(&seen, b"\x1b[6n");
                while cpr_sent < cpr {
                    let _ = self.master.write_all(b"\x1b[1;1R");
                    cpr_sent += 1;
                }
                if !answered_bg && find(&seen, b"\x1b]11;?").is_some() {
                    let _ = self.master.write_all(b"\x1b]11;rgb:0000/0000/0000\x1b\\");
                    answered_bg = true;
                }
                if !answered_kitty && find(&seen, b"\x1b[?u").is_some() {
                    let _ = self.master.write_all(b"\x1b[?0u");
                    answered_kitty = true;
                }
            }
        }
        self.pending.clear();
    }

    fn trailer(&self) -> String {
        if self.is_fish {
            "; printf '\\n@@CAT@:%s:%s@@' $status $PWD\n".into()
        } else {
            "; printf '\\n@@CAT@:%s:%s@@' $? \"$PWD\"\n".into()
        }
    }

    /// Run one line, forwarding output to `sink` and keystrokes from `input`.
    pub fn run(
        &mut self,
        line: &str,
        sink: &mut dyn Write,
        interactive: bool,
    ) -> io::Result<Outcome> {
        write!(self.master, "{line}{}", self.trailer())?;
        let mut skipping = true;
        let mut typeahead = Vec::new();
        let mut status = None;
        let mut pwd = String::new();
        loop {
            let mut fds = [
                libc::pollfd {
                    fd: self.master.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: 0,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            let n = unsafe { libc::poll(fds.as_mut_ptr(), 2, 200) };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if fds[0].revents & (libc::POLLIN | libc::POLLHUP) != 0 {
                let mut buf = [0u8; 4096];
                match self.master.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        self.pending.extend_from_slice(&buf[..n]);
                        if skipping {
                            if let Some(pos) = self.pending.iter().position(|b| *b == b'\n') {
                                self.pending.drain(..=pos);
                                skipping = false;
                            } else {
                                self.pending.clear();
                            }
                        }
                        if let Some((before, st, dir)) = take_mark(&mut self.pending) {
                            sink.write_all(&before)?;
                            sink.flush()?;
                            status = st;
                            pwd = dir;
                            break;
                        }
                        let keep = partial_tail(&self.pending);
                        let cut = self.pending.len().saturating_sub(keep);
                        if cut > 0 {
                            sink.write_all(&self.pending[..cut])?;
                            sink.flush()?;
                            self.pending.drain(..cut);
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(e),
                }
            }
            if fds[1].revents & libc::POLLIN != 0 {
                let mut buf = [0u8; 256];
                let n = unsafe { libc::read(0, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
                if n > 0 {
                    for byte in &buf[..n as usize] {
                        if interactive || *byte == 0x03 {
                            self.master.write_all(&[*byte])?;
                        } else {
                            typeahead.push(*byte);
                        }
                    }
                }
            }
        }
        Ok(Outcome {
            status: status.unwrap_or(0),
            pwd,
            typeahead,
        })
    }

    /// Run and return the output (first echo line stripped).
    #[cfg(test)]
    pub fn capture(&mut self, line: &str) -> io::Result<String> {
        write!(self.master, "{line}{}", self.trailer())?;
        let _ = self.master.flush();
        let mut text = Vec::new();
        let mut skipping = true;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
        loop {
            if std::time::Instant::now() > deadline {
                break;
            }
            let mut fds = libc::pollfd {
                fd: self.master.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let n = unsafe { libc::poll(&mut fds, 1, 100) };
            if n < 0 {
                continue;
            }
            if fds.revents & (libc::POLLIN | libc::POLLHUP) != 0 {
                let mut chunk = [0u8; 4096];
                match self.master.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        text.extend_from_slice(&chunk[..n]);
                        if skipping {
                            if let Some(pos) = text.iter().position(|b| *b == b'\n') {
                                text.drain(..=pos);
                                skipping = false;
                            } else {
                                text.clear();
                            }
                        }
                        if let Some((before, _, _)) = take_mark(&mut text) {
                            text = before;
                            break;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(String::from_utf8_lossy(&text)
            .trim_end_matches(['\r', '\n'])
            .to_string())
    }
}

/// Find a strict marker `@@CAT@:<digits>:<pwd>@@`; the echoed printf format
/// uses `%s` and is rejected.
fn take_mark(buf: &mut Vec<u8>) -> Option<(Vec<u8>, Option<i32>, String)> {
    let mut search = 0;
    loop {
        let rel = find(&buf[search..], MARK)?;
        let start = search + rel;
        let after = start + MARK.len();
        let Some(colon_rel) = buf[after..].iter().position(|b| *b == b':') else {
            search = after;
            continue;
        };
        let colon = after + colon_rel;
        let status_bytes = &buf[after..colon];
        if status_bytes.is_empty() || !status_bytes.iter().all(|b| b.is_ascii_digit()) {
            search = after;
            continue;
        }
        let end_rel = find(&buf[colon + 1..], END)?;
        let end = colon + 1 + end_rel;
        let status = std::str::from_utf8(status_bytes)
            .ok()
            .and_then(|s| s.parse().ok());
        let pwd = String::from_utf8_lossy(&buf[colon + 1..end]).to_string();
        let before = buf[..start].to_vec();
        buf.drain(..end + END.len());
        return Some((before, status, pwd));
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

fn partial_tail(buf: &[u8]) -> usize {
    let max = MARK.len().min(buf.len());
    for keep in (1..=max).rev() {
        if buf[buf.len() - keep..] == MARK[..keep] {
            return keep;
        }
    }
    0
}

fn terminal_size() -> Option<libc::winsize> {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(0, libc::TIOCGWINSZ, &mut ws) == 0 {
            Some(ws)
        } else {
            None
        }
    }
}

fn openpty() -> io::Result<(OwnedFd, OwnedFd)> {
    unsafe {
        let mut master = 0;
        let mut slave = 0;
        if libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        ) != 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok((OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)))
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn have_fish() -> bool {
        std::process::Command::new("fish")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn fish_pty() -> Pty {
        let mut p = Pty::spawn(
            "fish",
            &["-i", "--no-config", "-C", "function fish_prompt; end"],
            true,
            &[],
        )
        .unwrap();
        p.drain(2000);
        p
    }
    #[test]
    fn forwards_output_and_reports_status() {
        if !have_fish() {
            return;
        }
        let mut p = fish_pty();
        let mut sink = Vec::new();
        let outcome = p.run("echo hi; false", &mut sink, false).unwrap();
        let text = String::from_utf8_lossy(&sink);
        assert!(text.contains("hi"), "{text:?}");
        assert!(text.contains("\rhi\r\n"), "{text:?}");
        assert!(!text.contains("\x1eCAT:"), "marker leaked");
        assert_eq!(outcome.status, 1);
    }

    #[test]
    fn capture_returns_command_output() {
        if !have_fish() {
            return;
        }
        let mut p = fish_pty();
        let text = p.capture("echo captured").unwrap();
        assert!(text.contains("captured"), "{text:?}");
    }
    #[test]
    fn bash_pty_runs_commands() {
        let mut p = Pty::spawn(
            "bash",
            &["--noprofile", "--norc", "-i"],
            false,
            &[("PS1", String::new()), ("PROMPT_COMMAND", String::new())],
        )
        .unwrap();
        p.drain(1000);
        let mut sink = Vec::new();
        let outcome = p.run("echo bashout; false", &mut sink, false).unwrap();
        let text = String::from_utf8_lossy(&sink);
        assert!(text.contains("bashout"), "{text:?}");
        assert_eq!(outcome.status, 1);
    }

    #[test]
    fn marker_rejects_echoed_format() {
        let mut buf = b"@@CAT@:%s:%s@@\r\nout\r\n@@CAT@:0:/tmp@@".to_vec();
        let (before, st, pwd) = take_mark(&mut buf).unwrap();
        assert_eq!(st, Some(0));
        assert_eq!(pwd, "/tmp");
        assert!(String::from_utf8_lossy(&before).contains("out"));
    }
}
