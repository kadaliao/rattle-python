from unittest.mock import Mock, _Call, call, MagicMock, patch
c = _Call(((1,), {"a": 2}), two=True)
print(type(c), c); print(repr(c))
print(call(1, 2), call.foo(3), [call(1)])
m = Mock(); m(1, a=2); print(type(m.call_args), m.call_args, m.call_args_list, m.mock_calls)
m = MagicMock(return_value=3); print(m(5), m.called, m.call_count, len(m), str(m.x.y(1))[:27], m.mock_calls)
m.assert_called_once_with(5)
try: m.assert_called_with(6)
except AssertionError as e: print(e)
m = Mock(side_effect=[1, 2, ValueError("x")]); print(m(), m())
try: m()
except ValueError as e: print(e)
class K:
    def f(self): return 1
with patch.object(K, "f", return_value=9) as p: print(K().f(), p.called)
print(K().f())
