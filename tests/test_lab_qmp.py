"""Keyboard encoding tests only; no VM endpoint or host UI is opened."""
import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location('lab_qmp', pathlib.Path(__file__).resolve().parent.parent / 'scripts/lab-qmp.py')
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class KeyboardTests(unittest.TestCase):
    def test_windows_path_and_case_are_literal(self):
        keys = module.text_keys('C:\\SysCtrlLab\\worker.exe')
        self.assertEqual(keys[:3], [['shift', 'c'], ['shift', 'semicolon'], ['backslash']])
        self.assertEqual(len(keys), len('C:\\SysCtrlLab\\worker.exe'))
        self.assertNotIn(['ret'], keys)

    def test_shell_punctuation_is_encoded_as_keys(self):
        text = '!@#$%^&*()_+{}:"|<>?~'
        keys = module.text_keys(text)
        self.assertEqual(len(keys), len(text))
        self.assertTrue(all(sequence[0] == 'shift' for sequence in keys))

    def test_rejects_implicit_enter_and_unsupported_text_before_input(self):
        for text in ['', 'a\nb', 'a\rb', 'a\tb', 'é', 'a' * 513]:
            with self.assertRaises(ValueError):
                module.text_keys(text)


if __name__ == '__main__':
    unittest.main()
