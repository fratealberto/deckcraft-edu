"""DeckCraft Edu: a matplotlib backend that saves figures for the slide.

The runner sets MPLBACKEND=module://edu_figures and EDU_FIGURES (a folder). plt.show() and the
program's end save every open figure there as PNG; DeckCraft Edu puts the newest on the slide.
"""
import atexit
import os

from matplotlib.backend_bases import FigureManagerBase
from matplotlib.backends.backend_agg import FigureCanvasAgg

_count = [0]


def _save_all():
    import matplotlib.pyplot as plt

    folder = os.environ.get("EDU_FIGURES")
    if not folder:
        return
    for num in plt.get_fignums():
        _count[0] += 1
        plt.figure(num).savefig(os.path.join(folder, "figure-%03d.png" % _count[0]), dpi=150, bbox_inches="tight")
    plt.close("all")


class FigureManager(FigureManagerBase):
    pass


class FigureCanvas(FigureCanvasAgg):
    manager_class = FigureManager


def show(*args, **kwargs):
    _save_all()


atexit.register(_save_all)
