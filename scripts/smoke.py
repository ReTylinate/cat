#!/usr/bin/env python3
"""End-to-end smoke test of cat in a pty. Linux only."""
import fcntl
import os
import pty
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import time

ROOTDIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGET = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOTDIR, "target"))
SRC_BIN = os.path.join(TARGET, "debug", "catsh")
TRI_BIN = os.environ.get("TRI_BIN")
if not TRI_BIN:
    candidate = os.path.join(TARGET, "debug", "tricolon")
    TRI_BIN = candidate if os.path.exists(candidate) else None

ROOT = tempfile.mkdtemp(prefix="cat-smoke-")
HOME = os.path.join(ROOT, "home")
BINPATH = os.path.join(ROOT, "bin")
NBIN = os.path.join(ROOT, "nofish")
INSTALL = os.path.join(ROOT, "install")
for d in (HOME, BINPATH, NBIN, INSTALL,
          os.path.join(ROOT, "cfg", "fish"), os.path.join(ROOT, "state"),
          os.path.join(ROOT, "data")):
    os.makedirs(d, exist_ok=True)

for tool in ("bash", "cat", "sh", "printf", "stty", "curl", "bsdtar", "sha256sum",
             "mv", "rm", "mkdir", "chmod", "getent", "sed", "grep", "zstd", "env", "sudo"):
    src = shutil.which(tool)
    if src:
        os.symlink(src, os.path.join(NBIN, tool))

BIN = os.path.join(INSTALL, "catsh")
CAT = os.path.join(INSTALL, "cat")
THREE = os.path.join(INSTALL, ":3")


def install_copy():
    shutil.copy(SRC_BIN, BIN)
    if not os.path.lexists(CAT):
        os.symlink(BIN, CAT)
    if TRI_BIN and not os.path.lexists(THREE):
        os.symlink(TRI_BIN, THREE)


install_copy()

ENV = os.environ.copy()
ENV.update(
    HOME=HOME,
    XDG_CONFIG_HOME=os.path.join(ROOT, "cfg"),
    XDG_STATE_HOME=os.path.join(ROOT, "state"),
    XDG_DATA_HOME=os.path.join(ROOT, "data"),
    TERM="xterm-256color",
    PATH=f"{INSTALL}:{BINPATH}:{os.environ.get('PATH', '')}",
)
# No fish on this PATH: the nofish dir only links the essentials.
STARVE_ENV = dict(ENV, PATH=f"{INSTALL}:{NBIN}")

# A pre-existing fish config so restore has something to prove.
with open(os.path.join(ROOT, "cfg", "fish", "config.fish"), "w") as f:
    f.write("set -gx SMOKE_VAR restored\nabbr -a gs 'git status'\n")

failures = []


def start(*args, env=None):
    pid, fd = pty.fork()
    if pid == 0:
        os.execvpe(BIN, [BIN, *args], env or ENV)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
    return pid, fd


class Session:
    def __init__(self, *args, env=None):
        self.pid, self.fd = start(*args, env=env)
        self.buf = b""
        self.scan = 0

    def read(self, timeout=0.2):
        r, _, _ = select.select([self.fd], [], [], timeout)
        if not r:
            return b""
        try:
            chunk = os.read(self.fd, 65536)
        except OSError:
            return b""
        self.buf += chunk
        sys.stdout.write(chunk.decode("utf-8", "replace"))
        return chunk

    def expect(self, needle, since=None, timeout=40):
        start_at = self.scan if since is None else since
        end = time.time() + timeout
        while time.time() < end:
            idx = self.buf.find(needle.encode(), start_at)
            if idx >= 0:
                self.scan = idx + len(needle.encode())
                return True
            if not self.read(0.2) and time.time() > end - 0.1:
                break
        print(f"EXPECT fail {needle!r}")
        print("  found=", self.buf.find(needle.encode()), "scan=", start_at, "len=", len(self.buf))
        print("  from scan:", self.buf[start_at:start_at + 300])
        print("  tail:", self.buf[-200:])
        failures.append(f"missing {needle!r}")
        self.scan = len(self.buf)
        return False

    def mark(self):
        return self.scan

    def cmd(self, text, expected, prompt=":3 "):
        self.send(text + "\r")
        self.expect(expected)
        self.expect(prompt)

    def send(self, text):
        os.write(self.fd, text.encode())

    def wait(self, timeout=20):
        end = time.time() + timeout
        while time.time() < end:
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                return status
            self.read(0.2)
        os.kill(self.pid, 9)
        return None


def check(cond, msg):
    if not cond:
        failures.append(msg)


def fed():
    return os.path.exists(os.path.join(ROOT, "cfg", "cat", "stomach", "fish"))


def run(*args, timeout=120, env=None):
    return subprocess.run([BIN, *args], env=env or ENV, capture_output=True, timeout=timeout)


# 0. Ensure a system fish exists to hunt.
if not shutil.which("fish"):
    subprocess.run(["pacman", "-S", "--noconfirm", "fish"], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
FISH_BIN = shutil.which("fish")
PRISTINE = os.path.join(ROOT, "fish.pristine")
shutil.copy(FISH_BIN, PRISTINE)

# 1. First run with system fish: hunts silently, eats, backs up the config.
s = Session("--no-chsh", "--no-hunter")
s.expect("Welcome to cat")
s.expect("Fish detected on your system")
s.expect("Fish eaten")
check(fed(), "first run did not eat the fish")
check(os.path.exists(os.path.join(ROOT, "cfg", "cat", "stomach", "configs", "config.fish")),
      "config was not backed up")
prompt_at = s.mark()
s.expect(":3 ", prompt_at)
s.cmd("echo (math 6+36)", "42")
s.cmd("fish! echo (string upper abc)", "ABC")
s.cmd("bash! echo $((7*7))", "49")
if TRI_BIN:
    s.cmd(":3 -c -u", "armed")
    s.cmd("echo Left", "Weft")
s.cmd("gs", "git status")
s.send("exit\r")
check(s.wait() in (0, None), "clean exit failed")

# 1b. Prompt toggle and the idle nap.
CWD = os.getcwd()
SHORT = "/".join("" if i == 0 else part[:1] for i, part in enumerate(CWD.split("/")))
with open(os.path.join(ROOT, "cfg", "cat", "config.toml"), "w") as f:
    f.write("nap_secs = 1\n")
s = Session("--no-chsh", "--no-hunter")
s.expect(":3 ")
s.send("\x1bp")
s.expect(f":3 {SHORT}> ")
s.send("\x1bp")
s.expect(f":3 {CWD}> ")
s.send("\x1bp")
s.expect("@")
s.expect("zzz", timeout=8)
s.cmd("echo (math 20+22)", "42")
s.send("exit\r")
s.wait()

# 2. Second launch with a new fish outside: crash, both erased, cat uninstalls.
shutil.copy(PRISTINE, os.path.join(BINPATH, "fish"))
s = Session("--no-chsh", "--no-hunter")
s.expect("Two fish?")
s.expect("uninstalling itself")
status = s.wait(timeout=120)
check(status is not None and os.WIFSIGNALED(status) and os.WTERMSIG(status) == 11,
      f"expected SIGSEGV crash, got {status}")
check(not fed(), "crash left a fish inside")
check(not os.path.exists(os.path.join(BINPATH, "fish")), "crash left the outside fish")
check(not os.path.exists(BIN), "cat did not remove itself after overeating")
restored = os.path.join(ROOT, "cfg", "fish", "config.fish")
check(os.path.exists(restored) and "SMOKE_VAR restored" in open(restored).read(),
      "config was not restored after the crash")

# 3. Starving runs, three of them, from a reinstall.
install_copy()
check(os.path.exists(BIN), "reinstall failed")
for n in (1, 2):
    s = Session("--no-chsh", "--no-hunter", env=STARVE_ENV)
    s.expect("cat is starving" if n == 1 else "forgot how to hunt")
    if n == 1:
        prompt_at = s.mark()
        s.expect(":< ", prompt_at)
        position = s.mark()
        s.send("echo $((6*7))\r")
        s.expect("42", position)
    s.send("exit\r")
    s.wait()

s = Session("--no-chsh", "--no-hunter", env=STARVE_ENV)
s.expect("three strikes")
s.expect("uninstalling itself")
s.wait()
check(not os.path.exists(BIN), "cat did not remove itself after three starving launches")

# 4. -if feeds without a countdown, without needing a system fish.
install_copy()
out = run("-if", "4.9.3", env=STARVE_ENV)
check(out.returncode == 0, f"-if failed: {out.stderr.decode()[:400]}")
check(fed(), "-if did not feed the cat")
check(b"Yummy" in out.stdout, "missing Yummy")

# 5. restore puts fish back, cat stays hungry.
FISH_DIR = os.path.join(HOME, ".local", "bin")
MANIFEST = os.path.join(ROOT, "cfg", "cat", "stomach", "manifest.json")
check(os.path.exists(MANIFEST), "manifest missing before restore")
out = run("--restore-fish", env=STARVE_ENV)
check(out.returncode == 0, f"restore failed: {out.stderr.decode()[:300]}")
check(os.path.exists(FISH_BIN), "restore did not return the fish")
check(not fed(), "restore left a fish inside")

# 6. cat cat works, cat --help is coreutils.
out = run("cat", env=STARVE_ENV)
check(b"con-cat-enated" in out.stdout, "cat cat help missing")
out = run("--help", env=STARVE_ENV)
check(b"Concatenate FILE" in out.stdout, "cat --help was not coreutils")

print("\n" + ("FAIL" if failures else "ok") + f": {len(failures)} problem(s)")
for f in failures:
    print(" -", f)
shutil.rmtree(ROOT, ignore_errors=True)
sys.exit(1 if failures else 0)
