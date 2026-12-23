from _rt import now, now_ns, sleep

time = now
perf_counter = now
monotonic = now
process_time = now
thread_time = now
time_ns = now_ns
perf_counter_ns = now_ns
monotonic_ns = now_ns
process_time_ns = now_ns
thread_time_ns = now_ns

CLOCK_REALTIME = 0
_STRUCT_TM_ITEMS = 11
CLOCK_MONOTONIC = 1
CLOCK_PROCESS_CPUTIME_ID = 2
CLOCK_THREAD_CPUTIME_ID = 3

def clock_gettime(clk_id, /):
    return now()

def clock_gettime_ns(clk_id, /):
    return now_ns()

def get_clock_info(name, /):
    from types import SimpleNamespace
    return SimpleNamespace(adjustable=False, implementation="clock_gettime", monotonic=name != "time", resolution=1e-09)

class struct_time(tuple):
    n_fields = 11
    n_sequence_fields = 9
    n_unnamed_fields = 0
    __match_args__ = ("tm_year", "tm_mon", "tm_mday", "tm_hour", "tm_min", "tm_sec", "tm_wday", "tm_yday", "tm_isdst")

    def __new__(cls, sequence, dict=None):
        values = tuple(sequence)
        if len(values) < 9:
            raise TypeError(f"time.struct_time() takes an at least 9-sequence ({len(values)}-sequence given)")
        if len(values) > 11:
            raise TypeError(f"time.struct_time() takes an at most 11-sequence ({len(values)}-sequence given)")
        self = super().__new__(cls, values[:9])
        self.tm_zone = values[9] if len(values) > 9 else None
        self.tm_gmtoff = values[10] if len(values) > 10 else None
        return self

    tm_year = property(lambda self: self[0])
    tm_mon = property(lambda self: self[1])
    tm_mday = property(lambda self: self[2])
    tm_hour = property(lambda self: self[3])
    tm_min = property(lambda self: self[4])
    tm_sec = property(lambda self: self[5])
    tm_wday = property(lambda self: self[6])
    tm_yday = property(lambda self: self[7])
    tm_isdst = property(lambda self: self[8])

    def __repr__(self):
        return ("time.struct_time(tm_year=%d, tm_mon=%d, tm_mday=%d, tm_hour=%d, tm_min=%d, tm_sec=%d, tm_wday=%d, "
                "tm_yday=%d, tm_isdst=%d)" % tuple(self))

def _civil(days):
    # The date of a number of days since 1970
    z = days + 719468
    era = z // 146097
    doe = z - era * 146097
    yoe = (doe - doe // 1460 + doe // 36524 - doe // 146096) // 365
    doy = doe - (365 * yoe + yoe // 4 - yoe // 100)
    mp = (5 * doy + 2) // 153
    month = mp + 3 if mp < 10 else mp - 9
    year = yoe + era * 400 + (1 if month <= 2 else 0)
    return year, month, doy - (153 * mp + 2) // 5 + 1

def _days(year, month, day):
    year += (month - 1) // 12
    month = (month - 1) % 12 + 1
    y = year - 1 if month <= 2 else year
    era = y // 400
    yoe = y - era * 400
    doy = (153 * (month - 3 if month > 2 else month + 9) + 2) // 5 + day - 1
    return era * 146097 + yoe * 365 + yoe // 4 - yoe // 100 + doy - 719468

def _struct(seconds, offset, zone, dst):
    local = seconds + offset
    days = local // 86400
    rest = local - days * 86400
    year, month, day = _civil(days)
    return struct_time((year, month, day, rest // 3600, rest // 60 % 60, rest % 60, (days + 3) % 7,
                        days - _days(year, 1, 1) + 1, dst, zone, offset))

def _whole(seconds):
    if seconds is None:
        seconds = now()
    if not isinstance(seconds, (int, float)):
        raise TypeError(f"'{type(seconds).__name__}' object cannot be interpreted as an integer")
    if isinstance(seconds, float):
        if seconds != seconds:
            raise ValueError("Invalid value NaN (not a number)")
        seconds //= 1
    if not -1 << 63 <= seconds < 1 << 63:
        raise OverflowError("timestamp out of range for platform time_t")
    return int(seconds)

def gmtime(seconds=None, /):
    return _struct(_whole(seconds), 0, "UTC", 0)

# The local time zone, from the system's file

class _Zone:
    def __init__(self):
        self.times = []
        self.kinds = []
        self.first = (0, 0, "UTC")
        self.rule = ""

def _read_zone():
    import os
    zone = _Zone()
    name = os.getenv("TZ")
    if name is None:
        path = "/etc/localtime"
    elif name.startswith(":") or "/" in name or name:
        path = name.lstrip(":")
        if not path.startswith("/"):
            path = "/usr/share/zoneinfo/" + path
    else:
        return zone
    try:
        with open(path, "rb") as f:
            data = f.read()
        if data[:4] == b"TZif":
            _parse_zone(zone, data)
    except (OSError, IndexError, ValueError):
        pass
    return zone

def _number(data, at, size):
    return int.from_bytes(data[at:at + size], "big", signed=True)

def _parse_zone(zone, data):
    size = 4
    start = 0
    counts = [_number(data, 20 + 4 * i, 4) for i in range(6)]
    if data[4] >= 50:
        # The second part has 64-bit times.
        utc, std, leap, times, types, chars = counts
        start = 44 + times * 5 + types * 6 + chars + leap * 8 + std + utc
        counts = [_number(data, start + 20 + 4 * i, 4) for i in range(6)]
        size = 8
    utc, std, leap, times, types, chars = counts
    at = start + 44
    zone.times = [_number(data, at + size * i, size) for i in range(times)]
    at += size * times
    which = data[at:at + times]
    at += times
    names = at + 6 * types
    found = []
    for i in range(types):
        entry = at + 6 * i
        begin = names + data[entry + 5]
        found.append((_number(data, entry, 4), data[entry + 4], data[begin:data.index(b"\0", begin)].decode("ascii")))
    zone.kinds = [found[i] for i in which]
    standard = [k for k in found if not k[1]]
    zone.first = standard[0] if standard else found[0]
    if size == 8:
        zone.rule = data[names + chars + leap * 12 + std + utc:].decode("ascii").strip("\n")

_zone = None

def _local_zone():
    global _zone
    if _zone is None:
        _zone = _read_zone()
    return _zone

def _rule_day(text, year):
    # "M3.2.0/2": the time from the start of the year, in seconds
    day, _, clock = text.partition("/")
    hours = 2 * 3600
    if clock:
        parts = [int(x) for x in clock.split(":")]
        hours = abs(parts[0]) * 3600 + (parts[1] * 60 if len(parts) > 1 else 0)
        if clock.startswith("-"):
            hours = -hours
    first = _days(year, 1, 1)
    if day.startswith("M"):
        month, week, weekday = [int(x) for x in day[1:].split(".")]
        begin = _days(year, month, 1)
        at = begin + (weekday - (begin + 4) % 7) % 7 + 7 * (week - 1)
        while at >= _days(year, month + 1, 1):
            at -= 7
        return (at - first) * 86400 + hours
    n = int(day.lstrip("J"))
    if day.startswith("J"):
        leap = _days(year + 1, 1, 1) - first == 366
        return (n if leap and n >= 60 else n - 1) * 86400 + hours
    return n * 86400 + hours

def _rule_offset(text):
    # "EST5" gives the name, the offset and what follows.
    i = 0
    if text.startswith("<"):
        i = text.index(">") + 1
        name = text[1:i - 1]
    else:
        while i < len(text) and text[i].isalpha():
            i += 1
        name = text[:i]
    j = i
    while j < len(text) and (text[j].isdigit() or text[j] in "+-:"):
        j += 1
    offset = None
    if j > i:
        parts = [int(x) for x in text[i:j].lstrip("+-").split(":")]
        offset = parts[0] * 3600 + (parts[1] * 60 if len(parts) > 1 else 0) + (parts[2] if len(parts) > 2 else 0)
        if not text[i:j].startswith("-"):
            offset = -offset
    return name, offset, text[j:]

def _after_all(rule, seconds):
    parts = rule.split(",")
    name, offset, rest = _rule_offset(parts[0])
    if len(parts) < 3 or not rest:
        return offset, 0, name
    dst_name, dst_offset, _ = _rule_offset(rest)
    if dst_offset is None:
        dst_offset = offset + 3600
    year = _civil((seconds + offset) // 86400)[0]
    first = _days(year, 1, 1) * 86400
    begin = first + _rule_day(parts[1], year) - offset
    end = first + _rule_day(parts[2], year) - dst_offset
    inside = begin <= seconds < end if begin < end else not end <= seconds < begin
    return (dst_offset, 1, dst_name) if inside else (offset, 0, name)

def _kind_at(seconds):
    zone = _local_zone()
    times = zone.times
    if not times or seconds < times[0]:
        return zone.first
    if seconds >= times[-1]:
        if zone.rule:
            return _after_all(zone.rule, seconds)
        return zone.kinds[-1]
    lo, hi = 0, len(times)
    while lo < hi:
        mid = (lo + hi) // 2
        if seconds < times[mid]:
            hi = mid
        else:
            lo = mid + 1
    return zone.kinds[lo - 1]

def localtime(seconds=None, /):
    seconds = _whole(seconds)
    offset, dst, zone = _kind_at(seconds)
    return _struct(seconds, offset, zone, dst)

def mktime(t, /):
    if len(t) != 9:
        raise TypeError("mktime(): illegal time tuple argument")
    local = _days(t[0], t[1], t[2]) * 86400 + t[3] * 3600 + t[4] * 60 + t[5]
    want = t[8]
    best = None
    for guess in (local - 86400, local, local + 86400):
        offset, dst, _ = _kind_at(guess)
        at = local - offset
        now_offset, now_dst, _ = _kind_at(at)
        if now_offset == offset:
            if want < 0 or bool(now_dst) == bool(want):
                return float(at)
            best = at
    if best is None:
        best = local - _kind_at(local)[0]
    return float(best)

_WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
_MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
           "December"]

def asctime(t=None, /):
    if t is None:
        t = localtime()
    return f"{_WEEKDAYS[t[6]][:3]} {_MONTHS[t[1] - 1][:3]} {t[2]:2d} {t[3]:02d}:{t[4]:02d}:{t[5]:02d} {t[0]}"

def ctime(seconds=None, /):
    return asctime(localtime(seconds))

def _iso_week(year, yday, wday):
    week = (yday - 1 - wday + 10) // 7
    if week < 1:
        year -= 1
        first = _days(year, 1, 1)
        return _iso_week(year, _days(year + 1, 1, 1) - first, (wday - yday) % 7)
    if week == 53:
        first = (_days(year + 1, 1, 1) + 3) % 7
        if first <= 3:
            return year + 1, 1
    return year, week

def strftime(format, t=None, /):
    if t is None:
        t = localtime()
    year, month, day, hour, minute, second, wday, yday = (
        t[0], t[1] or 1, t[2] or 1, t[3], t[4], t[5], t[6], t[7] or 1)
    if not 1 <= month <= 12:
        raise ValueError("month out of range")
    if not 1 <= day <= 31:
        raise ValueError("day of month out of range")
    if not 0 <= hour <= 23:
        raise ValueError("hour out of range")
    if not 0 <= minute <= 59:
        raise ValueError("minute out of range")
    if not 0 <= second <= 61:
        raise ValueError("seconds out of range")
    out = []
    i, n = 0, len(format)
    while i < n:
        c = format[i]
        if c != "%" or i + 1 >= n:
            out.append(c)
            i += 1
            continue
        c = format[i + 1]
        i += 2
        pad = "0"
        if c in "-_^#" and i < n:
            pad = {"-": "", "_": " "}.get(c, "0")
            c = format[i]
            i += 1

        def number(value, width):
            return str(value).rjust(width, pad) if pad else str(value)

        if c == "Y":
            out.append(str(year))
        elif c == "m":
            out.append(number(month, 2))
        elif c == "d":
            out.append(number(day, 2))
        elif c == "H":
            out.append(number(hour, 2))
        elif c == "M":
            out.append(number(minute, 2))
        elif c == "S":
            out.append(number(second, 2))
        elif c == "I":
            out.append(number((hour + 11) % 12 + 1, 2))
        elif c == "p":
            out.append("AM" if hour < 12 else "PM")
        elif c == "P":
            out.append("am" if hour < 12 else "pm")
        elif c == "y":
            out.append(number(year % 100, 2))
        elif c == "C":
            out.append(number(year // 100, 2))
        elif c == "e":
            out.append(str(day).rjust(2))
        elif c == "k":
            out.append(str(hour).rjust(2))
        elif c == "l":
            out.append(str((hour + 11) % 12 + 1).rjust(2))
        elif c == "j":
            out.append(number(yday, 3))
        elif c == "a":
            out.append(_WEEKDAYS[wday][:3])
        elif c == "A":
            out.append(_WEEKDAYS[wday])
        elif c in "bh":
            out.append(_MONTHS[month - 1][:3])
        elif c == "B":
            out.append(_MONTHS[month - 1])
        elif c == "w":
            out.append(str((wday + 1) % 7))
        elif c == "u":
            out.append(str(wday + 1))
        elif c == "U":
            out.append(number((yday + 6 - (wday + 1) % 7) // 7, 2))
        elif c == "W":
            out.append(number((yday + 6 - wday) // 7, 2))
        elif c == "V":
            out.append(number(_iso_week(year, yday, wday)[1], 2))
        elif c == "G":
            out.append(str(_iso_week(year, yday, wday)[0]))
        elif c == "g":
            out.append(number(_iso_week(year, yday, wday)[0] % 100, 2))
        elif c in "Dx":
            out.append(f"{month:02d}/{day:02d}/{year % 100:02d}")
        elif c == "F":
            out.append(f"{year}-{month:02d}-{day:02d}")
        elif c in "TX":
            out.append(f"{hour:02d}:{minute:02d}:{second:02d}")
        elif c == "R":
            out.append(f"{hour:02d}:{minute:02d}")
        elif c == "r":
            out.append(f"{(hour + 11) % 12 + 1:02d}:{minute:02d}:{second:02d} {'AM' if hour < 12 else 'PM'}")
        elif c == "c":
            out.append(f"{_WEEKDAYS[wday][:3]} {_MONTHS[month - 1][:3]} {day:2d} {hour:02d}:{minute:02d}:{second:02d} {year}")
        elif c == "s":
            out.append(str(int(mktime(tuple(t)[:9]))))
        elif c == "z":
            offset = getattr(t, "tm_gmtoff", None)
            if offset is None:
                offset = 0 if len(t) < 9 or t[8] < 0 else -_zone_facts()["altzone" if t[8] else "timezone"]
            sign = "-" if offset < 0 else "+"
            offset = abs(offset)
            out.append(f"{sign}{offset // 3600:02d}{offset // 60 % 60:02d}")
        elif c == "Z":
            zone = getattr(t, "tm_zone", None)
            if zone is None:
                zone = "" if len(t) < 9 or t[8] < 0 else _zone_facts()["tzname"][1 if t[8] else 0]
            out.append(zone)
        elif c == "n":
            out.append("\n")
        elif c == "t":
            out.append("\t")
        elif c == "%":
            out.append("%")
        else:
            out.append("%" + c)
    return "".join(out)

def strptime(string, format="%a %b %d %H:%M:%S %Y", /):
    from _strptime import _strptime_time
    return _strptime_time(string, format)

def __getattr__(name):
    if name in ("timezone", "altzone", "daylight", "tzname"):
        return _zone_facts()[name]
    raise AttributeError(f"module 'time' has no attribute '{name}'")

def _zone_facts():
    year = gmtime()[0]
    kinds = [_kind_at((_days(year, m, 1)) * 86400) for m in (1, 7)]
    plain = [k for k in kinds if not k[1]] or kinds
    summer = [k for k in kinds if k[1]] or plain
    return {"timezone": -plain[0][0], "altzone": -summer[0][0], "daylight": int(kinds[0][1] or kinds[1][1]),
            "tzname": (plain[0][2], summer[0][2])}

def tzset():
    global _zone
    _zone = None
