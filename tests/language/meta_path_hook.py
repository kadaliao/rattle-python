# A finder in sys.meta_path gives a part of a package that no file has, as six does for six.moves.
import sys
import hooked
from hooked.moves import answer, name_of
import hooked.moves
print(answer, name_of(), "hooked.moves" in sys.modules)
print(sys.modules["hooked.moves"].answer)
try:
    import missing_module_here
except ModuleNotFoundError as e:
    print("missing", type(e).__name__)
