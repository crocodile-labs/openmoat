"""Tests for dco-check.py's sign-off match. Runs with
`python3 -m unittest discover -s scripts/ci -p 'test_dco_check.py'`.
"""

import importlib.util
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "dco_check", Path(__file__).resolve().parent / "dco-check.py"
)
dco_check = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(dco_check)


class SignedOff(unittest.TestCase):
    def test_the_author_s_sign_off_passes(self):
        message = "fix: a thing\n\nSigned-off-by: Ada Lovelace <ada@example.com>\n"
        self.assertTrue(dco_check.signed_off("Ada Lovelace", "ada@example.com", message))

    def test_the_e_mail_is_compared_without_case(self):
        message = "x\n\nSigned-off-by: Ada Lovelace <Ada@Example.com>"
        self.assertTrue(dco_check.signed_off("Ada Lovelace", "ada@example.com", message))

    def test_no_sign_off_fails(self):
        self.assertFalse(dco_check.signed_off("Ada", "ada@example.com", "fix: a thing\n"))

    def test_someone_else_s_sign_off_fails(self):
        message = "x\n\nSigned-off-by: Bot <bot@example.com>\n"
        self.assertFalse(dco_check.signed_off("Ada", "ada@example.com", message))

    def test_a_sign_off_inside_a_line_is_not_one(self):
        message = "x mentions Signed-off-by: Ada <ada@example.com> in prose\n"
        self.assertFalse(dco_check.signed_off("Ada", "ada@example.com", message))

    def test_one_of_several_sign_offs_is_enough(self):
        message = "x\n\nSigned-off-by: Bob <bob@example.com>\nSigned-off-by: Ada <ada@example.com>\n"
        self.assertTrue(dco_check.signed_off("Ada", "ada@example.com", message))


if __name__ == "__main__":
    unittest.main()
