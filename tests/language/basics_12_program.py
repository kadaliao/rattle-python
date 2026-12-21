def tokenize(text):
    tokens = []
    i = 0
    while i < len(text):
        ch = text[i]
        if ch == " ":
            i += 1
        elif ch.isdigit():
            j = i
            while j < len(text) and text[j].isdigit():
                j += 1
            tokens.append(int(text[i:j]))
            i = j
        else:
            tokens.append(ch)
            i += 1
    return tokens

PREC = {"+": 1, "-": 1, "*": 2, "/": 2}

def to_rpn(tokens):
    out = []
    ops = []
    for t in tokens:
        if isinstance(t, int):
            out.append(t)
        elif t == "(":
            ops.append(t)
        elif t == ")":
            while ops[-1] != "(":
                out.append(ops.pop())
            ops.pop()
        else:
            while len(ops) > 0 and ops[-1] != "(" and PREC[ops[-1]] >= PREC[t]:
                out.append(ops.pop())
            ops.append(t)
    while len(ops) > 0:
        out.append(ops.pop())
    return out

def eval_rpn(rpn):
    stack = []
    for t in rpn:
        if isinstance(t, int):
            stack.append(t)
            continue
        b = stack.pop()
        a = stack.pop()
        if t == "+":
            stack.append(a + b)
        elif t == "-":
            stack.append(a - b)
        elif t == "*":
            stack.append(a * b)
        elif b == 0:
            raise ValueError("division by zero")
        else:
            stack.append(a // b)
    return stack[0]

for expr in ["1 + 2 * 3", "(1 + 2) * 3", "100 / 7 - 2 * (3 + 4)", "2 * (3 + (4 - 1)) * 5", "8 / (4 - 4)"]:
    try:
        rpn = to_rpn(tokenize(expr))
        print(expr, "=>", " ".join([str(t) for t in rpn]), "=", eval_rpn(rpn))
    except ValueError as e:
        print(expr, "=> error:", e)

def solve_queens(n):
    solutions = []
    cols = []
    def safe(row, col):
        for r in range(row):
            if cols[r] == col or abs(cols[r] - col) == row - r:
                return False
        return True
    def place(row):
        if row == n:
            solutions.append(cols[:])
            return
        for col in range(n):
            if safe(row, col):
                cols.append(col)
                place(row + 1)
                cols.pop()
    place(0)
    return solutions

sols = solve_queens(6)
print(len(sols), sols, len(solve_queens(5)))
for c in sols[0]:
    print("".join(["Q" if i == c else "." for i in range(6)]))

class Account:
    def __init__(self, owner, balance=0):
        self.owner = owner
        self.balance = balance
        self.history = []

    def apply(self, kind, amount):
        if kind == "withdraw" and amount > self.balance:
            raise ValueError(self.owner + " has insufficient funds")
        self.balance += amount if kind == "deposit" else -amount
        self.history.append((kind, amount))

accounts = {"ann": Account("ann", 100), "bob": Account("bob")}
for who, kind, amount in [("ann", "withdraw", 30), ("bob", "deposit", 45), ("bob", "withdraw", 50), ("ann", "deposit", 5)]:
    try:
        accounts[who].apply(kind, amount)
    except ValueError as e:
        print("rejected:", e)
for name in sorted(accounts.keys()):
    acct = accounts[name]
    print(f"{name}: balance={acct.balance} avg={acct.balance / len(acct.history):.2f}", acct.history)
