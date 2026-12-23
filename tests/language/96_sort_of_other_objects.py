# A key function that is written in the call of sort(), where the object isn't a list, or may be another one
import collections

class Table:
    def __init__(self, rows):
        self.rows = rows

    def sort(self, key=None, reverse=False):
        self.rows = sorted(self.rows, key=key, reverse=reverse)
        return self

table = Table([3, 1, 2]).sort(key=lambda row: -row)
print(table.rows)

def sort_all(things):
    for thing in things:
        thing.sort(key=lambda x: x % 3, reverse=True)

sort_all([table, rows := [1, 2, 3, 4, 5], collections.UserList([2, 1])])
print(table.rows, rows)

nothing = None
try:
    nothing.sort(key=lambda x: x)
except AttributeError as e:
    print(e)
