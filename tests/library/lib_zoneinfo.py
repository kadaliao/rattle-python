# Time zones, which come from the system's files.
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError, available_timezones
import zoneinfo

shanghai = ZoneInfo("Asia/Shanghai")
new_york = ZoneInfo("America/New_York")
print(shanghai, repr(new_york), shanghai.key)
print(ZoneInfo("Asia/Shanghai") is shanghai)

noon = datetime(2024, 7, 1, 12, tzinfo=new_york)
print(noon, noon.tzname(), noon.dst())
print(noon.astimezone(shanghai))
winter = datetime(2024, 1, 1, 12, tzinfo=new_york)
print(winter, winter.tzname(), winter.utcoffset())

# The hour that comes twice, and the one that never comes
twice = datetime(2024, 11, 3, 1, 30, tzinfo=new_york)
print(twice.utcoffset(), twice.replace(fold=1).utcoffset())
print(datetime(2024, 3, 10, 2, 30, tzinfo=new_york).astimezone(timezone.utc))
start = datetime(2024, 3, 10, 6, tzinfo=timezone.utc)
for hours in range(3):
    print((start + timedelta(hours=hours)).astimezone(new_york))

# Long after the file's last change, and long before its first
print(datetime(2090, 7, 1, tzinfo=new_york).utcoffset(), datetime(1800, 1, 1, tzinfo=shanghai).utcoffset())

names = available_timezones()
print(len(names) > 300, "Asia/Shanghai" in names, "posixrules" in names)
for wrong in ("Nowhere/City", "../etc/passwd", "/etc/passwd"):
    try:
        print(ZoneInfo(wrong))
    except (ZoneInfoNotFoundError, ValueError) as e:
        print(type(e).__name__)
print(len(zoneinfo.TZPATH) > 0)
