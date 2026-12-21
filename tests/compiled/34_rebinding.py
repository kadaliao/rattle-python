# Functions that replace what an assignment is about to change.
items = [1, 2]
rows = [[1, 1], [2, 2]]
where = 0
table = {"a": [1]}

def new_items():
    global items
    items = [10, 20]
    return 5

def new_row():
    rows[0] = [30, 40]
    return 1

def move():
    global where
    where += 1
    return 7

def replace(lists):
    lists[0] = [50, 60]
    return 3

old = items
items += [new_items()]
print(items, old)
items[0] += new_items()
print(items, old)
items[0] = new_items()
print(items, old)
items.append(new_items())
print(items, old)
print(items[0] + new_items(), items + [new_items()], len(items) + new_items(), items)
first = rows[0]
rows[0][new_row()] = 9
print(rows, first)
first = rows[0]
rows[0][1] += new_row()
print(rows, first)
first = rows[0]
rows[0] += [new_row()]
print(rows, first)
first = rows[0]
print(rows[0][new_row()], rows, first)
items = [0, 0, 0]
items[where] += move()
print(items, where)
items[where] = move()
print(items, where)
where += move()
print(where)
first = table["a"]
table["a"] += [move()]
print(table, first)

def local():
    lists = [[1, 2], [3]]
    first = lists[0]
    lists[0][1] += replace(lists)
    print(lists, first)
    lists[0] += [replace(lists)]
    print(lists, first)
    mine = lists[0]
    mine += [replace(lists)]
    print(lists, mine)

local()
