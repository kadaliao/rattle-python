# TCP sockets. A program does one thing at a time, so a server answers its clients one after another. Unix sockets
# and UDP aren't here.

import io as _io
from enum import IntEnum as _IntEnum, IntFlag as _IntFlag
from _rt import (
    net_accept, net_address, net_close, net_connect, net_listen, net_look_up, net_no_delay, net_read, net_ready,
    net_set_timeout, net_shut_down, net_write,
)

class AddressFamily(_IntEnum):
    AF_UNSPEC = 0
    AF_UNIX = 1
    AF_INET = 2
    AF_INET6 = 10

class SocketKind(_IntEnum):
    SOCK_STREAM = 1
    SOCK_DGRAM = 2
    SOCK_RAW = 3

class AddressInfo(_IntFlag):
    AI_PASSIVE = 1
    AI_CANONNAME = 2
    AI_NUMERICHOST = 4
    AI_ADDRCONFIG = 32
    AI_NUMERICSERV = 1024

class MsgFlag(_IntFlag):
    MSG_OOB = 1
    MSG_PEEK = 2
    MSG_DONTWAIT = 64
    MSG_WAITALL = 256
    MSG_NOSIGNAL = 16384

AF_UNSPEC, AF_UNIX, AF_INET, AF_INET6 = AddressFamily
SOCK_STREAM, SOCK_DGRAM, SOCK_RAW = SocketKind
AI_PASSIVE, AI_CANONNAME, AI_NUMERICHOST, AI_ADDRCONFIG, AI_NUMERICSERV = AddressInfo
MSG_OOB, MSG_PEEK, MSG_DONTWAIT, MSG_WAITALL, MSG_NOSIGNAL = MsgFlag
IPPROTO_IP, IPPROTO_TCP, IPPROTO_UDP, IPPROTO_IPV6 = 0, 6, 17, 41
SOL_SOCKET, SO_REUSEADDR, SO_ERROR, SO_BROADCAST, SO_SNDBUF, SO_RCVBUF, SO_KEEPALIVE, SO_LINGER, SO_REUSEPORT = (
    1, 2, 4, 6, 7, 8, 9, 13, 15)
TCP_NODELAY, TCP_KEEPIDLE, TCP_KEEPINTVL, TCP_KEEPCNT, IPV6_V6ONLY = 1, 4, 5, 6, 26
SHUT_RD, SHUT_WR, SHUT_RDWR = 0, 1, 2
SOMAXCONN = 4096
INADDR_ANY = 0
EAI_AGAIN, EAI_FAMILY, EAI_NONAME, EAI_SERVICE = -3, -6, -2, -8
has_ipv6 = True
has_dualstack_ipv6 = lambda: False

error = OSError
timeout = TimeoutError

class gaierror(OSError):
    pass

class herror(OSError):
    pass

_default_timeout = None
_GLOBAL_DEFAULT_TIMEOUT = object()

def getdefaulttimeout():
    return _default_timeout

def setdefaulttimeout(timeout, /):
    global _default_timeout
    _default_timeout = timeout

def _seconds(timeout):
    return -1.0 if timeout is None else float(timeout)

class socket:
    def __init__(self, family=-1, type=-1, proto=-1, fileno=None):
        self.family = AF_INET if family == -1 else AddressFamily(family)
        self.type = SOCK_STREAM if type == -1 else SocketKind(type)
        self.proto = 0 if proto == -1 else proto
        if self.type is not SOCK_STREAM or self.family not in (AF_INET, AF_INET6):
            raise OSError(97, "Address family not supported by protocol")
        self._number = -1 if fileno is None else fileno
        self._timeout = _default_timeout
        self._no_delay = False
        self._files = 0
        self._closed = False

    def __enter__(self):
        return self

    def __exit__(self, *args):
        if not self._closed:
            self.close()

    def __repr__(self):
        closed = "[closed] " if self._closed else ""
        return (f"<{type(self).__module__}.{type(self).__qualname__} {closed}fd={self.fileno()}, "
                f"family={self.family:d}, type={self.type:d}, proto={self.proto}>")

    def __getstate__(self):
        raise TypeError(f"cannot pickle {type(self).__name__!r} object")

    def _open(self):
        if self._number < 0:
            if self._closed:
                raise OSError(9, "Bad file descriptor")
            raise OSError(107, "Transport endpoint is not connected")
        return self._number

    def _connected(self, number):
        self._number = number
        if self._timeout is not None:
            net_set_timeout(number, _seconds(self._timeout))
        if self._no_delay:
            net_no_delay(number, True)

    # A socket listens from here on, as only that finds its port.
    def bind(self, address, /):
        host, port = address[:2]
        if not isinstance(port, int):
            raise TypeError(f"'{type(port).__name__}' object cannot be interpreted as an integer")
        self._number = net_listen(host or ("::" if self.family is AF_INET6 else ""), port)

    def listen(self, backlog=None, /):
        self._open()

    def accept(self):
        number, address = net_accept(self._open(), _seconds(self._timeout))
        out = socket(self.family, self.type, self.proto, fileno=number)
        return out, address

    def connect(self, address, /):
        host, port = address[:2]
        self._connected(net_connect(host, port, _seconds(self._timeout)))

    def connect_ex(self, address, /):
        try:
            self.connect(address)
        except OSError as e:
            return e.errno or 11
        return 0

    def getsockname(self):
        if self._number < 0:
            return ("::", 0, 0, 0) if self.family is AF_INET6 else ("0.0.0.0", 0)
        return net_address(self._number, False)

    def getpeername(self):
        return net_address(self._open(), True)

    def recv(self, bufsize, flags=0, /):
        if bufsize < 0:
            raise ValueError("negative buffersize in recv")
        return net_read(self._open(), bufsize)

    def recv_into(self, buffer, nbytes=0, flags=0, /):
        data = self.recv(nbytes or len(buffer))
        buffer[:len(data)] = data
        return len(data)

    def recvfrom(self, bufsize, flags=0, /):
        return self.recv(bufsize), None

    def send(self, data, flags=0, /):
        return net_write(self._open(), bytes(data))

    def sendall(self, data, flags=0, /):
        net_write(self._open(), bytes(data))

    def sendfile(self, file, offset=0, count=None):
        if offset:
            file.seek(offset)
        data = file.read() if count is None else file.read(count)
        self.sendall(data)
        return len(data)

    def settimeout(self, value, /):
        if value is not None and value < 0:
            raise ValueError("Timeout value out of range")
        self._timeout = value
        if self._number >= 0:
            net_set_timeout(self._number, _seconds(value))

    def gettimeout(self):
        return self._timeout

    @property
    def timeout(self):
        return self._timeout

    def setblocking(self, flag, /):
        self.settimeout(None if flag else 0.0)

    def getblocking(self):
        return self._timeout != 0.0

    def setsockopt(self, level, option, value, optlen=None, /):
        if level == IPPROTO_TCP and option == TCP_NODELAY:
            self._no_delay = bool(value)
            if self._number >= 0:
                net_no_delay(self._number, self._no_delay)

    def getsockopt(self, level, option, buflen=0, /):
        if level == IPPROTO_TCP and option == TCP_NODELAY:
            return int(self._no_delay)
        return 0

    def shutdown(self, how, /):
        net_shut_down(self._open(), how)

    def fileno(self):
        return self._number

    def set_inheritable(self, inheritable, /):
        pass

    def get_inheritable(self):
        return False

    def detach(self):
        number, self._number = self._number, -1
        self._closed = True
        return number

    # Files that makefile() gave keep the connection open.
    def close(self):
        self._closed = True
        if self._files <= 0:
            self._let_go()

    def _let_go(self):
        number, self._number = self._number, -1
        if number >= 0:
            net_close(number)

    def _file_closed(self):
        if self._files > 0:
            self._files -= 1
        if self._closed:
            self.close()

    def makefile(self, mode="r", buffering=None, *, encoding=None, errors=None, newline=None):
        if not set(mode) <= {"r", "w", "b"}:
            raise ValueError(f"invalid mode {mode!r} (only r, w, b allowed)")
        self._files += 1
        file = SocketIO(self, mode, buffering != 0)
        if "b" in mode:
            return file
        return _TextFile(file, encoding or "utf-8", errors or "strict", newline)

SocketType = socket

# What makefile() gives. It keeps what it read too much, and collects what is written until flush().
class SocketIO(_io.BufferedIOBase):
    def __init__(self, sock, mode, buffered=True):
        self._sock = sock
        self.mode = mode if "b" in mode else mode + "b"
        self._reads = "r" in mode or "w" not in mode
        self._writes = "w" in mode
        self._buffered = buffered
        self._rest = b""
        self._at = 0
        self._out = []
        self._waiting = 0

    @property
    def name(self):
        return self._sock.fileno()

    def readable(self):
        return self._reads

    def writable(self):
        return self._writes

    def fileno(self):
        self._checkClosed()
        return self._sock.fileno()

    def _more(self):
        data = self._sock.recv(65536)
        self._rest = self._rest[self._at:] + data
        self._at = 0
        return len(data) > 0

    def read(self, size=-1, /):
        self._checkClosed()
        if size is None or size < 0:
            while self._more():
                pass
            size = len(self._rest)
        else:
            while len(self._rest) - self._at < size and self._more():
                pass
        out = self._rest[self._at:self._at + size]
        self._at += len(out)
        return out

    def read1(self, size=-1, /):
        self._checkClosed()
        if self._at == len(self._rest):
            self._more()
        end = len(self._rest) if size is None or size < 0 else self._at + size
        out = self._rest[self._at:end]
        self._at += len(out)
        return out

    def peek(self, size=0, /):
        self._checkClosed()
        if self._at == len(self._rest):
            self._more()
        return self._rest[self._at:]

    def readinto(self, buffer, /):
        data = self.read(len(buffer))
        buffer[:len(data)] = data
        return len(data)

    def readline(self, size=-1, /):
        self._checkClosed()
        limit = -1 if size is None else size
        seen = 0
        while True:
            end = self._rest.find(b"\n", self._at + seen)
            if end >= 0:
                end += 1
            elif limit >= 0 and len(self._rest) - self._at >= limit:
                end = self._at + limit
            else:
                seen = len(self._rest) - self._at
                if self._more():
                    continue
                end = len(self._rest)
            if limit >= 0:
                end = min(end, self._at + limit)
            out = self._rest[self._at:end]
            self._at = end
            return out

    def __iter__(self):
        return self

    def __next__(self):
        line = self.readline()
        if not line:
            raise StopIteration
        return line

    def readlines(self, hint=-1, /):
        return list(self)

    def write(self, data, /):
        self._checkClosed()
        data = bytes(data)
        if self._buffered and len(data) < 65536:
            self._out.append(data)
            self._waiting += len(data)
            if self._waiting >= 65536:
                self.flush()
        else:
            self.flush()
            self._sock.sendall(data)
        return len(data)

    def writelines(self, lines, /):
        for line in lines:
            self.write(line)

    def flush(self):
        if self._out:
            data = b"".join(self._out)
            self._out = []
            self._waiting = 0
            self._sock.sendall(data)

    def close(self):
        if self.closed:
            return
        try:
            super().close()
        finally:
            self._sock._file_closed()

class _TextFile:
    def __init__(self, file, encoding, errors, newline):
        self.buffer = file
        self.encoding = encoding
        self.errors = errors
        self.newlines = None
        self._newline = newline

    def _text(self, data):
        text = data.decode(self.encoding, self.errors)
        return text.replace("\r\n", "\n") if self._newline is None else text

    def read(self, size=-1, /):
        return self._text(self.buffer.read(size))

    def readline(self, size=-1, /):
        return self._text(self.buffer.readline(size))

    def readlines(self, hint=-1, /):
        return list(self)

    def __iter__(self):
        return self

    def __next__(self):
        line = self.readline()
        if not line:
            raise StopIteration
        return line

    def write(self, text, /):
        self.buffer.write(text.encode(self.encoding, self.errors))
        return len(text)

    def flush(self):
        self.buffer.flush()

    def close(self):
        self.buffer.close()

    @property
    def closed(self):
        return self.buffer.closed

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()

def fromfd(fd, family, type, proto=0):
    return socket(family, type, proto, fileno=fd)

def create_connection(address, timeout=_GLOBAL_DEFAULT_TIMEOUT, source_address=None, *, all_errors=False):
    out = socket(AF_INET6 if ":" in address[0] else AF_INET)
    if timeout is not _GLOBAL_DEFAULT_TIMEOUT:
        out.settimeout(timeout)
    out.connect(address)
    return out

def create_server(address, *, family=AF_INET, backlog=None, reuse_port=False, dualstack_ipv6=False):
    out = socket(family)
    out.bind(address)
    out.listen()
    return out

def getaddrinfo(host, port, family=0, type=0, proto=0, flags=0):
    if isinstance(host, bytes):
        host = host.decode("ascii")
    number = 0 if port is None else int(port)
    found = net_look_up(host or ("0.0.0.0" if flags & 1 else "127.0.0.1"), number)
    out = []
    for is_v6, address in found:
        kind = AF_INET6 if is_v6 else AF_INET
        if family in (0, kind):
            place = (address, number, 0, 0) if is_v6 else (address, number)
            for way, protocol in ((SOCK_STREAM, 6), (SOCK_DGRAM, 17)):
                if type in (0, way):
                    out.append((kind, way, protocol, "", place))
    if not out:
        raise gaierror(-2, "Name or service not known")
    return out

def gethostbyname(hostname, /):
    return getaddrinfo(hostname, 0, AF_INET, SOCK_STREAM)[0][4][0]

def gethostbyname_ex(hostname, /):
    return hostname, [], [i[4][0] for i in getaddrinfo(hostname, 0, AF_INET, SOCK_STREAM)]

def gethostbyaddr(ip, /):
    return ip, [], [ip]

def getnameinfo(address, flags, /):
    return address[0], str(address[1])

def gethostname():
    try:
        with open("/etc/hostname") as file:
            return file.read().strip() or "localhost"
    except OSError:
        return "localhost"

def getfqdn(name=""):
    name = name.strip()
    return gethostname() if not name or name in ("0.0.0.0", "::") else name

def htons(x, /):
    return (x & 255) << 8 | x >> 8

ntohs = htons

def htonl(x, /):
    return int.from_bytes(x.to_bytes(4, "big"), "little")

ntohl = htonl

def inet_aton(address, /):
    parts = address.split(".")
    if len(parts) != 4 or not all(p.isdigit() and int(p) < 256 for p in parts):
        raise OSError("illegal IP address string passed to inet_aton")
    return bytes(map(int, parts))

def inet_ntoa(packed, /):
    if len(packed) != 4:
        raise OSError("packed IP wrong length")
    return ".".join(map(str, packed))

def inet_pton(family, address, /):
    from ipaddress import ip_address
    try:
        found = ip_address(address)
    except ValueError:
        found = None
    if found is None or found.version != (6 if family == AF_INET6 else 4):
        raise OSError("illegal IP address string passed to inet_pton")
    return found.packed

def inet_ntop(family, packed, /):
    from ipaddress import ip_address
    if len(packed) != (16 if family == AF_INET6 else 4):
        raise ValueError("invalid length of packed IP address string")
    return str(ip_address(bytes(packed)))
