#!/usr/bin/env python3
"""Checks the generated code of tinyslice.

Builds the programs in ci/probe for riscv32imc-unknown-none-elf with fat LTO at
opt-level 3 (`release`) and "s" (`release-s`), disassembles them and fails if:

- a copy, fill or compare of 1, 2 or 3 elements (a constant count, or a
  run-time count known to be 1..=3), or a copy of a run-time count known to be
  0..=3, calls anything, a mem routine included;
- such a copy or fill uses a load or store of another width than the element,
  or, for a constant count n, other than n loads and n stores;
- any memchr symbol is linked;
- a program whose lengths are provably equal keeps a length check or links any
  panic symbol;
- where the lengths are not provably equal, the check calls anything but the
  one cold tinyslice panic function, or anything from `core::fmt` is linked;
- the capped copy, for any count, calls anything, loops, or makes other than
  `min(count, MAX)` loads and stores of the element's width in address order
  (`MAX` of each for a run-time count);
- `all_eq` calls anything, stores, or is other than one loop with one load of
  the element's width;
- a split copy whose lengths add up calls anything but `memcpy`, twice, or
  makes other than three byte loads and three byte stores per part;
- the capped copy from two parts calls anything, loops, or makes other than
  `MAX` loads and `MAX` stores of the element's width per part (`count` of
  each, at offsets 0 to count - 1, for constant parts that fill the cap);
- a little-endian byte store or load calls anything, loops, touches the
  stack, makes an access of the other kind or wider than a byte, or makes
  other than 4 accesses at offsets 0 to 3 for a constant count (4 to 8 along
  the branches of a run-time count);
- the ring read calls anything, loops, stores, or makes other than one byte
  load per byte, or branches on a ring of constant length (one branch, the
  empty ring, on a ring of run-time length).

usage: codegen_check.py   (from the repository root; needs cargo and the
llvm-tools component)
"""
import glob
import os
import re
import subprocess
import sys

TARGET = "riscv32imc-unknown-none-elf"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROBE = os.path.join(ROOT, "ci", "probe")
TARGET_DIR = os.environ.get("CARGO_TARGET_DIR", os.path.join(PROBE, "target"))
WIDTH = {"lb": 1, "lbu": 1, "lh": 2, "lhu": 2, "lw": 4, "sb": 1, "sh": 2, "sw": 4}
ELEM = {"u8": 1, "u16": 2, "u32": 4}
PANIC = re.compile(r"panic|unwrap_failed|expect_failed|slice_.*_fail|bounds_check|len_mismatch", re.I)

failures = []


def tool(name):
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, check=True).stdout.strip()
    found = glob.glob(os.path.join(sysroot, "lib", "rustlib", "*", "bin", name))
    if not found:
        sys.exit(f"{name} not found. Install it with `rustup component add llvm-tools`.")
    return found[0]


OBJDUMP, NM = tool("llvm-objdump"), tool("llvm-nm")


def build(profile, binary, features):
    cmd = ["cargo", "build", "--manifest-path", os.path.join(PROBE, "Cargo.toml"), "--target", TARGET,
           "--profile", profile, "--bin", binary]
    if features:
        cmd += ["--features", features]
    subprocess.run(cmd, check=True, env=dict(os.environ, CARGO_TARGET_DIR=TARGET_DIR))
    return os.path.join(TARGET_DIR, TARGET, profile, binary)


def addresses(elf):
    """Returns {name: address} of every defined symbol."""
    out = subprocess.run([NM, "--defined-only", elf], capture_output=True, text=True, check=True).stdout
    found = {}
    for line in out.splitlines():
        f = line.split()
        if len(f) == 3:
            found[f[2]] = int(f[0], 16)
    return found


def symbols(elf):
    return set(addresses(elf))


def functions(elf):
    """Returns {name: [(address, mnemonic, operands)]} for every function symbol.

    Identical functions are merged into one, and the disassembly labels only
    one of the names, so each name is looked up by its address.
    """
    out = subprocess.run([OBJDUMP, "-d", "--no-show-raw-insn", "--no-print-imm-hex", elf],
                         capture_output=True, text=True, check=True).stdout
    at, cur = {}, None
    for line in out.splitlines():
        m = re.match(r"^([0-9a-f]+) <(.+)>:$", line)
        if m:
            cur = at.setdefault(int(m.group(1), 16), [])
            continue
        m = re.match(r"^\s*([0-9a-f]+):\s+(\S+)\s*(.*)$", line)
        if m and cur is not None:
            cur.append((int(m.group(1), 16), m.group(2), m.group(3)))
    return {name: at[a] for name, a in addresses(elf).items() if a in at}


def fail(msg):
    failures.append(msg)
    print("FAIL", msg)


def no_calls(where, name, body):
    for _, mn, ops in body:
        if mn in ("call", "tail", "jal", "jalr") or (mn == "jr" and ops != "ra") or "<mem" in ops:
            fail(f"{where}: {name} calls out: {mn} {ops}")
            return False
    return True


def calls(body):
    """Returns the names of the functions `body` calls or jumps into, one per site."""
    if not body:
        return []
    start, end = body[0][0], body[-1][0]
    found = []
    for _, mn, ops in body:
        t = re.search(r"<([^>+]+)>", ops)
        if not t or mn not in ("call", "tail", "jal", "jalr", "jr", "j"):
            continue
        m = re.search(r"0x([0-9a-f]+) <", ops)
        if m and start <= int(m.group(1), 16) <= end:
            continue
        found.append(t.group(1))
    return found


def loops(body):
    """Returns the number of loops in `body`, as the targets of its back edges."""
    if not body:
        return 0
    index = {a: i for i, (a, _, _) in enumerate(body)}
    succ = []
    for i, (_, mn, ops) in enumerate(body):
        nxt = [i + 1] if i + 1 < len(body) else []
        m = re.search(r"0x([0-9a-f]+) <", ops)
        tgt = [index[int(m.group(1), 16)]] if m and int(m.group(1), 16) in index else []
        if mn in ("ret", "jr", "tail", "unimp"):
            succ.append([])
        elif mn == "j":
            succ.append(tgt)
        elif mn.startswith("b"):
            succ.append(nxt + tgt)
        else:
            succ.append(nxt)
    headers, state, stack = set(), {0: 1}, [(0, iter(succ[0]))]
    while stack:
        node, it = stack[-1]
        nxt = next(it, None)
        if nxt is None:
            state[node] = 2
            stack.pop()
        elif state.get(nxt) == 1:
            headers.add(nxt)
        elif nxt not in state:
            state[nxt] = 1
            stack.append((nxt, iter(succ[nxt])))
    return len(headers)


def accesses(body, skip_stack=False):
    """Returns the load widths and the store widths of `body`, in order."""
    kept = [(mn, ops) for _, mn, ops in body if mn in WIDTH and not (skip_stack and "(sp)" in ops)]
    loads = [WIDTH[mn] for mn, _ in kept if mn.startswith("l")]
    stores = [WIDTH[mn] for mn, _ in kept if mn.startswith("s")]
    return loads, stores


def offsets(body, kind):
    """Returns the immediate offsets of the loads (`l`) or stores (`s`), in order."""
    return [int(re.search(r"(-?\d+)\(", ops).group(1)) for _, mn, ops in body
            if mn in WIDTH and mn.startswith(kind)]


def check_slice(profile):
    elf = build(profile, "slice", "")
    where = f"slice {profile}"
    funcs = functions(elf)
    checked = 0
    for name, body in sorted(funcs.items()):
        m = re.match(r"^(copy|cfs|uninit|fill)_(u8|u16|u32)_(1|2|3|rt|rt0)$", name)
        if m:
            form, ty, n = m.groups()
            w = ELEM[ty]
            no_calls(where, name, body)
            loads, stores = accesses(body)
            want_loads = 0 if form == "fill" else None
            if n in ("rt", "rt0"):
                if not stores or any(x != w for x in loads + stores) or (form == "fill" and loads):
                    fail(f"{where}: {name}: loads {loads}, stores {stores}, want width {w}")
            else:
                k = int(n)
                want_loads = [] if form == "fill" else [w] * k
                if loads != want_loads or stores != [w] * k:
                    fail(f"{where}: {name}: loads {loads}, stores {stores}, want {want_loads} and {[w] * k}")
            checked += 1
        elif name in ("eq_u8_3", "eq_u8_rt", "contains_any", "same_len_any"):
            if name == "same_len_any":
                body = [x for x in body if "<memcpy>" not in x[2]]
            no_calls(where, name, body)
            checked += 1
    checked += check_new_forms(where, funcs)
    for ty in ELEM:
        body = funcs.get(f"copy_{ty}_any", [])
        if not any("<memcpy>" in ops for _, _, ops in body):
            fail(f"{where}: copy_{ty}_any does not call memcpy, so the call check above proves nothing")
    for s in sorted(symbols(elf)):
        if "memchr" in s or PANIC.search(s):
            fail(f"{where}: links {s}")
    print(f"{where}: {checked} functions checked")


def check_new_forms(where, funcs):
    """Checks the capped copy, all_eq and the split copy."""
    checked = 0
    for name in ("split_from_same", "split_to_same", "cap_safe_u8_4"):
        if name not in funcs:
            fail(f"{where}: {name} is missing")
    for name, body in sorted(funcs.items()):
        m = re.match(r"^cap_(u8|u16|u32)_(\d)_(rt|k\d)$", name)
        if not m:
            continue
        ty, cap, n = m.groups()
        w, cap = ELEM[ty], int(cap)
        k = cap if n == "rt" else min(int(n[1:]), cap)
        no_calls(where, name, body)
        loads, stores = accesses(body)
        order = [w * i for i in range(k)]
        if loads != [w] * k or stores != [w] * k or offsets(body, "l") != order or offsets(body, "s") != order:
            fail(f"{where}: {name}: loads {loads} at {offsets(body, 'l')}, stores {stores} at "
                 f"{offsets(body, 's')}, want {k} of width {w} at {order}")
        if loops(body):
            fail(f"{where}: {name} loops")
        checked += 1
    if checked < 30:
        fail(f"{where}: only {checked} capped copies found")

    body = funcs.get("cap_safe_u8_4", [])
    no_calls(where, "cap_safe_u8_4", body)
    if accesses(body) != ([1] * 4, [1] * 4) or loops(body):
        fail(f"{where}: cap_safe_u8_4: accesses {accesses(body)}, {loops(body)} loops")

    for ty, w in (("u8", 1), ("i16", 2), ("u32", 4)):
        name = f"all_eq_{ty}"
        body = funcs.get(name, [])
        no_calls(where, name, body)
        if accesses(body) != ([w], []) or loops(body) != 1:
            fail(f"{where}: {name}: accesses {accesses(body)}, {loops(body)} loops, want one load of {w}")
        checked += 1

    for name, w, cap in (("split_cap_u8_4", 1, 4), ("split_cap_u8_2", 1, 2), ("split_cap_u16_3", 2, 3),
                         ("split_cap_u32_4", 4, 4)):
        body = funcs.get(name, [])
        no_calls(where, name, body)
        if accesses(body) != ([w] * 2 * cap, [w] * 2 * cap) or loops(body):
            fail(f"{where}: {name}: accesses {accesses(body)}, {loops(body)} loops, want {2 * cap} of width {w} each")
        checked += 1
    body = funcs.get("split_cap_word", [])
    no_calls(where, "split_cap_word", body)
    if accesses(body) != ([1] * 4, [1] * 4) or offsets(body, "s") != [0, 1, 2, 3] or loops(body):
        fail(f"{where}: split_cap_word: accesses {accesses(body)}, stores at {offsets(body, 's')}, {loops(body)} loops")
    checked += 1

    # Plain accesses: the compiler may order or duplicate them along the
    # count's branches, so a run-time count is pinned by width and bounds.
    for name, kind, const in (("le_write_rt", "s", False), ("le_write_4", "s", True), ("le_put_rt", "s", False),
                              ("le_read_rt", "l", False), ("le_read_4", "l", True), ("le_get_rt", "l", False)):
        body = funcs.get(name, [])
        no_calls(where, name, body)
        loads, stores = accesses(body)
        used, other = (stores, loads) if kind == "s" else (loads, stores)
        ok = bool(body) and not other and set(used) == {1} and not loops(body)
        ok = ok and (sorted(offsets(body, kind)) == [0, 1, 2, 3] if const else 4 <= len(used) <= 8)
        if not ok or any(re.search(r"\bsp\b", ops) for _, _, ops in body):
            fail(f"{where}: {name}: loads {loads}, stores {stores} at {offsets(body, kind)}, {loops(body)} loops, "
                 f"want only byte {'stores' if kind == 's' else 'loads'}, {'4 at 0..3' if const else '4 to 8'}, "
                 f"no stack")
        checked += 1

    for name, n, branches in (("ring_4_const", 4, 0), ("ring_2_const", 2, 0), ("ring_4_rt", 4, 1)):
        body = funcs.get(name, [])
        no_calls(where, name, body)
        b = [mn for _, mn, _ in body if mn.startswith("b") or mn == "j"]
        if not body or accesses(body) != ([1] * n, []) or loops(body) or len(b) != branches:
            fail(f"{where}: {name}: accesses {accesses(body)}, branches {b}, {loops(body)} loops, want {n} byte "
                 f"loads and {branches} branches")
        checked += 1

    for name in ("split_from_same", "split_to_same"):
        body = funcs.get(name, [])
        targets = calls(body)
        if targets != ["memcpy", "memcpy"] or accesses(body, skip_stack=True) != ([1] * 6, [1] * 6):
            fail(f"{where}: {name}: calls {targets}, accesses {accesses(body, skip_stack=True)}")
        checked += 1
    return checked


def check_mismatch(profile):
    elf = build(profile, "mismatch", "")
    where = f"mismatch {profile}"
    syms = symbols(elf)
    cold = sorted(s for s in syms if "len_mismatch" in s)
    panics = sorted(s for s in syms if PANIC.search(s) and s not in cold)
    if len(cold) != 1:
        fail(f"{where}: want one tinyslice panic function, found {cold}")
    if any("panic_fmt" not in s for s in panics):
        fail(f"{where}: links {panics}")
    for s in sorted(syms):
        if re.search(r"4core3fmt|core::fmt", s):
            fail(f"{where}: links {s}")
    funcs = functions(elf)
    for name in ("cfs_any", "uninit_any", "split_from_any", "split_to_any"):
        if name not in funcs:
            fail(f"{where}: {name} is missing")
            continue
        targets = set(calls(funcs[name]))
        if targets - {cold[0] if cold else "", "memcpy"} or (cold and cold[0] not in targets):
            fail(f"{where}: {name} calls {sorted(targets)}")
    print(f"{where}: {[c.split('9tinyslice')[-1] for c in cold]} and {len(panics)} core panic entry")


def main():
    for profile in ("release", "release-s"):
        check_slice(profile)
        check_mismatch(profile)
    if failures:
        print(f"{len(failures)} failures")
        sys.exit(1)
    print("codegen check passed")


if __name__ == "__main__":
    main()
