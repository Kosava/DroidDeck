"""Probe the installed Waydroid session guards without starting a container."""
import argparse
import os
import subprocess
import tempfile
from pathlib import Path
import shutil
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(shutil.which("waydroid")).resolve().parent))
from tools.actions import container_manager as container
from tools.actions import session_manager as session


class InstanceGuards(unittest.TestCase):
    def test_profile_paths(self):
        # Import a fresh Waydroid configuration for each child process.
        with tempfile.TemporaryDirectory() as base:
            for name in ("main", "droiddeck/profiles/1"):
                home = Path(base, name)
                result = subprocess.check_output(
                    [sys.executable, "-B", "-c",
                     "from tools.config import session_defaults as s; "
                     "print(s['waydroid_data']); print(s['xdg_data_home'])"],
                    env={**os.environ, "PYTHONPATH": sys.path[0], "XDG_DATA_HOME": str(home)},
                    text=True,
                )
                self.assertEqual(result.splitlines(), [str(home / "waydroid/data"), str(home)])

    def test_session_bus_name_taken(self):
        # No session bus, container or files are touched by this call.
        with patch.object(session.dbus, "SessionBus") as bus, patch.object(
            session.dbus.service, "BusName",
            side_effect=session.dbus.exceptions.NameExistsException("id.waydro.Session"),
        ) as claim, patch.object(session, "service") as service, self.assertLogs(level="ERROR") as log:
            session.start(argparse.Namespace())
        claim.assert_called_once_with("id.waydro.Session", bus.return_value, do_not_queue=True)
        service.assert_not_called()
        self.assertIn("Session is already running", log.output[0])

    def test_second_session_different_paths_and_display(self):
        first = {"waydroid_data": "/profile-a/data", "wayland_display": "wayland-a"}
        second = {"waydroid_data": "/profile-b/data", "wayland_display": "wayland-b"}
        args = argparse.Namespace(session=first)
        with patch.object(container.actions.initializer, "is_initialized", return_value=True), patch.object(
            container, "prepare_drivers_once", side_effect=AssertionError("unexpected startup")
        ) as drivers, patch.object(container.tools.helpers.run, "user", side_effect=AssertionError("unexpected command")):
            with self.assertRaisesRegex(RuntimeError, "Already tracking a session"):
                container.do_start(args, second)
        drivers.assert_not_called()
        self.assertIs(args.session, first)


if __name__ == "__main__":
    unittest.main(verbosity=2)
