#!/usr/bin/env python3
"""Fail if the built contract's function list differs from docs/INTERFACE.md.

usage: check_interface.py <spec.json> [docs/INTERFACE.md]

<spec.json> is the output of
    stellar contract info interface --wasm <wasm> --output json
The "Functions" table in INTERFACE.md is compared with it, function by
function: names, argument names and types, and the return type. Anything
added, removed, renamed or retyped is printed as a diff and the script exits
1. See "Keeping this file in sync" in docs/INTERFACE.md for how to fix it.
"""
import json
import re
import sys


def render(t):
    """Render a spec type (stellar-xdr JSON) the way INTERFACE.md writes it."""
    if isinstance(t, str):
        return {
            "address": "Address", "bool": "bool", "bytes": "Bytes",
            "i32": "i32", "i64": "i64", "i128": "i128", "i256": "i256",
            "u32": "u32", "u64": "u64", "u128": "u128", "u256": "u256",
            "string": "String", "symbol": "Symbol", "void": "()",
            "timepoint": "Timepoint", "duration": "Duration", "val": "Val",
            "error": "Error", "muxed_address": "MuxedAddress",
        }.get(t, t)
    (kind, body), = t.items()
    if kind == "vec":
        return "Vec<%s>" % render(body["element_type"])
    if kind == "option":
        return "Option<%s>" % render(body["value_type"])
    if kind == "map":
        return "Map<%s, %s>" % (render(body["key_type"]), render(body["value_type"]))
    if kind == "udt":
        return body["name"]
    if kind == "bytes_n":
        return "BytesN<%s>" % body["n"]
    if kind == "result":
        return "Result<%s, %s>" % (render(body["ok_type"]), render(body["error_type"]))
    if kind == "tuple":
        return "(%s)" % ", ".join(render(x) for x in body["value_types"])
    return kind


def from_spec(path):
    with open(path, encoding="utf-8") as f:
        entries = json.load(f)
    out = {}
    for entry in entries:
        fn = entry.get("function_v0") if isinstance(entry, dict) else None
        if fn is None:
            continue
        args = [(i["name"], render(i["type_"])) for i in fn["inputs"]]
        outputs = [render(o) for o in fn.get("outputs", [])]
        out[fn["name"]] = (args, outputs[0] if outputs else "()")
    return out


def split_top_level(text):
    parts, depth, cur = [], 0, ""
    for ch in text:
        if ch in "<(":
            depth += 1
        elif ch in ">)":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        parts.append(cur)
    return [p.strip() for p in parts]


def from_doc(path):
    with open(path, encoding="utf-8") as f:
        lines = f.read().splitlines()
    start = next(i for i, l in enumerate(lines) if l.strip() == "## Functions")
    out = {}
    for line in lines[start + 1:]:
        if not line.startswith("|"):
            if out:
                break
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        m = re.fullmatch(r"`([a-z_0-9]+)`", cells[0])
        if not m or len(cells) < 3:
            continue  # header or separator row
        arg_text = cells[1].strip("`").strip()
        args = []
        if arg_text.lower() != "none":
            for a in split_top_level(arg_text):
                name, _, typ = a.partition(":")
                args.append((name.strip(), typ.strip()))
        ret = re.match(r"`([^`]+)`", cells[2])
        out[m.group(1)] = (args, ret.group(1) if ret else cells[2])
    return out


def sig(name, args, ret):
    return "%s(%s) -> %s" % (name, ", ".join("%s: %s" % a for a in args), ret)


def main():
    spec_path = sys.argv[1]
    doc_path = sys.argv[2] if len(sys.argv) > 2 else "docs/INTERFACE.md"
    built, documented = from_spec(spec_path), from_doc(doc_path)
    if not documented:
        print("Could not find any functions in the Functions table of %s" % doc_path)
        return 1

    problems = []
    for name in sorted(set(built) | set(documented)):
        if name not in documented:
            problems.append("+ %s    (in the built contract, missing from %s)" % (sig(name, *built[name]), doc_path))
        elif name not in built:
            problems.append("- %s    (in %s, not in the built contract)" % (sig(name, *documented[name]), doc_path))
        elif built[name] != documented[name]:
            problems.append("- %s    (%s)" % (sig(name, *documented[name]), doc_path))
            problems.append("+ %s    (built contract)" % sig(name, *built[name]))

    if not problems:
        print("INTERFACE.md matches the built contract: %d functions." % len(built))
        return 0

    print("docs/INTERFACE.md is out of date with the built contract spec:"+"\n")
    print("\n".join(problems))
    print(
        "\n" + "How to fix: update the Functions table (and any affected types, errors and "
        "events) in %s so it matches the lines marked '+', then commit it in the same PR. "
        "Details: 'Keeping this file in sync' in docs/INTERFACE.md." % doc_path
    )
    return 1


if __name__ == "__main__":
    sys.exit(main())
