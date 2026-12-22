import platform
import sys

# The two names of the implementation are for the same one, whichever that is.
print(platform.python_implementation().lower() == sys.implementation.name)
print(platform.python_implementation() == "PyPy")
