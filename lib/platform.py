import collections
import os
import sys

uname_result = collections.namedtuple("uname_result", "system node release version machine")

def system():
    return "Linux"

def node():
    return ""

def release():
    return ""

def version():
    return ""

def machine():
    return "x86_64"

def processor():
    return ""

def architecture(executable="", bits="", linkage=""):
    return ("64bit", "ELF")

def uname():
    return uname_result("Linux", "", "", "", "x86_64")

def platform(aliased=False, terse=False):
    return "Linux-x86_64"

def python_implementation():
    return "Rattle"

def python_version():
    return "3.13.0"

def python_version_tuple():
    return ("3", "13", "0")

def python_branch():
    return ""

def python_revision():
    return ""

def python_build():
    return ("main", "")

def python_compiler():
    return ""

def mac_ver(release="", versioninfo=("", "", ""), machine=""):
    return release, versioninfo, machine

def win32_ver(release="", version="", csd="", ptype=""):
    return release, version, csd, ptype

def libc_ver(executable=None, lib="", version="", chunksize=16384):
    return ("glibc", "2.35")

def win32_edition():
    return None

def win32_is_iot():
    return False
