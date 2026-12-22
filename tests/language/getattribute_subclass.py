class Base:
    def __init__(self):
        self.x = 1
    def codespan(self, t):
        return "<code>" + t + "</code>"
    def get(self, name):
        try:
            return object.__getattribute__(self, name)
        except AttributeError:
            return None
    def render(self, kind, t):
        return self.get(kind)(t)
class R(Base):
    def codespan(self, t):
        return "<kbd>" + t + "</kbd>"
print(Base().render("codespan", "a"), R().render("codespan", "b"), R().get("x"), R().get("nope"))
