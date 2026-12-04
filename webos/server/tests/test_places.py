"""server/places.py: the place lookups when the server answers on many threads at once."""
import threading
import unittest

from server import places


@unittest.skipIf(places._connect() is None, "databases/places.db is not built")
class TestPlacesThreads(unittest.TestCase):
    def test_each_thread_its_own_connection(self):
        # one connection shared by the server's threads failed ("bad parameter or other API misuse") when two
        # lookups ran at once
        seen = []
        t = threading.Thread(target=lambda: seen.append(places._connect()))
        t.start()
        t.join()
        self.assertIsNot(seen[0], places._connect())

    def test_lookups_at_once(self):
        errors = []

        def work():
            try:
                for _ in range(20):
                    self.assertTrue(places.states("IN"))
                    places.search("Chen", 10, "IN")
                    places.countries()
            except Exception as e:  # noqa: BLE001 - any failure in a thread is the test's
                errors.append(repr(e))

        threads = [threading.Thread(target=work) for _ in range(8)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main()
