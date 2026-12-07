#!/usr/bin/env python3
"""Run every unit test of the evaluation harness:  python3 eval/run_tests.py [-v]
(equivalent: python3 -m unittest discover -s eval/tests -t eval)"""
import os
import sys
import unittest

EVAL = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, EVAL)

if __name__ == "__main__":
    suite = unittest.defaultTestLoader.discover(os.path.join(EVAL, "tests"), top_level_dir=EVAL)
    verbosity = 2 if "-v" in sys.argv else 1
    result = unittest.TextTestRunner(verbosity=verbosity).run(suite)
    sys.exit(0 if result.wasSuccessful() else 1)
