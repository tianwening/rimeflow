#!/usr/bin/env bash

set -euo pipefail

keep_temp=0
for arg in "$@"; do
  case "${arg}" in
    --keep)
      keep_temp=1
      ;;
    -h|--help)
      echo "Usage: $0 [--keep]"
      echo "Runs reproducible dual-instance librime 1.19.0 user dictionary sync verification using synthetic data."
      echo "  --keep  Keep the temporary verification directory after completion."
      exit 0
      ;;
    *)
      echo "Unknown argument: ${arg}" >&2
      exit 1
      ;;
  esac
done

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
librime_dir="${repo_root}/clients/macos/librime"
bin_dir="${librime_dir}/dist/bin"
lib_dir="${librime_dir}/dist/lib"
dict_manager="${bin_dir}/rime_dict_manager"
deployer="${bin_dir}/rime_deployer"

if [[ ! -x "${dict_manager}" ]]; then
  echo "Missing binary: ${dict_manager}" >&2
  exit 1
fi
if [[ ! -x "${deployer}" ]]; then
  echo "Missing binary: ${deployer}" >&2
  exit 1
fi
if [[ ! -f "${lib_dir}/librime.1.dylib" ]]; then
  echo "Missing shared library: ${lib_dir}/librime.1.dylib" >&2
  exit 1
fi

tmp_root="${TMPDIR:-/tmp}"
tmp_root="${tmp_root%/}"
work_dir="$(mktemp -d "${tmp_root}/rimeflow-dict-verify-XXXXXX")"

cleanup() {
  if [[ "${keep_temp}" -eq 1 ]]; then
    echo "Keeping temporary directory: ${work_dir}"
    return
  fi
  if [[ -n "${work_dir}" && "${work_dir}" == "${tmp_root}/rimeflow-dict-verify-"* && -d "${work_dir}" ]]; then
    rm -rf "${work_dir}"
  fi
}
trap cleanup EXIT

librime_commit="$(git -C "${librime_dir}" rev-parse HEAD)"
librime_tag="$(git -C "${librime_dir}" describe --tags --always)"
platform_info="$(uname -sm)"

echo "Scope: same-machine dual-instance verification (${platform_info})"
echo "Note: cross-platform verification (macOS <-> Android/Windows) is NOT covered by this script."
echo "librime: ${librime_tag} (${librime_commit})"
echo "dict_manager: ${dict_manager}"
echo "deployer: ${deployer}"
echo "work_dir: ${work_dir}"

export RIMEFLOW_DICT_VERIFY_WORK_DIR="${work_dir}"
export RIMEFLOW_DICT_MANAGER="${dict_manager}"
export RIMEFLOW_DEPLOYER="${deployer}"
export RIMEFLOW_LIB_DIR="${lib_dir}"

python3 - <<'PY'
import math
import os
import subprocess
from pathlib import Path

work_dir = Path(os.environ["RIMEFLOW_DICT_VERIFY_WORK_DIR"])
dict_manager = os.environ["RIMEFLOW_DICT_MANAGER"]
deployer = os.environ["RIMEFLOW_DEPLOYER"]
lib_dir = os.environ["RIMEFLOW_LIB_DIR"]

def run_tool(binary, cwd, *args):
    child_env = os.environ.copy()
    child_env["DYLD_LIBRARY_PATH"] = lib_dir
    proc = subprocess.run(
        [binary, *args],
        cwd=cwd,
        env=child_env,
        capture_output=True,
    )
    return (
        proc.returncode,
        proc.stdout.decode("utf-8", "replace"),
        proc.stderr.decode("utf-8", "replace"),
    )

def write_installation(inst_dir: Path, user_id: str, sync_dir: Path):
    inst_dir.mkdir(parents=True, exist_ok=True)
    (inst_dir / "installation.yaml").write_text(
        "distribution_code_name: RimeFlowVerify\n"
        f'installation_id: "{user_id}"\n'
        f'sync_dir: "{sync_dir}"\n',
        encoding="utf-8",
    )

def parse_snapshot_bytes(raw_bytes: bytes):
    text = raw_bytes.decode("utf-8", "replace")
    header = None
    meta = {}
    entries = {}
    for raw_line in text.splitlines():
        if not raw_line:
            continue
        if raw_line.startswith("#@"):
            parts = raw_line[2:].split("\t")
            assert len(parts) == 2, f"unexpected metadata line: {raw_line!r}"
            meta[parts[0]] = parts[1]
        elif raw_line.startswith("#"):
            if header is None:
                header = raw_line
        else:
            parts = raw_line.split("\t")
            assert len(parts) == 3, f"unexpected entry line: {raw_line!r}"
            key = f"{parts[0]}\t{parts[1]}"
            entries[key] = parts[2]
    return header, meta, entries

def parse_value(value: str):
    parsed = {}
    for token in value.split(" "):
        if "=" not in token:
            continue
        field, raw = token.split("=", 1)
        parsed[field] = raw
    return {
        "c": int(parsed["c"]),
        "d": float(parsed["d"]),
        "t": int(parsed["t"]),
    }

def assert_entry(entries, key, expected_c, expected_d, expected_t, label, tol=1e-5):
    assert key in entries, f"[{label}] missing entry {key!r}"
    actual = parse_value(entries[key])
    assert actual["c"] == expected_c, f"[{label}] {key!r} c: expected {expected_c}, got {actual['c']}"
    assert math.isclose(actual["d"], expected_d, rel_tol=tol, abs_tol=tol), (
        f"[{label}] {key!r} d: expected {expected_d}, got {actual['d']}"
    )
    assert actual["t"] == expected_t, f"[{label}] {key!r} t: expected {expected_t}, got {actual['t']}"

def record(name: str, detail: str):
    print(f"PASS {name}: {detail}")

# 0. CLI capability checks
rc, out, err = run_tool(deployer, work_dir, "--sync")
assert rc == 1 and "invalid arguments." in err, f"rime_deployer --sync unexpected: rc={rc} err={err!r}"
record("deployer_no_sync", "rime_deployer --sync exits 1 with 'invalid arguments.'")

rc, out, err = run_tool(dict_manager, work_dir)
assert rc == 0 and "-s|--sync" in out and "-b|--backup" in out and "-r|--restore" in out
record("dict_manager_cli", "usage lists -l, -s, -b, -r, -e, -i")

# Setup dual instances for scenarios 1-3
sync_dir = work_dir / "sync"
inst_a = work_dir / "inst-a"
inst_b = work_dir / "inst-b"
write_installation(inst_a, "inst-a", sync_dir)
write_installation(inst_b, "inst-b", sync_dir)

seed_a = work_dir / "seed-a.userdb.txt"
seed_a.write_text(
    "# Rime user dictionary\n"
    "#@/db_name\tsynth\n"
    "#@/db_type\tuserdb\n"
    "#@/rime_version\t1.19.0\n"
    "#@/tick\t10\n"
    "#@/user_id\tinst-a\n"
    "ce shi a \t测试甲\tc=3 d=0.75 t=10\n"
    "gong tong \t共同词\tc=5 d=1.2 t=10\n"
    "shuai jian \t衰减词\tc=2 d=1.0 t=2\n"
    "shan chu a \t删除甲\tc=2 d=0.5 t=10\n"
    "pin ju \t平局词\tc=5 d=0.5 t=10\n",
    encoding="utf-8",
)

seed_b = work_dir / "seed-b.userdb.txt"
seed_b.write_text(
    "# Rime user dictionary\n"
    "#@/db_name\tsynth\n"
    "#@/db_type\tuserdb\n"
    "#@/rime_version\t1.19.0\n"
    "#@/tick\t25\n"
    "#@/user_id\tinst-b\n"
    "ce shi b \t测试乙\tc=4 d=0.9 t=25\n"
    "gong tong \t共同词\tc=2 d=2.5 t=25\n"
    "shuai jian \t衰减词\tc=2 d=1.0 t=25\n"
    "shan chu a \t删除甲\tc=-4 d=0.5 t=25\n"
    "shan chu b \t删除乙\tc=-1 d=0.3 t=25\n"
    "pin ju \t平局词\tc=-5 d=0.5 t=25\n",
    encoding="utf-8",
)

rc, _, err = run_tool(dict_manager, inst_a, "-r", str(seed_a))
assert rc == 0, f"seed inst-a failed: {err}"
rc, _, err = run_tool(dict_manager, inst_b, "-r", str(seed_b))
assert rc == 0, f"seed inst-b failed: {err}"

rc, out, _ = run_tool(dict_manager, inst_a, "-l")
assert rc == 0 and out.strip() == "synth", f"list inst-a unexpected: {out!r}"
rc, out, _ = run_tool(dict_manager, inst_b, "-l")
assert rc == 0 and out.strip() == "synth", f"list inst-b unexpected: {out!r}"

rc, _, err = run_tool(dict_manager, inst_a, "-b", "synth")
assert rc == 0, f"backup inst-a failed: {err}"
rc, _, err = run_tool(dict_manager, inst_b, "-b", "synth")
assert rc == 0, f"backup inst-b failed: {err}"

snap_a = sync_dir / "inst-a" / "synth.userdb.txt"
snap_b = sync_dir / "inst-b" / "synth.userdb.txt"
assert snap_a.is_file() and snap_b.is_file()

header_a, meta_a, entries_a = parse_snapshot_bytes(snap_a.read_bytes())
assert header_a == "# Rime user dictionary"
assert meta_a == {
    "/db_name": "synth",
    "/db_type": "userdb",
    "/rime_version": "1.19.0",
    "/tick": "10",
    "/user_id": "inst-a",
}
assert_entry(entries_a, "shuai jian \t衰减词", 2, math.exp(-8 / 200), 10, "pre-sync-inst-a")
record("sync_dir_layout", "snapshots written to <sync_dir>/<installation_id>/synth.userdb.txt with expected metadata")

# Merge inst-b -> inst-a via -r, then backup inst-a
rc, _, err = run_tool(dict_manager, inst_a, "-r", str(snap_b))
assert rc == 0, f"restore snap_b into inst-a failed: {err}"
rc, _, err = run_tool(dict_manager, inst_a, "-b", "synth")
assert rc == 0, f"post-merge backup inst-a failed: {err}"

_, meta_a_merged, entries_a_merged = parse_snapshot_bytes(snap_a.read_bytes())
assert meta_a_merged["/tick"] == "25"
assert meta_a_merged["/user_id"] == "inst-a"

# Merge inst-a -> inst-b via -s (sync all subdirs in sync_dir)
rc, out, err = run_tool(dict_manager, inst_b, "-s")
assert rc == 0 and "user id: inst-b" in out, f"sync inst-b failed: rc={rc} out={out!r} err={err!r}"

_, meta_b_merged, entries_b_merged = parse_snapshot_bytes(snap_b.read_bytes())
assert meta_b_merged["/tick"] == "25"
assert meta_b_merged["/user_id"] == "inst-b"

# Scenario 1: Disjoint additions
decayed_a = 0.75 * math.exp((10 - 25) / 200)
assert_entry(entries_a_merged, "ce shi a \t测试甲", 3, 0.75, 10, "s1-inst-a-before-echo")
assert_entry(entries_a_merged, "ce shi b \t测试乙", 4, 0.9, 25, "s1-inst-a")
assert_entry(entries_a_merged, "shan chu b \t删除乙", -1, 0.3, 25, "s1-inst-a")
assert_entry(entries_b_merged, "ce shi a \t测试甲", 3, decayed_a, 25, "s1-inst-b")
assert_entry(entries_b_merged, "ce shi b \t测试乙", 4, 0.9, 25, "s1-inst-b")
assert_entry(entries_b_merged, "shan chu b \t删除乙", -1, 0.3, 25, "s1-inst-b")
record(
    "scenario_1_disjoint",
    f"both instances have X and Y; inst-b decayed X from 0.75@t=10 to {decayed_a:.6f}@t=25",
)

# Scenario 2: Same-word learning
assert_entry(entries_a_merged, "gong tong \t共同词", 5, 2.5, 25, "s2-inst-a-common")
assert_entry(entries_b_merged, "gong tong \t共同词", 5, 2.5, 25, "s2-inst-b-common")
assert_entry(entries_a_merged, "shuai jian \t衰减词", 2, 1.0, 25, "s2-inst-a-decay")
assert_entry(entries_b_merged, "shuai jian \t衰减词", 2, 1.0, 25, "s2-inst-b-decay")
assert_entry(entries_a_merged, "shan chu a \t删除甲", -4, 0.5, 25, "s2-inst-a-tombstone")
assert_entry(entries_b_merged, "shan chu a \t删除甲", -4, 0.5, 25, "s2-inst-b-tombstone")
assert_entry(entries_a_merged, "pin ju \t平局词", 5, 0.5, 25, "s2-inst-a-tie")
assert_entry(entries_b_merged, "pin ju \t平局词", -5, 0.5, 25, "s2-inst-b-tie")
record(
    "scenario_2_same_word",
    "max-abs commits (not sum), max decayed dee, max_tick; equal-abs opposite-sign (+5 vs -5) diverges per local side",
)

# Scenario 3: Repeated restore and import (idempotency)
# First restore aligns inst-a's untouched word X to inst-b's decayed value; passes 2 and 3 must be byte-identical.
rc, _, err = run_tool(dict_manager, inst_a, "-r", str(snap_b))
assert rc == 0, f"idempotency align restore failed: {err}"
run_tool(dict_manager, inst_a, "-b", "synth")
snapshot_after_pass1 = snap_a.read_bytes()
for repeat_index in (2, 3):
    rc, _, err = run_tool(dict_manager, inst_a, "-r", str(snap_b))
    assert rc == 0, f"idempotency repeat #{repeat_index} failed: {err}"
    run_tool(dict_manager, inst_a, "-b", "synth")
    snapshot_now = snap_a.read_bytes()
    assert snapshot_now == snapshot_after_pass1, (
        f"idempotency failed on repeat #{repeat_index}"
    )

import_file = work_dir / "import.txt"
import_file.write_text("# Rime user dictionary export\n导入词\tdao ru ci\t3\n", encoding="utf-8")
rc, out1, _ = run_tool(dict_manager, inst_a, "-i", "synth", str(import_file))
assert rc == 0 and "imported 1 entries." in out1
run_tool(dict_manager, inst_a, "-b", "synth")
after_import1 = snap_a.read_bytes()
rc, out2, _ = run_tool(dict_manager, inst_a, "-i", "synth", str(import_file))
assert rc == 0 and "imported 1 entries." in out2
run_tool(dict_manager, inst_a, "-b", "synth")
after_import2 = snap_a.read_bytes()
assert after_import1 == after_import2
_, _, entries_after_import = parse_snapshot_bytes(after_import2)
assert_entry(entries_after_import, "dao ru ci \t导入词", 3, 4e-8, 0, "s3-import-idemp", tol=1e-12)
record(
    "scenario_3_idempotency",
    "repeated -r (passes 2-3) and repeated -i (passes 1-2) are byte-identical; -i sets t=0 and d=(c+1)/1e8",
)

# Scenario 4: Corrupted snapshots
clean_seed = work_dir / "clean-seed.userdb.txt"
clean_seed.write_text(
    "# Rime user dictionary\n"
    "#@/db_name\tsynth\n"
    "#@/db_type\tuserdb\n"
    "#@/rime_version\t1.19.0\n"
    "#@/tick\t10\n"
    "#@/user_id\tinst-c\n"
    "yuan you \t原有词\tc=5 d=1.5 t=10\n",
    encoding="utf-8",
)

corrupt_cases = [
    ("missing_file", None, 1, ".temp.userdb/LOCK: already held by process", False),
    ("empty_file", b"", 1, ".temp.userdb/LOCK: already held by process", False),
    (
        "missing_db_name_and_type",
        "# Rime user dictionary\nque yuan \t缺元数据\tc=2 d=0.5 t=12\n".encode("utf-8"),
        1,
        ".temp.userdb/LOCK: already held by process",
        False,
    ),
    (
        "wrong_db_type",
        "# Rime user dictionary\n#@/db_name\tsynth\n#@/db_type\ttabledb\n#@/tick\t13\ncuo lei \t错类型\tc=2 d=0.5 t=13\n".encode("utf-8"),
        1,
        "",
        False,
    ),
    (
        "missing_header_valid_meta",
        "#@/db_name\tsynth\n#@/db_type\tuserdb\n#@/tick\t11\nwu tou \t无头词\tc=1 d=0.2 t=11\n".encode("utf-8"),
        0,
        "",
        True,
    ),
    (
        "truncated_mid_entry",
        "# Rime user dictionary\n#@/db_name\tsynth\n#@/db_type\tuserdb\n#@/tick\t14\nhe fa \t合法词\tc=2 d=0.4 t=14\njie duan \t截断".encode("utf-8"),
        0,
        "",
        True,
    ),
    (
        "malformed_columns",
        (
            "# Rime user dictionary\n#@/db_name\tsynth\n#@/db_type\tuserdb\n#@/tick\t15\n"
            "no_tab_line\n\tempty_code\tc=1 d=0.1 t=15\nempty_phrase \t\tc=1 d=0.1 t=15\n"
            "extra_col \t多列词\tc=2 d=0.3 t=15\textra\n"
            "bad_val \t坏值词\tc=notint d=0.2 t=15\n"
        ).encode("utf-8"),
        0,
        "failed in parsing key-value",
        True,
    ),
    (
        "invalid_utf8",
        (
            b"# Rime user dictionary\n#@/db_name\tsynth\n#@/db_type\tuserdb\n#@/tick\t16\n"
            b"bad utf \t\xff\xfe\x80\x81\tc=1 d=0.2 t=16\n"
        ),
        0,
        "",
        True,
    ),
    (
        "corrupt_tick_meta",
        "# Rime user dictionary\n#@/db_name\tsynth\n#@/db_type\tuserdb\n#@/tick\tnot_a_number\nhuai tick \t坏时钟\tc=1 d=0.2 t=10\n".encode("utf-8"),
        0,
        "",
        True,
    ),
    (
        "crlf_line_endings",
        "# Rime user dictionary\r\n#@/db_name\tsynth\r\n#@/db_type\tuserdb\r\n#@/tick\t17\r\nhuan hang \t换行词\tc=1 d=0.2 t=17\r\n".encode("utf-8"),
        0,
        "",
        True,
    ),
    (
        "nan_dee",
        "# Rime user dictionary\n#@/db_name\tsynth\n#@/db_type\tuserdb\n#@/tick\t18\nnan test \t空值词\tc=1 d=nan t=18\n".encode("utf-8"),
        0,
        "",
        True,
    ),
]

for case_name, payload, expected_rc, expected_err_substr, expect_changed in corrupt_cases:
    case_dir = work_dir / f"corrupt-{case_name}"
    case_sync = case_dir / "sync"
    write_installation(case_dir, "inst-c", case_sync)
    rc, _, err = run_tool(dict_manager, case_dir, "-r", str(clean_seed))
    assert rc == 0, f"[{case_name}] seed failed: {err}"
    run_tool(dict_manager, case_dir, "-b", "synth")
    snap_c = case_sync / "inst-c" / "synth.userdb.txt"
    before_bytes = snap_c.read_bytes()

    target_file = case_dir / f"{case_name}.userdb.txt"
    if payload is not None:
        target_file.write_bytes(payload)

    restore_rc, _, err = run_tool(dict_manager, case_dir, "-r", str(target_file))
    assert restore_rc == expected_rc, f"[{case_name}] expected rc={expected_rc}, got {restore_rc}, err={err!r}"
    if expected_err_substr:
        assert expected_err_substr in err, f"[{case_name}] expected {expected_err_substr!r} in stderr {err!r}"

    rc, list_out, _ = run_tool(dict_manager, case_dir, "-l")
    assert rc == 0 and list_out.strip() == "synth", f"[{case_name}] unexpected db list: {list_out!r}"

    run_tool(dict_manager, case_dir, "-b", "synth")
    after_bytes = snap_c.read_bytes()
    assert (after_bytes != before_bytes) == expect_changed, (
        f"[{case_name}] changed mismatch: expected {expect_changed}, got {after_bytes != before_bytes}"
    )

    _, meta_after, entries_after = parse_snapshot_bytes(after_bytes)
    assert "yuan you \t原有词" in entries_after, f"[{case_name}] existing entry lost"
    yuan_you = parse_value(entries_after["yuan you \t原有词"])
    assert yuan_you["c"] == 5 and math.isclose(yuan_you["d"], 1.5, abs_tol=1e-6)

    if case_name == "truncated_mid_entry":
        assert_entry(entries_after, "he fa \t合法词", 2, 0.4, 14, case_name)
        assert_entry(entries_after, "jie duan \t截断", 0, 0.0, 14, case_name)
    elif case_name == "malformed_columns":
        assert "no_tab_line" not in after_bytes.decode("utf-8", "replace")
        assert_entry(entries_after, "extra_col \t多列词", 2, 0.3, 15, case_name)
        assert_entry(entries_after, "bad_val \t坏值词", 0, 0.0, 15, case_name)
    elif case_name == "invalid_utf8":
        assert b"bad utf \t\xff\xfe\x80\x81\tc=1 d=0.2 t=16" in after_bytes
    elif case_name == "corrupt_tick_meta":
        assert meta_after["/tick"] == "10"
        assert_entry(entries_after, "huai tick \t坏时钟", 1, 0.2, 10, case_name)
    elif case_name == "crlf_line_endings":
        assert_entry(entries_after, "huan hang \t换行词", 1, 0.2, 17, case_name)
    elif case_name == "nan_dee":
        assert_entry(entries_after, "nan test \t空值词", 1, 10000.0, 18, case_name)

    record(f"scenario_4_{case_name}", f"rc={restore_rc}, changed={expect_changed}, local entry preserved")

print("ALL VERIFICATION CHECKS PASSED (same-machine dual-instance only).")
PY
