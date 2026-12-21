# marshal, for values but not for code. The bytes are those of pickle.
import pickle as _pickle

version = 4

def dumps(value, version=version, /, *, allow_code=True):
    return _pickle.dumps(value)

def loads(bytes, /, *, allow_code=True):
    return _pickle.loads(bytes)

def dump(value, file, version=version, /, *, allow_code=True):
    file.write(dumps(value))

def load(file, /, *, allow_code=True):
    return _pickle.load(file)
