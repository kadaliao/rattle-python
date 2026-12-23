import array, pickle, copy
a = array.array("i", [1, -2, 3])
b = pickle.loads(pickle.dumps(a))
print(type(b), len(b))
print(b)
