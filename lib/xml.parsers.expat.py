# The Expat XML parser, written in Python. It has what pyexpat has, except that it doesn't read external entities or
# check a document against its DTD.

import codecs

from xml.parsers.expat import errors, model

EXPAT_VERSION = "expat_2.7.4"
version_info = (2, 7, 4)
native_encoding = "UTF-8"
features = [("sizeof(XML_Char)", 1), ("sizeof(XML_LChar)", 1), ("XML_DTD", 0), ("XML_CONTEXT_BYTES", 1024),
            ("XML_NS", 0)]
XML_PARAM_ENTITY_PARSING_NEVER = 0
XML_PARAM_ENTITY_PARSING_UNLESS_STANDALONE = 1
XML_PARAM_ENTITY_PARSING_ALWAYS = 2


class ExpatError(Exception):
    pass


error = ExpatError


def ErrorString(code):
    return errors.messages.get(code)


_HANDLERS = (
    "StartElementHandler", "EndElementHandler", "ProcessingInstructionHandler", "CharacterDataHandler",
    "UnparsedEntityDeclHandler", "NotationDeclHandler", "StartNamespaceDeclHandler", "EndNamespaceDeclHandler",
    "CommentHandler", "StartCdataSectionHandler", "EndCdataSectionHandler", "DefaultHandler",
    "DefaultHandlerExpand", "NotStandaloneHandler", "ExternalEntityRefHandler", "StartDoctypeDeclHandler",
    "EndDoctypeDeclHandler", "EntityDeclHandler", "XmlDeclHandler", "ElementDeclHandler", "AttlistDeclHandler",
    "SkippedEntityHandler",
)

_PREDEFINED = {"lt": "<", "gt": ">", "amp": "&", "quot": '"', "apos": "'"}
_XML_NS = "http://www.w3.org/XML/1998/namespace"
_XMLNS_NS = "http://www.w3.org/2000/xmlns/"
_SPACE = " \t\r\n"


def _name_start(c):
    return c.isalpha() or c == "_" or c == ":" or c > "\x7f"


def _name_char(c):
    return c.isalnum() or c in "_:-." or c > "\x7f"


class _Stop(Exception):
    # The input ends in the middle of something.
    pass


class _Fail(Exception):
    def __init__(self, code, at):
        self.code = code
        self.at = at


class XMLParserType:
    def __init__(self, encoding=None, namespace_separator=None, intern=None):
        for name in _HANDLERS:
            object.__setattr__(self, name, None)
        self._pending = []
        self._encoding = encoding
        self._separator = namespace_separator
        self.intern = {} if intern is None else intern
        self.buffer_text = False
        self.buffer_size = 8192
        self.ordered_attributes = False
        self.specified_attributes = False
        self.namespace_prefixes = False
        self.ErrorCode = 0
        self.ErrorLineNumber = 1
        self.ErrorColumnNumber = 0
        self.ErrorByteIndex = -1
        self._base = None
        self._raw = b""
        self._decoder = None
        self._text = ""
        self._at = 0
        self._line = 1
        self._column = 0
        self._counted = 0
        self._started = False
        self._finished = False
        self._stack = []
        self._scopes = []
        self._namespaces = {"xml": _XML_NS}
        self._root_done = False
        self._entities = {}
        self._defaults = {}
        self._bad_encoding = None
        self._external = False
        self._standalone = -1
        self._pending = []
        self._in_cdata = False
        self._expanding = []
        self._carriage = False

    def __setattr__(self, name, value):
        if name in ("buffer_text", "ordered_attributes", "specified_attributes", "namespace_prefixes"):
            if name == "buffer_text" and not value:
                self._flush()
            value = bool(value)
        elif name == "buffer_size":
            if not isinstance(value, int):
                raise TypeError("buffer_size must be an integer")
            if value <= 0:
                raise ValueError("buffer_size must be greater than zero")
        elif not (name.startswith("_") or name in _HANDLERS or name in ("intern", "ErrorCode", "ErrorLineNumber",
                                                                             "ErrorColumnNumber", "ErrorByteIndex")):
            raise AttributeError(f"'pyexpat.xmlparser' object has no attribute '{name}'")
        object.__setattr__(self, name, value)

    @property
    def buffer_used(self):
        return sum(len(t.encode()) for t in self._pending)

    @property
    def CurrentLineNumber(self):
        self._count(self._at)
        return self._line

    @property
    def CurrentColumnNumber(self):
        self._count(self._at)
        return self._column

    @property
    def CurrentByteIndex(self):
        return -1 if not self._started else self._at

    def SetBase(self, base):
        self._base = base

    def GetBase(self):
        return self._base

    def GetInputContext(self):
        return None

    def SetParamEntityParsing(self, flag):
        return 1

    def UseForeignDTD(self, flag=True):
        if self._started:
            raise self._error(26, False)
        self._external = bool(flag)

    def GetReparseDeferralEnabled(self):
        return False

    def SetReparseDeferralEnabled(self, enabled):
        pass

    def ExternalEntityParserCreate(self, context, encoding=None):
        out = XMLParserType(encoding or self._encoding, self._separator, self.intern)
        for name in _HANDLERS:
            object.__setattr__(out, name, getattr(self, name))
        out._entities = self._entities
        return out

    def ParseFile(self, file):
        while True:
            data = file.read(2048)
            if not data:
                break
            self.Parse(data, False)
        return self.Parse(b"", True)

    def Parse(self, data, isfinal=False):
        if self._finished:
            raise self._error(36, False)
        self._started = True
        if isinstance(data, str):
            if self._decoder is None:
                self._decoder = False
            self._add(data, isfinal)
        else:
            data = bytes(data)
            if self._decoder is None:
                self._raw += data
                if not self._choose(isfinal):
                    return 1
                data, self._raw = self._raw, b""
            if self._decoder is False:
                self._add(data.decode("utf-8"), isfinal)
            else:
                try:
                    self._add(self._decoder.decode(data, isfinal), isfinal)
                except UnicodeDecodeError:
                    raise self._error(4 if isfinal else 6, True)
        try:
            self._run(isfinal)
        except _Fail as fail:
            self._finished = True
            raise self._error(fail.code, True, fail.at)
        # Expat gives what it has of the text when it returns.
        self._flush()
        if isfinal:
            self._finished = True
        return 1

    # Text

    def _add(self, text, final):
        if self._carriage:
            text = "\r" + text
            self._carriage = False
        if text.endswith("\r") and not final:
            text = text[:-1]
            self._carriage = True
        if "\r" in text:
            text = text.replace("\r\n", "\n").replace("\r", "\n")
        if self._at > 65536:
            self._count(self._at)
            self._text = self._text[self._at:]
            self._counted -= self._at
            self._at = 0
        self._text += text

    # Picks the encoding of bytes from a byte order mark or the XML declaration. Gives whether it is known.
    def _choose(self, final):
        raw = self._raw
        if raw.startswith(b"\xef\xbb\xbf"):
            name = "utf-8"
            self._raw = raw[3:]
        elif raw.startswith(b"\xff\xfe") or raw.startswith(b"\xfe\xff"):
            name = "utf-16"
        elif len(raw) < 5 and not final:
            return False
        elif self._encoding is not None:
            name = self._encoding
        elif raw.startswith(b"<?xml"):
            end = raw.find(b"?>")
            if end < 0:
                if not final and len(raw) < 1024:
                    return False
                end = len(raw)
            head = raw[:end].decode("latin-1")
            name = "utf-8"
            at = head.find("encoding")
            if at >= 0:
                rest = head[at + 8:].lstrip(_SPACE)
                if rest.startswith("="):
                    rest = rest[1:].lstrip(_SPACE)
                    if rest[:1] in ("'", '"'):
                        close = rest.find(rest[0], 1)
                        if close > 0:
                            name = rest[1:close]
        else:
            name = "utf-8"
        try:
            info = codecs.lookup(name)
        except LookupError:
            self._bad_encoding = name
            info = codecs.lookup("latin-1")
        if info.name == "utf-8":
            self._decoder = codecs.getincrementaldecoder("utf-8")()
        else:
            self._decoder = codecs.getincrementaldecoder(info.name)()
        return True

    # Line and column of a place in the text
    def _count(self, at):
        if at < self._counted:
            return
        text = self._text
        lines = text.count("\n", self._counted, at)
        if lines:
            self._line += lines
            self._column = at - text.rfind("\n", self._counted, at) - 1
        else:
            self._column += at - self._counted
        self._counted = at

    def _error(self, code, where, at=None):
        if where:
            self._count(self._at if at is None else at)
            self.ErrorLineNumber = self._line
            self.ErrorColumnNumber = self._column
        self.ErrorCode = code
        err = ExpatError(f"{errors.messages[code]}: line {self.ErrorLineNumber}, column {self.ErrorColumnNumber}")
        err.code = code
        err.lineno = self.ErrorLineNumber
        err.offset = self.ErrorColumnNumber
        return err

    # Events

    def _flush(self):
        if self._pending:
            text = "".join(self._pending)
            self._pending = []
            handler = self.CharacterDataHandler
            if handler is not None:
                handler(text)

    def _data(self, text):
        if not text:
            return
        if self.CharacterDataHandler is None:
            self._default(text)
        elif self.buffer_text:
            self._pending.append(text)
        else:
            # Expat gives each line by itself.
            start = 0
            while True:
                end = text.find("\n", start)
                if end < 0:
                    break
                if end > start:
                    self.CharacterDataHandler(text[start:end])
                self.CharacterDataHandler("\n")
                start = end + 1
            if start < len(text):
                self.CharacterDataHandler(text[start:])

    def _default(self, text):
        handler = self.DefaultHandlerExpand or self.DefaultHandler
        if handler is not None:
            self._flush()
            handler(text)

    def _call(self, name, *args):
        handler = getattr(self, name)
        if handler is not None:
            self._flush()
            handler(*args)
            return True
        return False

    # The parts of the document

    def _run(self, final):
        text = self._text
        end = len(text)
        while self._at < end:
            at = self._at
            if text[at] != "<":
                if not self._content(text, at, final):
                    break
                continue
            try:
                if at + 1 >= end:
                    raise _Stop()
                if text.startswith("</", at):
                    self._end_tag(text, at)
                elif text.startswith("<?", at):
                    self._pi(text, at)
                elif text.startswith("<!--", at):
                    self._comment(text, at)
                elif text.startswith("<![CDATA[", at):
                    self._cdata(text, at)
                elif text.startswith("<!DOCTYPE", at):
                    self._doctype(text, at)
                elif text.startswith("<!", at):
                    if end - at < 9 and ("<![CDATA[".startswith(text[at:]) or "<!DOCTYPE".startswith(text[at:])
                                         or "<!--".startswith(text[at:])):
                        raise _Stop()
                    raise _Fail(2 if not self._stack and not self._root_done else 4, at)
                else:
                    self._start_tag(text, at)
            except _Stop:
                if final:
                    if text.startswith("<![CDATA[", at):
                        raise _Fail(20, at)
                    raise _Fail(5, at)
                break
        if final:
            self._flush()
            if self._stack or not self._root_done:
                raise _Fail(3, self._at)

    def _content(self, text, at, final):
        stop = text.find("<", at)
        if stop < 0:
            stop = len(text)
            if not final:
                # Keeps back a reference that may go on.
                amp = text.rfind("&", at)
                if amp >= 0 and text.find(";", amp) < 0:
                    stop = amp
                if stop == at:
                    return False
        if not self._stack:
            piece = text[at:stop]
            if piece.strip(_SPACE):
                bad = at + len(piece) - len(piece.lstrip(_SPACE))
                if self._root_done:
                    raise _Fail(9, bad)
                if stop < len(text):
                    raise _Fail(4, stop)
                if not final:
                    return False
                raise _Fail(2, bad)
            self._default(piece)
            self._at = stop
            return True
        self._text_run(text, at, stop)
        self._at = stop
        return True

    # Character data with references
    def _text_run(self, text, at, stop):
        while at < stop:
            amp = text.find("&", at, stop)
            if amp < 0:
                self._check_text(text, at, stop)
                self._data(text[at:stop])
                return
            self._check_text(text, at, amp)
            self._data(text[at:amp])
            semi = text.find(";", amp, stop)
            if semi < 0:
                raise _Fail(4, amp)
            self._reference(text, amp, semi)
            at = semi + 1

    def _check_text(self, text, at, stop):
        bad = text.find("]]>", at, stop)
        if bad >= 0:
            raise _Fail(4, bad + 2)

    def _reference(self, text, amp, semi):
        name = text[amp + 1:semi]
        if name.startswith("#"):
            self._data(self._char(name, amp))
            return
        if not name or not _name_start(name[0]) or not all(_name_char(c) for c in name):
            raise _Fail(4, amp)
        if name in _PREDEFINED:
            self._data(_PREDEFINED[name])
            return
        value = self._entities.get(name)
        if value is None:
            if self._external or self._entities.get(None):
                if self.SkippedEntityHandler is not None:
                    self._call("SkippedEntityHandler", name, 0)
                else:
                    self._default("&" + name + ";")
                return
            raise _Fail(11, amp)
        if name in self._expanding:
            raise _Fail(12, amp)
        if self.DefaultHandler is not None and self.DefaultHandlerExpand is None:
            self._default("&" + name + ";")
            return
        if "<" not in value and "&" not in value:
            self._data(value)
            return
        # The value of the entity is parsed in its place.
        self._expanding.append(name)
        saved = (self._text, self._at, self._counted, self._line, self._column)
        self._text, self._at, self._counted = value, 0, 0
        depth = len(self._stack)
        try:
            while self._at < len(value):
                at = self._at
                try:
                    if value[at] != "<":
                        stop = value.find("<", at)
                        stop = len(value) if stop < 0 else stop
                        self._text_run(value, at, stop)
                        self._at = stop
                    elif value.startswith("</", at):
                        self._end_tag(value, at)
                    elif value.startswith("<?", at):
                        self._pi(value, at)
                    elif value.startswith("<!--", at):
                        self._comment(value, at)
                    elif value.startswith("<![CDATA[", at):
                        self._cdata(value, at)
                    else:
                        self._start_tag(value, at)
                except _Stop:
                    raise _Fail(5, amp)
                if len(self._stack) < depth:
                    raise _Fail(13, amp)
            if len(self._stack) != depth:
                raise _Fail(13, amp)
        except _Fail as fail:
            raise _Fail(fail.code, amp)
        finally:
            self._text, self._at, self._counted, self._line, self._column = saved
            self._expanding.pop()

    def _char(self, name, at):
        try:
            code = int(name[2:], 16) if name[1:2] in ("x",) else int(name[1:], 10)
        except ValueError:
            raise _Fail(4, at)
        if name[1:2] == "X" or not name[2 if name[1:2] == "x" else 1:].isalnum():
            raise _Fail(4, at)
        if code in (0x9, 0xA, 0xD) or 0x20 <= code <= 0xD7FF or 0xE000 <= code <= 0xFFFD or 0x10000 <= code <= 0x10FFFF:
            return chr(code)
        raise _Fail(14, at)

    def _name(self, text, at, end):
        if at >= end:
            raise _Stop()
        if not _name_start(text[at]):
            raise _Fail(4, at)
        i = at + 1
        while i < end and _name_char(text[i]):
            i += 1
        return i

    def _start_tag(self, text, at):
        if self._root_done:
            raise _Fail(9, at)
        close = self._tag_end(text, at)
        i = self._name(text, at + 1, close)
        tag = text[at + 1:i]
        attrs = []
        seen = set()
        while True:
            j = i
            while j < close and text[j] in _SPACE:
                j += 1
            if j >= close:
                empty = False
                break
            if text[j] == "/":
                if j + 1 != close:
                    raise _Fail(4, j)
                empty = True
                break
            if j == i:
                raise _Fail(4, j)
            k = self._name(text, j, close)
            name = text[j:k]
            while k < close and text[k] in _SPACE:
                k += 1
            if k >= close or text[k] != "=":
                raise _Fail(4, k)
            k += 1
            while k < close and text[k] in _SPACE:
                k += 1
            if k >= close or text[k] not in "'\"":
                raise _Fail(4, k)
            q = text.find(text[k], k + 1, close)
            if q < 0:
                raise _Fail(4, k)
            if name in seen:
                raise _Fail(8, j)
            seen.add(name)
            attrs.append((name, self._attr_value(text, k + 1, q)))
            i = q + 1
        if tag in self._defaults and not self.specified_attributes:
            for name, value in self._defaults[tag]:
                if name not in seen:
                    seen.add(name)
                    attrs.append((name, value))
        self._at = close + 1
        self._open(tag, attrs, at)
        if empty:
            self._close(tag)

    # Where a tag ends, past quoted values
    def _tag_end(self, text, at):
        i = at + 1
        end = len(text)
        while i < end:
            c = text[i]
            if c == ">":
                return i
            if c == "'" or c == '"':
                q = text.find(c, i + 1)
                if q < 0:
                    raise _Stop()
                lt = text.find("<", i + 1, q)
                if lt >= 0:
                    raise _Fail(4, lt)
                i = q + 1
                continue
            if c == "<":
                raise _Fail(4, i)
            i += 1
        raise _Stop()

    def _attr_value(self, text, at, stop):
        out = []
        while at < stop:
            amp = text.find("&", at, stop)
            piece = text[at:stop if amp < 0 else amp]
            out.append(piece.replace("\t", " ").replace("\n", " "))
            if amp < 0:
                break
            semi = text.find(";", amp, stop)
            if semi < 0:
                raise _Fail(4, amp)
            name = text[amp + 1:semi]
            if name.startswith("#"):
                out.append(self._char(name, amp))
            elif name in _PREDEFINED:
                out.append(_PREDEFINED[name])
            elif name in self._entities:
                value = self._entities[name]
                if "<" in value:
                    raise _Fail(4, amp)
                out.append(self._attr_value(value, 0, len(value)) if "&" in value else
                           value.replace("\t", " ").replace("\n", " "))
            elif self._external or self._entities.get(None):
                pass
            else:
                raise _Fail(11, amp)
            at = semi + 1
        return "".join(out)

    def _open(self, tag, attrs, at):
        separator = self._separator
        declared = []
        if separator is not None:
            kept = []
            for name, value in attrs:
                if name == "xmlns" or name.startswith("xmlns:"):
                    prefix = name[6:] or None
                    if prefix == "xmlns":
                        raise _Fail(39, at)
                    if prefix == "xml" and value != _XML_NS or prefix != "xml" and value in (_XML_NS, _XMLNS_NS):
                        raise _Fail(38 if prefix == "xml" else 40, at)
                    if prefix is not None and not value:
                        raise _Fail(28, at)
                    declared.append((prefix, self._namespaces.get(prefix)))
                    self._namespaces[prefix] = value
                    if prefix != "xml":
                        self._call("StartNamespaceDeclHandler", prefix, value or None)
                else:
                    kept.append((name, value))
            attrs = [(self._expand(name, False, at), value) for name, value in kept]
            names = [name for name, value in attrs]
            if len(set(names)) != len(names):
                raise _Fail(8, at)
            name = self._expand(tag, True, at)
        else:
            name = tag
        self._stack.append(tag)
        self._scopes.append(declared)
        if not self._call("StartElementHandler", name,
                          [x for pair in attrs for x in pair] if self.ordered_attributes else dict(attrs)):
            if self.StartElementHandler is None:
                self._default(self._text[at:self._at])

    def _expand(self, name, element, at):
        separator = self._separator
        colon = name.find(":")
        if colon < 0:
            uri = self._namespaces.get(None) if element else None
            if not uri:
                return name
            return uri + separator + name
        prefix = name[:colon]
        uri = self._namespaces.get(prefix)
        if uri is None:
            raise _Fail(27, at)
        out = uri + separator + name[colon + 1:]
        if self.namespace_prefixes:
            out += separator + prefix
        return out

    def _end_tag(self, text, at):
        close = text.find(">", at)
        if close < 0:
            raise _Stop()
        i = self._name(text, at + 2, close)
        tag = text[at + 2:i]
        rest = text[i:close]
        if rest.strip(_SPACE):
            raise _Fail(4, i)
        if not self._stack or self._stack[-1] != tag:
            raise _Fail(7 if self._stack else 4, at + 2 if self._stack else at)
        self._at = close + 1
        self._close(tag, at)

    def _close(self, tag, at=None):
        self._stack.pop()
        declared = self._scopes.pop()
        name = self._expand(tag, True, self._at) if self._separator is not None else tag
        if not self._call("EndElementHandler", name) and self.EndElementHandler is None and at is not None:
            self._default(self._text[at:self._at])
        for prefix, old in reversed(declared):
            if old is None:
                del self._namespaces[prefix]
            else:
                self._namespaces[prefix] = old
            if prefix != "xml":
                self._call("EndNamespaceDeclHandler", prefix)
        if not self._stack:
            self._root_done = True

    def _pi(self, text, at):
        close = text.find("?>", at + 2)
        if close < 0:
            raise _Stop()
        i = self._name(text, at + 2, close)
        target = text[at + 2:i]
        if i < close and text[i] not in _SPACE:
            raise _Fail(4, i)
        data = text[i:close].lstrip(_SPACE)
        self._at = close + 2
        if target.lower() == "xml":
            if target != "xml" or at != 0 or self._expanding:
                raise _Fail(17, at)
            self._declaration(data, at)
            return
        if not self._call("ProcessingInstructionHandler", target, data):
            self._default(text[at:close + 2])

    def _declaration(self, data, at):
        found = {}
        rest = data
        while rest.strip(_SPACE):
            rest = rest.lstrip(_SPACE)
            eq = rest.find("=")
            if eq < 0:
                raise _Fail(30, at)
            key = rest[:eq].strip(_SPACE)
            rest = rest[eq + 1:].lstrip(_SPACE)
            if rest[:1] not in ("'", '"'):
                raise _Fail(30, at)
            q = rest.find(rest[0], 1)
            if q < 0:
                raise _Fail(30, at)
            found[key] = rest[1:q]
            rest = rest[q + 1:]
        if "version" not in found or any(k not in ("version", "encoding", "standalone") for k in found):
            raise _Fail(30, at)
        standalone = {"yes": 1, "no": 0, None: -1}.get(found.get("standalone"), None)
        if standalone is None:
            raise _Fail(30, at)
        self._standalone = standalone
        if not self._call("XmlDeclHandler", found["version"], found.get("encoding"), standalone):
            self._default(self._text[at:self._at])
        if self._bad_encoding is not None:
            self._finished = True
            raise LookupError(f"unknown encoding: {self._bad_encoding}")

    def _comment(self, text, at):
        close = text.find("-->", at + 4)
        if close < 0:
            raise _Stop()
        body = text[at + 4:close]
        if "--" in body or body.endswith("-"):
            raise _Fail(4, at + 6 + max(body.find("--"), 0))
        self._at = close + 3
        if not self._call("CommentHandler", body):
            self._default(text[at:close + 3])

    def _cdata(self, text, at):
        close = text.find("]]>", at + 9)
        if close < 0:
            raise _Stop()
        if not self._stack:
            raise _Fail(9 if self._root_done else 2, at)
        self._at = close + 3
        body = text[at + 9:close]
        if self.StartCdataSectionHandler is not None:
            self._call("StartCdataSectionHandler")
        self._data(body)
        if self.EndCdataSectionHandler is not None:
            self._call("EndCdataSectionHandler")

    # The document type, with entities that it declares in its internal subset
    def _doctype(self, text, at):
        if self._stack or self._root_done:
            raise _Fail(4 if self._stack else 9, at)
        end = len(text)
        i = at + 9
        # Finds the end first.
        j = i
        subset = None
        while True:
            if j >= end:
                raise _Stop()
            c = text[j]
            if c == ">":
                break
            if c in "'\"":
                q = text.find(c, j + 1)
                if q < 0:
                    raise _Stop()
                j = q + 1
                continue
            if c == "[":
                subset = j + 1
                j = self._subset_end(text, j + 1)
                continue
            j += 1
        close = j
        stop = subset - 1 if subset is not None else close
        words = []
        k = i
        while k < stop:
            while k < stop and text[k] in _SPACE:
                k += 1
            if k >= stop:
                break
            if text[k] in "'\"":
                q = text.find(text[k], k + 1)
                words.append(text[k + 1:q])
                k = q + 1
            else:
                m = k
                while m < stop and text[m] not in _SPACE and text[m] not in "'\"":
                    m += 1
                words.append(text[k:m])
                k = m
        if not words:
            raise _Fail(2, i)
        name = words[0]
        system = public = None
        if len(words) >= 3 and words[1] == "SYSTEM":
            system = words[2]
        elif len(words) >= 4 and words[1] == "PUBLIC":
            public, system = words[2], words[3]
        elif len(words) != 1:
            raise _Fail(2, i)
        if system is not None:
            self._entities[None] = True
        self._at = close + 1
        handled = self._call("StartDoctypeDeclHandler", name, system, public, 1 if subset is not None else 0)
        if not handled:
            self._default(text[at:close + 1])
        if subset is not None:
            self._declarations(text, subset, self._subset_close)
        self._call("EndDoctypeDeclHandler")

    def _subset_end(self, text, at):
        i = at
        end = len(text)
        while i < end:
            c = text[i]
            if c == "]":
                self._subset_close = i
                return i + 1
            if c in "'\"":
                q = text.find(c, i + 1)
                if q < 0:
                    raise _Stop()
                i = q + 1
            elif text.startswith("<!--", i):
                q = text.find("-->", i + 4)
                if q < 0:
                    raise _Stop()
                i = q + 3
            elif text.startswith("<?", i):
                q = text.find("?>", i + 2)
                if q < 0:
                    raise _Stop()
                i = q + 2
            else:
                i += 1
        raise _Stop()

    def _declarations(self, text, at, stop):
        i = at
        while i < stop:
            c = text[i]
            if c in _SPACE:
                j = i
                while j < stop and text[j] in _SPACE:
                    j += 1
                self._default(text[i:j])
                i = j
            elif text.startswith("<!--", i):
                q = text.find("-->", i + 4)
                if not self._call("CommentHandler", text[i + 4:q]):
                    self._default(text[i:q + 3])
                i = q + 3
            elif text.startswith("<?", i):
                q = text.find("?>", i + 2)
                j = self._name(text, i + 2, q)
                if not self._call("ProcessingInstructionHandler", text[i + 2:j], text[j:q].lstrip(_SPACE)):
                    self._default(text[i:q + 2])
                i = q + 2
            elif text.startswith("<!", i):
                j = i + 2
                while j < stop and text[j] != ">":
                    if text[j] in "'\"":
                        j = text.find(text[j], j + 1)
                    j += 1
                self._declaration_in_subset(text[i + 2:j], i)
                i = j + 1
            elif c == "%":
                semi = text.find(";", i)
                self._entities[None] = True
                i = semi + 1
            else:
                raise _Fail(2, i)

    def _declaration_in_subset(self, body, at):
        words = []
        k = 0
        while k < len(body):
            if body[k] in _SPACE:
                k += 1
            elif body[k] in "'\"":
                q = body.find(body[k], k + 1)
                words.append((body[k + 1:q], True))
                k = q + 1
            else:
                m = k
                while m < len(body) and body[m] not in _SPACE and body[m] not in "'\"":
                    m += 1
                words.append((body[k:m], False))
                k = m
        if not words:
            raise _Fail(2, at)
        kind = words[0][0]
        if kind == "ENTITY":
            parameter = len(words) > 1 and words[1][0] == "%" and not words[1][1]
            if parameter:
                words = words[1:]
            if len(words) < 3:
                raise _Fail(2, at)
            name = words[1][0]
            if words[2][1]:
                value = self._entity_value(words[2][0], at)
                if not parameter and name not in self._entities:
                    self._entities[name] = value
                if not self._call("EntityDeclHandler", name, int(parameter), value, self._base, None, None, None):
                    self._default("<!" + body + ">")
                return
            system = public = notation = None
            if words[2][0] == "SYSTEM" and len(words) > 3:
                system = words[3][0]
                rest = words[4:]
            elif words[2][0] == "PUBLIC" and len(words) > 4:
                public, system = words[3][0], words[4][0]
                rest = words[5:]
            else:
                raise _Fail(2, at)
            if len(rest) >= 2 and rest[0][0] == "NDATA":
                notation = rest[1][0]
            if notation is not None and self.UnparsedEntityDeclHandler is not None and self.EntityDeclHandler is None:
                self._call("UnparsedEntityDeclHandler", name, self._base, system, public, notation)
            else:
                self._call("EntityDeclHandler", name, int(parameter), None, self._base, system, public, notation)
        elif kind == "NOTATION" and len(words) >= 3:
            system = public = None
            if words[2][0] == "SYSTEM":
                system = words[3][0] if len(words) > 3 else None
            elif words[2][0] == "PUBLIC":
                public = words[3][0] if len(words) > 3 else None
                system = words[4][0] if len(words) > 4 else None
            self._call("NotationDeclHandler", words[1][0], self._base, system, public)
        elif kind == "ATTLIST" and len(words) >= 2:
            element = words[1][0]
            rest = words[2:]
            while len(rest) >= 3:
                name, kind_of = rest[0][0], rest[1][0]
                rest = rest[2:]
                if kind_of.startswith("("):
                    pass
                elif kind_of == "NOTATION" and rest:
                    kind_of += rest[0][0]
                    rest = rest[1:]
                if rest and rest[0][0] == "#FIXED":
                    default, required = rest[1][0], True
                    rest = rest[2:]
                elif rest and rest[0][0] in ("#REQUIRED", "#IMPLIED"):
                    default, required = None, rest[0][0] == "#REQUIRED"
                    rest = rest[1:]
                elif rest:
                    default, required = rest[0][0], False
                    rest = rest[1:]
                else:
                    break
                if default is not None:
                    self._defaults.setdefault(element, []).append((name, default))
                self._call("AttlistDeclHandler", element, name, kind_of, default, int(required))
        elif kind == "ELEMENT" and len(words) >= 3:
            spec = "".join(w for w, quoted in words[2:])
            self._call("ElementDeclHandler", words[1][0], _content_model(spec))
        elif kind not in ("ELEMENT", "ATTLIST", "NOTATION"):
            raise _Fail(2, at)

    def _entity_value(self, value, at):
        out = []
        i = 0
        while i < len(value):
            amp = value.find("&#", i)
            if amp < 0:
                out.append(value[i:])
                break
            semi = value.find(";", amp)
            out.append(value[i:amp])
            out.append(self._char(value[amp + 1:semi], at))
            i = semi + 1
        return "".join(out)


# The content model of an element declaration, as a tuple of type, quantifier, name and children
def _content_model(spec):
    if spec == "EMPTY":
        return (model.XML_CTYPE_EMPTY, model.XML_CQUANT_NONE, None, ())
    if spec == "ANY":
        return (model.XML_CTYPE_ANY, model.XML_CQUANT_NONE, None, ())

    def quant(s, i):
        if i < len(s) and s[i] in "?*+":
            return {"?": model.XML_CQUANT_OPT, "*": model.XML_CQUANT_REP, "+": model.XML_CQUANT_PLUS}[s[i]], i + 1
        return model.XML_CQUANT_NONE, i

    def group(s, i):
        # s[i] is "("
        items = []
        sep = None
        i += 1
        while True:
            if s[i] == "(":
                item, i = group(s, i)
            else:
                j = i
                while j < len(s) and s[j] not in "|,)?*+":
                    j += 1
                name = s[i:j]
                q, j = quant(s, j)
                item = (model.XML_CTYPE_NAME, q, name, ())
                i = j
            items.append(item)
            if s[i] == ")":
                i += 1
                break
            sep = s[i]
            i += 1
        q, i = quant(s, i)
        if items and items[0][2] == "#PCDATA":
            return (model.XML_CTYPE_MIXED, q, None, tuple(items[1:])), i
        kind = model.XML_CTYPE_CHOICE if sep == "|" else model.XML_CTYPE_SEQ
        return (kind, q, None, tuple(items)), i

    try:
        return group(spec, 0)[0]
    except IndexError:
        return (model.XML_CTYPE_ANY, model.XML_CQUANT_NONE, None, ())


def ParserCreate(encoding=None, namespace_separator=None, intern=None):
    if namespace_separator is not None and len(namespace_separator) > 1:
        raise ValueError("namespace_separator must be at most one character, omitted, or None")
    return XMLParserType(encoding, namespace_separator, intern)
