#!/usr/bin/env python3
"""Generate assets/cmdspecs.json from the compact DSL files in specgen/src/*.spec.

Usage:  python specgen/gen.py                  build assets/cmdspecs.json
        python specgen/gen.py --check F.spec   validate one source file only

DSL (indentation = 2 spaces per nesting level)
------------------------------------------------
  # comment                         blank lines and '#' lines are ignored
  name,alias1,alias2: Description   a command (indent 0) or subcommand (indented)
  name !wrap: Description           '!wrap' marks a wrapper (next word is a command)
  -a,--all: Description             an option of the enclosing command
  -o,--output <fmt:{json|yaml}>: D  an option taking an argument
  <file:file>... [dest:dir]         positional args: <..> required, [..] optional,
                                    '...' suffix = variadic, ':kind' or ':{a|b|c}' choices
  &copy git log                     splice a deep copy of another spec's options,
                                    args and subcommands (path = space-separated names)
  %frag:                            (indent 0) define a reusable fragment
  &use frag                         splice a fragment's options/args/subcommands
  @platforms linux,macos            (indent 0) default platforms for the following
                                    top-level commands in this file; bare
                                    '@platforms' resets to all (empty list)
  name @windows,cmd: Description    per-command platform override ('@all' = empty)
  /S,/s: Description                slash switches (only for windows/cmd-only specs)

Platforms: linux macos windows powershell cmd (empty = every platform). Two
top-level specs may share a name or alias only if no shell sees both at the same
priority (see shell_rank below; it mirrors cmdspec.rs).

Arg kinds: any path file dir command host user group process service package
git_branch git_remote git_ref container image signal interface port url number
"""
import copy
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.join(ROOT, "assets", "cmdspecs.json")

KINDS = {"any", "path", "file", "dir", "command", "host", "user", "group", "process",
         "service", "package", "git_branch", "git_remote", "git_ref", "container",
         "image", "signal", "interface", "port", "url", "number"}

PLATFORMS = {"linux", "macos", "windows", "powershell", "cmd"}
SHELLS = ("posix", "powershell", "cmd")


def shell_rank(platforms, shell):
    """Priority of a spec for a shell (lower wins), or None if invisible to it.
    Keep in sync with `rank` in src/cmdspec.rs."""
    p = set(platforms)
    if shell == "posix":
        if not p:
            return 1
        return 0 if p & {"linux", "macos"} else None
    own = "powershell" if shell == "powershell" else "cmd"
    if own in p:
        return 0
    if "windows" in p:
        return 1
    if not p:
        return 2
    return None


ARG_RE = re.compile(r"([<\[])([^<>\[\]]+)([>\]])(\.\.\.)?")

errors = []
warnings = []


def err(where, msg):
    errors.append(f"{where}: {msg}")


def warn(where, msg):
    warnings.append(f"{where}: {msg}")


def new_spec(names, desc, wrapper=False, platforms=None):
    return {"name": names[0], "aliases": names[1:], "description": desc,
            "subcommands": [], "options": [], "args": [], "wrapper": wrapper,
            "platforms": list(platforms or []), "_directives": []}


def parse_platforms(text, where):
    text = text.strip()
    if text in ("", "all"):
        return []
    out = [p.strip() for p in text.split(",") if p.strip()]
    for p in out:
        if p not in PLATFORMS:
            err(where, f"unknown platform {p!r}")
    return out


def parse_args(text, where):
    args = []
    pos = 0
    text = text.strip()
    for m in ARG_RE.finditer(text):
        if text[pos:m.start()].strip():
            err(where, f"junk in arg list: {text[pos:m.start()]!r}")
        pos = m.end()
        open_, body, close, dots = m.groups()
        if (open_ == "<") != (close == ">"):
            err(where, f"mismatched brackets in {m.group(0)!r}")
        arg = {"name": body, "kind": "any", "choices": [], "optional": open_ == "[",
               "variadic": bool(dots)}
        if ":" in body:
            name, kind = body.split(":", 1)
            arg["name"] = name
            if kind.startswith("{") and kind.endswith("}"):
                arg["choices"] = [c for c in kind[1:-1].split("|") if c]
            elif kind in KINDS:
                arg["kind"] = kind
            else:
                err(where, f"unknown arg kind {kind!r}")
        if not arg["name"]:
            err(where, "arg without a name")
        args.append(arg)
    if text[pos:].strip():
        err(where, f"junk in arg list: {text[pos:]!r}")
    return args


def parse_file(path, tops, frags):
    stack = []  # (indent, spec)
    default_platforms = []
    with open(path, encoding="utf-8") as f:
        lines = f.read().split("\n")
    for lineno, raw in enumerate(lines, 1):
        where = f"{os.path.basename(path)}:{lineno}"
        line = raw.rstrip()
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if "\t" in line[: len(line) - len(line.lstrip())]:
            err(where, "tab indentation")
            continue
        indent = len(line) - len(line.lstrip(" "))
        body = line.strip()
        while stack and stack[-1][0] >= indent:
            stack.pop()
        parent = stack[-1][1] if stack else None

        if body.startswith("@platforms"):
            if indent != 0:
                err(where, "@platforms must be at indent 0")
            default_platforms = parse_platforms(body[len("@platforms"):], where)
            stack = []
            continue

        if body.startswith("&"):
            if parent is None:
                err(where, "directive outside a spec")
                continue
            verb, _, rest = body[1:].partition(" ")
            if verb not in ("copy", "use"):
                err(where, f"unknown directive {verb!r}")
                continue
            parent["_directives"].append((verb, rest.strip(), where))
            continue

        if body.startswith("<") or body.startswith("["):
            if parent is None:
                err(where, "args outside a spec")
                continue
            parent["args"].extend(parse_args(body, where))
            continue

        head, sep, desc = body.partition(": ")
        if not sep:
            if body.endswith(":"):
                head, desc = body[:-1], ""
            else:
                err(where, f"missing ': description' in {body!r}")
                continue
        desc = desc.strip()

        if head.startswith(("-", "+", "/")):
            if parent is None:
                err(where, "option outside a spec")
                continue
            m = re.match(r"^(\S+)(?:\s+(.*))?$", head)
            names = [n for n in m.group(1).split(",") if n]
            arg = None
            if m.group(2):
                parsed = parse_args(m.group(2), where)
                if len(parsed) != 1:
                    err(where, "option must take exactly one arg")
                else:
                    arg = parsed[0]
            for n in names:
                if not n.startswith(("-", "+", "/")) or len(n) < 2:
                    err(where, f"option name {n!r} must start with -, + or /")
            parent["options"].append({"names": names, "description": desc, "arg": arg,
                                      "_where": where})
            continue

        # command / subcommand / fragment
        wrapper = False
        if " !wrap" in head:
            wrapper = True
            head = head.replace(" !wrap", "")
        platforms = None
        pm = re.search(r"\s@(\S+)", head)
        if pm:
            platforms = parse_platforms(pm.group(1), where)
            head = head[:pm.start()] + head[pm.end():]
        if head.startswith("%"):
            if indent != 0:
                err(where, "fragment must be at indent 0")
                continue
            spec = new_spec([head[1:]], "frag")
            frags[head[1:]] = spec
            stack.append((indent, spec))
            continue
        names = [n.strip() for n in head.split(",") if n.strip()]
        if not names or any(" " in n for n in names):
            err(where, f"bad command names {head!r}")
            continue
        spec = new_spec(names, desc, wrapper)
        spec["_where"] = where
        if parent is None:
            spec["platforms"] = list(default_platforms if platforms is None else platforms)
        elif platforms is not None:
            err(where, "platforms are only allowed on top-level commands")
        if parent is None:
            if indent != 0:
                err(where, "top-level command must have indent 0")
            tops.append(spec)
        else:
            parent["subcommands"].append(spec)
        stack.append((indent, spec))


def find_path(tops, path):
    words = path.split()
    cur = None
    pool = tops
    for w in words:
        nxt = None
        for s in pool:
            if s["name"] == w or w in s["aliases"]:
                nxt = s
                break
        if nxt is None:
            return None
        cur = nxt
        pool = cur["subcommands"]
    return cur


def resolve(spec, tops, frags, seen):
    if id(spec) in seen:
        return
    seen.add(id(spec))
    for verb, target, where in spec["_directives"]:
        src = frags.get(target) if verb == "use" else find_path(tops, target)
        if src is None:
            err(where, f"&{verb} target not found: {target!r}")
            continue
        resolve(src, tops, frags, seen)
        spec["options"].extend(copy.deepcopy(src["options"]))
        spec["args"].extend(copy.deepcopy(src["args"]))
        spec["subcommands"].extend(copy.deepcopy(src["subcommands"]))
    spec["_directives"] = []
    for sub in spec["subcommands"]:
        resolve(sub, tops, frags, seen)


def validate_desc(desc, where, what):
    if not desc:
        err(where, f"{what} has an empty description")
        return
    if len(desc) > 60:
        warn(where, f"{what} description > 60 chars ({len(desc)}): {desc!r}")
    if desc.endswith("."):
        warn(where, f"{what} description ends with a period")
    if desc[0].islower() and not desc.split()[0].startswith(("e.g", "i.e")):
        warn(where, f"{what} description is not sentence case: {desc!r}")


def validate(spec, path, slash_ok):
    where = spec.get("_where", path)
    validate_desc(spec["description"], where, path)
    subnames = {}
    for sub in spec["subcommands"]:
        for n in [sub["name"]] + sub["aliases"]:
            if n in subnames:
                err(sub.get("_where", where), f"duplicate subcommand {path} {n}")
            subnames[n] = True
        validate(sub, f"{path} {sub['name']}", slash_ok)
    optnames = {}
    for o in spec["options"]:
        validate_desc(o["description"], o["_where"], f"{path} {o['names'][0]}")
        for n in o["names"]:
            if n.startswith("/") and not slash_ok:
                err(o["_where"], f"{path}: slash option {n} needs a windows/cmd-only spec")
            if n in optnames:
                err(o["_where"], f"duplicate option {path} {n}")
            optnames[n] = True
    seen_variadic = False
    for a in spec["args"]:
        if seen_variadic and not a["optional"]:
            pass  # e.g. cp <src>... <dest> is legitimate
        seen_variadic = seen_variadic or a["variadic"]


def strip(obj):
    """Drop private keys and empty/default fields."""
    if isinstance(obj, list):
        return [strip(x) for x in obj]
    if not isinstance(obj, dict):
        return obj
    out = {}
    for k, v in obj.items():
        if k.startswith("_"):
            continue
        if v in (None, False, "", [], {}):
            continue
        if k == "platforms" and not v:
            continue
        if k == "kind" and v == "any":
            continue
        out[k] = strip(v)
    return out


def sort_key(spec):
    return (spec["name"], spec["platforms"])


def main():
    tops, frags = [], {}
    src_dir = os.path.join(HERE, "src")
    files = sorted(f for f in os.listdir(src_dir) if f.endswith(".spec"))
    check_only = None
    if len(sys.argv) > 2 and sys.argv[1] == "--check":
        # Validate only the named files (plus 00_*.spec fragments); never writes output.
        check_only = set(sys.argv[2:])
        files = [f for f in files if f in check_only or f.startswith("00_")]
    for fn in files:
        parse_file(os.path.join(src_dir, fn), tops, frags)
    seen = set()
    for t in tops:
        resolve(t, tops, frags, seen)

    for shell in SHELLS:
        seen = {}
        for t in tops:
            r = shell_rank(t["platforms"], shell)
            if r is None:
                continue
            for n in [t["name"]] + t["aliases"]:
                # Windows shells match case-insensitively.
                key = (n if shell == "posix" else n.lower(), r)
                if key in seen and seen[key] is not t:
                    err(t["_where"], f"{shell}: duplicate name/alias {n!r} at rank {r} "
                                     f"(also {seen[key]['_where']})")
                seen[key] = t
    for t in tops:
        slash_ok = bool(t["platforms"]) and set(t["platforms"]) <= {"windows", "cmd"}
        validate(t, t["name"], slash_ok)

    tops.sort(key=sort_key)
    data = strip(tops)

    for w in warnings:
        print("warning:", w, file=sys.stderr)
    for e in errors:
        print("error:", e, file=sys.stderr)
    if errors:
        print(f"{len(errors)} errors; not writing output", file=sys.stderr)
        sys.exit(1)

    text = json.dumps(data, separators=(",", ":"), ensure_ascii=False)
    if check_only is not None:
        print(f"check ok: {len(tops)} top-level commands, {len(warnings)} warnings")
        return
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)

    def count(specs):
        return sum(1 + count(s["subcommands"]) for s in specs)

    def count_opts(specs):
        return sum(len(s["options"]) + count_opts(s["subcommands"]) for s in specs)

    print(f"{len(tops)} top-level commands, {count(tops)} specs incl. subcommands, "
          f"{count_opts(tops)} options, {len(text)} bytes, {len(warnings)} warnings")
    for shell in SHELLS:
        n = sum(1 for t in tops if shell_rank(t["platforms"], shell) is not None)
        print(f"  visible to {shell}: {n}")
    tally = {}
    for t in tops:
        key = ",".join(t["platforms"]) or "all"
        tally[key] = tally.get(key, 0) + 1
    print("  by platforms: " + ", ".join(f"{k}={v}" for k, v in sorted(tally.items())))


if __name__ == "__main__":
    main()
