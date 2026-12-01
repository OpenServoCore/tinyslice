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
  one cold tinyslice panic function, or anything from `core::fmt` is linked.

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


def symbols(elf):
    out = subprocess.run([NM, "--defined-only", elf], capture_output=True, text=True, check=True).stdout
    return {line.split()[-1] for line in out.splitlines() if line.split()}


def functions(elf):
    """Returns {name: [(mnemonic, operands)]} from the disassembly."""
    out = subprocess.run([OBJDUMP, "-d", "--no-show-raw-insn", "--no-print-imm-hex", elf],
                         capture_output=True, text=True, check=True).stdout
    funcs, cur = {}, None
    for line in out.splitlines():
        m = re.match(r"^[0-9a-f]+ <(.+)>:$", line)
        if m:
            cur = funcs.setdefault(m.group(1), [])
            continue
        m = re.match(r"^\s*[0-9a-f]+:\s+(\S+)\s*(.*)$", line)
        if m and cur is not None:
            cur.append((m.group(1), m.group(2)))
    return funcs


def fail(msg):
    failures.append(msg)
    print("FAIL", msg)


def no_calls(where, name, body):
    for mn, ops in body:
        if mn in ("call", "tail", "jal", "jalr") or (mn == "jr" and ops != "ra") or "<mem" in ops:
            fail(f"{where}: {name} calls out: {mn} {ops}")
            return False
    return True


def accesses(body):
    loads = [WIDTH[mn] for mn, _ in body if mn in WIDTH and mn.startswith("l")]
    stores = [WIDTH[mn] for mn, _ in body if mn in WIDTH and mn.startswith("s")]
    return loads, stores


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
                body = [x for x in body if "<memcpy>" not in x[1]]
            no_calls(where, name, body)
            checked += 1
    for ty in ELEM:
        body = funcs.get(f"copy_{ty}_any", [])
        if not any("<memcpy>" in ops for _, ops in body):
            fail(f"{where}: copy_{ty}_any does not call memcpy, so the call check above proves nothing")
    for s in sorted(symbols(elf)):
        if "memchr" in s or PANIC.search(s):
            fail(f"{where}: links {s}")
    print(f"{where}: {checked} functions checked")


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
    for name in ("cfs_any", "uninit_any"):
        calls = [ops for mn, ops in funcs.get(name, []) if re.search(r"<[^>+]+>", ops) and mn in ("jal", "jalr", "call", "j", "tail", "jr")]
        targets = {re.search(r"<([^>+]+)>", ops).group(1) for ops in calls}
        targets.discard(name)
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
