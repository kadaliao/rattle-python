from typing import Protocol, Generic, TypeVar, runtime_checkable
T = TypeVar("T")
class Box(Generic[T]):
    def __init__(self, v: T): self.v = v
@runtime_checkable
class HasV(Protocol):
    v: int
print(isinstance(Box(1), HasV))
