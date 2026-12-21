# DeckCraft Edu documentation dumper (F6, D-061). Run by the user's Python env, on request only.
# Usage: python -I dump.py [--out DIR] SYMBOL [SYMBOL...]  ->  one JSON object per line, written to
# DIR/docs.jsonl (a file, as docstrings can be longer than a console line) or to stdout.
# It only imports the symbol's module and reads its docstring; DeckCraft Edu normalises the text.
import importlib
import inspect
import json
import sys


def resolve(symbol):
    parts = symbol.split(".")
    obj, module, err = None, None, None
    for i in range(len(parts), 0, -1):
        try:
            module = importlib.import_module(".".join(parts[:i]))
        except Exception as e:  # noqa: BLE001 - any import failure means "try a shorter prefix"
            err = err or e
            continue
        obj = module
        for name in parts[i:]:
            obj = getattr(obj, name)
        return obj, module
    raise ImportError(str(err) if err else "no module in " + symbol)


def version(module):
    top = sys.modules.get(module.__name__.split(".")[0], module)
    return str(getattr(top, "__version__", "") or "")


def dump(symbol):
    try:
        obj, module = resolve(symbol)
    except Exception as e:  # noqa: BLE001 - reported to the user, never raised
        return {"symbol": symbol, "error": f"{type(e).__name__}: {e}"}
    try:
        signature = str(inspect.signature(obj))
    except (TypeError, ValueError):
        signature = None
    kind = "module" if inspect.ismodule(obj) else "class" if inspect.isclass(obj) else \
        "function" if callable(obj) else type(obj).__name__
    own = obj.__doc__ if isinstance(getattr(obj, "__doc__", None), str) else None
    if kind not in ("module", "class", "function") and own == type(obj).__doc__:
        doc = None  # a constant: its type's docstring says nothing about it
    else:
        doc = own or inspect.getdoc(obj)  # getdoc also finds a docstring the method inherits
    return {"symbol": symbol, "kind": kind, "module": module.__name__, "version": version(module),
            "signature": signature, "doc": doc, "members": members(obj) if kind == "class" else [],
            "value": None if doc is not None or kind in ("module", "class", "function") else repr(obj)[:200]}


def members(cls):
    out = []
    for name, member in inspect.getmembers(cls):
        if name.startswith("_") or not callable(member):
            continue
        try:
            signature = str(inspect.signature(member))
        except (TypeError, ValueError):
            signature = None
        summary = (inspect.getdoc(member) or "").strip().splitlines()
        # cv2 methods put their signature on the first line, then the text after a `.`.
        lines = [l.lstrip(". ").strip() for l in summary if l.strip(". ").strip()]
        if lines and signature is None and lines[0].startswith(name + "("):
            signature, lines = lines[0][len(name):], lines[1:]
        text = next((l for l in lines if not l.startswith(("@", "\\"))), "")
        brief = next((l.split(None, 1)[1] for l in lines if l.startswith(("@brief", "\\brief")) and " " in l), "")
        out.append({"name": name, "signature": signature, "summary": (brief or text)[:160]})
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    out = None
    if args[:1] == ["--out"] and len(args) > 1:
        out, args = open(args[1] + "/docs.jsonl", "w", encoding="utf-8"), args[2:]
    for s in args:
        print(json.dumps(dump(s), ensure_ascii=False), file=out or sys.stdout, flush=True)
    if out:
        out.close()
