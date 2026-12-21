# A compiled program imports nothing from archives.

class ZipImportError(ImportError):
    pass


class zipimporter:
    def __init__(self, path):
        raise ZipImportError(f"not a Zip file: {path!r}")
