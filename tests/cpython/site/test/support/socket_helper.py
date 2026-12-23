# A small test.support.socket_helper
import unittest

HOST = HOSTv4 = "127.0.0.1"
HOSTv6 = "::1"
IPV6_ENABLED = False
has_gethostname = True
skip_unless_bind_unix_socket = unittest.skip("needs a network")


def create_unix_domain_name():
    raise unittest.SkipTest("needs a network")
