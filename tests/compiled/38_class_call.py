# `x.__class__()` where the compiler doesn't know what x is


class Node:
    def __init__(self):
        self.items = []
        self.nodes = None

    def grow(self, n):
        self.items.append(n)
        return self


class Tree:
    def __init__(self):
        self.root = None

    def add(self, n):
        if self.root is None:
            self.root = Node()
        if len(self.root.items) == 2:
            node = self.root.__class__()
            node.nodes = [self.root]
            node.grow(n)
            self.root = node
        self.root.grow(n)


t = Tree()
for i in range(5):
    t.add(i)
print(t.root.items, t.root.nodes[0].items, t.root.nodes[0].nodes[0].items)
