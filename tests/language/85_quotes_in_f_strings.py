x = 5; d = {"a": 1}
print(f"{d["a"]}")
print(f'{d['a']!r:>5}')
print(f"{f"{f"{x}"}"}")
print(f"{'\n'}|{"\t"}|")
print(f"{
    x  # a comment
    + 1
}")
print(f"{x:{x}}|{x!r:^{x}}")
print(f"{'a' if x else "b"}")
print(f'{lambda_ if False else (lambda y: y)(3)}' if False else f'{(lambda y: y)(3)}')
print(f"{x=}", f"{x = }", f"{x = !s}", f"{x = :>4}")
print(f"{{}}", f"{{{x}}}", f"{x:}}}" if False else 1)
print(f"\N{DIGIT ONE} {'\N{DIGIT TWO}'}")
print(f'''{
x
}''')
print(rf"{x}\n{x}", fr'\{x}')
print(f"{x!r}", f"{x:0>3}", f"{3.14159:.2f}")
print(f"{'''a
b'''}")
print(f"{d['a']:{'>'}{10}}")
print("\N{RS}\N{NBSP}\N{RIGHT-TO-LEFT OVERRIDE}\N{LATIN SMALL LETTER GHA}\N{NULL}".encode("unicode_escape"))
print(f"{x:%d\n}" if 0 else "", f"{'a':\x3e4}")
