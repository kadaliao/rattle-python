# Memory goes back as soon as nothing refers to it, so there is nothing to collect.

DEBUG_STATS = 1
garbage = []
callbacks = []
_enabled = True

def enable():
    global _enabled
    _enabled = True

def disable():
    global _enabled
    _enabled = False

def isenabled():
    return _enabled

def collect(generation=2):
    return 0

def freeze():
    pass

def unfreeze():
    pass

def get_threshold():
    return (2000, 10, 0)

def set_threshold(threshold0, threshold1=10, threshold2=0):
    pass

def get_count():
    return (0, 0, 0)

def get_objects(generation=None):
    return []

def get_referrers(*objs):
    return []

def is_tracked(obj):
    return False
