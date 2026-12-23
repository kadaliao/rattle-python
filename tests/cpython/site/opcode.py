# A small opcode: there is no bytecode.
class _Codes(dict):
    def __missing__(self, name):
        return -1


opmap = _Codes()
opname = []
