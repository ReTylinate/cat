//! Quirks: the hunt, the nap frame, the shutdown sprint.

use std::io::Write;
use std::time::Duration;

const FISH: &[&str] = &[
    "       __\n  ___ /  \\\n (   /    )\n  \\_\\_\\_/\n",
    "      __\n ___ /  \\\n(   /    )\n \\_\\_\\_/\n",
];

const CAT_CROUCH: &str = " /\\_/\\\n( o.o )\n > ^ <";
const CAT_POUNCE: &str = " /\\_/\\\n( O.O )/\n > ^ <";
const SPARED: &str = "~ fish spared ~";
pub const EATEN: &str = "Fish eaten :3";

pub enum Hunt {
    Ate,
    Spared,
}

struct Raw(libc::termios);

impl Raw {
    fn on() -> Option<Self> {
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut t) != 0 {
                return None;
            }
            let orig = std::ptr::read(&t);
            t.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG);
            t.c_cc[libc::VMIN] = 1;
            t.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(0, libc::TCSANOW, &t) != 0 {
                return None;
            }
            Some(Self(orig))
        }
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.0);
        }
    }
}

fn ctrl_c_hit(timeout: Duration) -> bool {
    let mut fd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
    let n = unsafe { libc::poll(&mut fd, 1, ms) };
    if n <= 0 {
        return false;
    }
    let mut b = [0u8; 1];
    let r = unsafe { libc::read(0, b.as_mut_ptr() as *mut libc::c_void, 1) };
    r == 1 && b[0] == 0x03
}

pub fn hunt(out: &mut impl Write, enabled: bool) -> std::io::Result<Hunt> {
    if !enabled {
        writeln!(out, "Yummy")?;
        return Ok(Hunt::Ate);
    }
    let _raw = Raw::on();
    writeln!(out, "Yummy")?;
    writeln!(out, "Hunting fish")?;
    out.flush()?;
    for n in (1..=10).rev() {
        write!(out, "{n}\r\n")?;
        out.flush()?;
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while std::time::Instant::now() < deadline {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if ctrl_c_hit(left) {
                writeln!(out, "{}", SPARED)?;
                return Ok(Hunt::Spared);
            }
        }
    }
    for frame in [FISH[0], CAT_CROUCH, FISH[1], CAT_POUNCE] {
        write!(out, "{frame}\r\n")?;
        out.flush()?;
        std::thread::sleep(Duration::from_millis(120));
    }
    Ok(Hunt::Ate)
}

pub fn congratulate(out: &mut impl Write, fed: bool) -> std::io::Result<()> {
    if fed {
        writeln!(out, "{}", EATEN)?;
        writeln!(
            out,
            "Run cat cat for instructions on how to get fish back (if you even need to!)"
        )?;
    }
    Ok(())
}

const RUN: &[&str] = &[
    "       /\\_/\\      ",
    "      ( o.o )     ",
    "       > ^ <  ..  ",
    "  /\\_/\\  ..       ",
    " ( o.o )           ",
    "  > ^ <  bye      ",
];

pub fn sprint(out: &mut impl Write) {
    let _ = out.flush();
    for frame in RUN {
        let _ = write!(out, "\r{}\x1b[K", frame);
        let _ = out.flush();
        std::thread::sleep(Duration::from_millis(60));
    }
    let _ = writeln!(out, "\r\x1b[K\u{1e}  > ^ <  bye");
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunt_without_animation() {
        let mut out = Vec::new();
        assert!(matches!(hunt(&mut out, false).unwrap(), Hunt::Ate));
        assert!(String::from_utf8_lossy(&out).contains("Yummy"));
    }
}
