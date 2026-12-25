import os, pty, time, select, signal, re, fcntl, termios, struct, sys

BIN = "/Volumes/Samsung SSD 850 EVO 500G/portnet/target/debug/portnet"
def set_winsize(fd, rows=40, cols=120):
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

def drain(fd, dur=0.4):
    out = b""; end = time.time()+dur
    while time.time() < end:
        r,_,_ = select.select([fd],[],[],0.1)
        if not r: continue
        try:
            c = os.read(fd, 65536)
            if not c: break
            out += c
        except OSError: break
    return out

def clean(b):
    t = re.sub(rb'\x1b\[[0-9;?]*[ -/]*[@-~]', b'', b)
    t = re.sub(rb'\x1b[()][0-9A-B]', b'', t)
    t = re.sub(rb'[\x00-\x08\x0b-\x1f\x7f]', b'', t)
    return t.decode('utf-8','replace')

pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"
    os.execv(BIN, [BIN])
set_winsize(fd)
drain(fd, 2.5)
steps = [(0.3,b'/'),(0.4,b'18399'),(0.4,b'\r'),(0.6,b'k'),(0.6,b'y'),(0.8,b'q')]
snaps=[]
for d,k in steps:
    time.sleep(d)
    try: os.write(fd,k)
    except OSError: break
    snaps.append((k, drain(fd,0.8)))
try: os.kill(pid, signal.SIGKILL)
except OSError: pass
try: os.waitpid(pid,0)
except OSError: pass
os.close(fd)
for k,s in snaps:
    txt = clean(s)
    lines=[l for l in txt.split('\n') if l.strip()]
    print(f"--- after {k!r} ---")
    print('\n'.join(lines[-12:]))
