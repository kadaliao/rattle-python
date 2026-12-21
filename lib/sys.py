from _rt import standard_file, program_args

argv = program_args()
stdin = standard_file(0)
stdout = standard_file(1)
stderr = standard_file(2)
maxsize = 9223372036854775807
maxunicode = 1114111
platform = "linux"
version = "3.13.0 (rattle-python)"
version_info = (3, 13, 0, "final", 0)
byteorder = "little"
path = []
modules = {}
executable = ""

def exit(code=None):
    raise SystemExit(code)

def getrecursionlimit():
    return 1000

def setrecursionlimit(n):
    pass

def intern(s):
    return s
