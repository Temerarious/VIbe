"""Starts Save Garage as its own main.py does, with one difference: the folder
in its data folder where it keeps the PC saves it changed is called VIbe. None
of its files are changed. Arguments: main.py, then Save Garage's own."""
import os
import runpy
import sys

main = sys.argv[1]
sys.argv = sys.argv[1:]
sys.path[:] = [p for p in sys.path if p]
sys.path.insert(0, os.path.dirname(main))

try:
    import bootstrap

    update_step = bootstrap.run

    def run(root):
        # An update goes in here, before any of the app's modules are read.
        update_step(root)
        # main.py's own order: only what it is about to import, a line sooner.
        base = os.path.dirname(os.path.dirname(main))
        for name in ('engine', os.path.join('engine', 'workers'), 'vendor'):
            path = os.path.join(base, name)
            if path not in sys.path:
                sys.path.insert(0, path)
        import app
        if hasattr(app, 'vodka_dir'):
            app.vodka_dir = lambda: app.DATA / 'VIbe'

    bootstrap.run = run
except (ImportError, AttributeError):
    pass  # Another version, laid out differently: it starts as it is.

runpy.run_path(main, run_name='__main__')
