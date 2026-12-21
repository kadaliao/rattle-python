# Texts stay as they are: there are no translations.

def gettext(message):
    return message

def ngettext(msgid1, msgid2, n):
    return msgid1 if n == 1 else msgid2

def pgettext(context, message):
    return message

def npgettext(context, msgid1, msgid2, n):
    return msgid1 if n == 1 else msgid2

def dgettext(domain, message):
    return message

def dngettext(domain, msgid1, msgid2, n):
    return msgid1 if n == 1 else msgid2

def textdomain(domain=None):
    return domain or "messages"

def bindtextdomain(domain, localedir=None):
    return localedir

def find(domain, localedir=None, languages=None, all=False):
    return [] if all else None

class NullTranslations:
    def __init__(self, fp=None):
        self._info = {}
        self._fallback = None

    def add_fallback(self, fallback):
        self._fallback = fallback

    def gettext(self, message):
        return message

    def ngettext(self, msgid1, msgid2, n):
        return msgid1 if n == 1 else msgid2

    def info(self):
        return self._info

    def charset(self):
        return None

    def install(self, names=None):
        pass

class GNUTranslations(NullTranslations):
    pass

def translation(domain, localedir=None, languages=None, class_=None, fallback=False):
    if fallback:
        return NullTranslations()
    raise FileNotFoundError(2, "No translation file found for domain", domain)
