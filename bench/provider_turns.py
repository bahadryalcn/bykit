"""Offline Bycoda turn evidence. No providers, settings, transcripts or DB access."""
import argparse
import hashlib
import json
from pathlib import Path
import re
from statistics import median


MODELS = {"g": "antigravity/hydrogen", "h": "claude/haiku", "t": "codex/terra"}
EXPECTED = {
    "3": {"spaces": 16},
    "4": {"files": {"src/sql.rs": 3, "src/sql/inspect.rs": 2}},
    "5": {"version": "7.5.1"},
}
# Reference only. The old runner did not attest the checkout or prompt per turn.
REVISION = "5f15eb22f1c3c4773e4cd00bad7614415ae6cc36"
FIXTURES = {
    "3": ("src/diff.rs", "982be87d148d9006c11882dc09554a5150aa4454"),
    "4": ("src", "82396c0f9f12c878b4c031602f079cc28e6c141d"),
    "5": ("site/ui/package-lock.json", "9e5be9217a4d8c7235c9a47807f063fe1a3df4d4"),
}
PROMPTS = {
    "3": "f700249fa953e1d0a03d84ac784dd85d2d6c15605486c42e645fcd2e6a584745",
    "4": "ba62f612cddce222eaea5663951208276f4ec4c05c9366e611d40b0f8cb007f2",
    "5": "b5a4910b3c841fa0a8809e42798b87a760f7d54b8fd4d56973c9c71c7dc6ccfd",
}
ARMS = ("off", "on")
KEY = re.compile(r"([ght])([345])#([1-9][0-9]{0,4})")
MEASURES = ("tokens", "input", "cacheRead", "cacheWrite", "output", "hostTurnMs",
            "modelCalls", "toolCalls", "commandErrors", "confirmedRetries")


def unique(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("Duplicate JSON key")
    return dict(pairs)


def load(path):
    return json.loads(path.read_text(encoding="utf-8-sig"), object_pairs_hook=unique)


def check_answer(task, text):
    """Ignore object key order. Keep fenced answers separate from strict JSON."""
    if not isinstance(text, str):
        return None, None
    fenced = re.fullmatch(r"\s*```(?:json)?\s*(.*?)\s*```\s*", text, re.S | re.I)
    try:
        value = json.loads(fenced[1] if fenced else text, object_pairs_hook=unique)
        # Python equates True with 1, and 16 with 16.0. Match exact JSON types.
        return json.dumps(value, sort_keys=True, allow_nan=False) == json.dumps(
            EXPECTED[task], sort_keys=True
        ), fenced is None and isinstance(value, dict)
    except (ValueError, RecursionError):
        return False, False


def count(value):
    return value if type(value) is int and 0 <= value < 2**53 else None


def initial_route(titles, missing_rg):
    if not titles:
        return "unknown"
    first = titles[0].strip().lower()
    if missing_rg:
        return "rg_unavailable"
    if re.match(r"^(?:mcp(?: tool)?[: ]+)?(?:mcp__bykit__)?bykit_batch\b", first):
        return "bykit_batch"
    if re.match(r"^(?:mcp(?: tool)?[: ]+)?(?:mcp__bykit__)?bykit_(read|find|symbol|json|diff|log|sql)\b", first):
        return "bykit_direct"
    if first.startswith("execute:"):
        if re.search(r"(?:^execute:\s*|&&\s*|;\s*)[\"']?bykit(?:\.exe)?\s+", first):
            return "bykit_cli"
        if re.match(r"execute:\s*[\"']?rg(?:\.exe)?\s+", first):
            return "rg"
        return "shell_unspecified"
    if first.startswith("search:"):
        return "native_search"
    if first.startswith("read:"):
        return "native_read"
    return "unknown"


def counters(model, raw, audit):
    # One Host turn snapshot or none. Never sum cumulative snapshots or context.used.
    measurements = raw.get("metrics")
    host = measurements[0] if isinstance(measurements, list) and len(measurements) == 1 else {}
    inp, out, read, write = (count(host.get(k + "Tokens"))
                             for k in ("input", "output", "cacheRead", "cacheWrite"))
    tokens = count(audit.get("tokens"))
    audit_read, audit_out = count(audit.get("cacheRead")), count(audit.get("output"))
    if model == "t" and inp is not None:
        inp = inp - read if read is not None and inp >= read else None
    host_total = sum((inp, out, read, write)) if None not in (inp, out, read, write) else None
    mismatch = any(a != b for a, b in ((tokens, host_total), (audit_read, read), (audit_out, out))
                   if a is not None and b is not None)
    if tokens is None:
        tokens = host_total
    if read is None:
        read = audit_read
    if out is None:
        out = audit_out
    # Legacy Hydrogen rows report no cache-write split. Never infer a zero.
    if tokens is not None and sum(x for x in (read, write, inp, out) if x is not None) > tokens:
        mismatch = True
    source = ("conflict" if mismatch else "unknown" if tokens is None else
              "host_only" if count(audit.get("tokens")) is None else
              "audit_only" if host_total is None else "cross_checked")
    return {"meter": source, "tokens": None if mismatch else tokens, "input": inp,
            "cacheRead": read, "cacheWrite": write, "output": out,
            "inputPlusWrites": tokens - read - out
            if not mismatch and None not in (tokens, read, out) else None}


def runtime_evidence(entry):
    """Only explicitly observed capabilities. Configured does not imply loaded."""
    observed = entry.get("runtime", {})
    if not isinstance(observed, dict):
        raise ValueError("Invalid runtime")
    result = {}
    for key in ("bykitEnabled", "bykitOnPath", "binaryVerified", "workspaceMatched",
                "rgOnPath", "hookConfigured", "hookLoaded", "hookEvent", "hookRewritten"):
        value = observed.get(key)
        if value is not None and type(value) is not bool:
            raise ValueError("Expected boolean runtime evidence")
        result[key] = value
    for key in ("modelVersion", "bykitVersion", "rgVersion"):
        version = observed.get(key)
        pattern = r"[0-9]{1,4}(?:\.[0-9]{1,4}){1,3}"
        if key == "bykitVersion":
            pattern += r"|[0-9]{1,4}(?:\.[0-9]{1,4}){2}-preview\.[1-9][0-9]{0,14}"
        if version is not None and (not isinstance(version, str) or not re.fullmatch(pattern, version)):
            raise ValueError("Invalid version")
        result[key] = version
    shell = observed.get("shell")
    if shell not in (None, "powershell", "pwsh", "cmd", "bash", "sh", "zsh", "fish"):
        raise ValueError("Unexpected shell")
    result["shell"] = shell
    tools = observed.get("loadedBykitTools")
    allowed = {"bykit_" + name for name in ("batch", "read", "find", "diff", "json", "symbol", "log", "sql")}
    if tools is not None:
        if not isinstance(tools, list) or len(tools) > 8 or any(t not in allowed for t in tools):
            raise ValueError("Invalid tool evidence")
        tools = sorted(set(tools))
    result["loadedBykitTools"] = tools
    return result


def turn(arm, key, raw, audit):
    model, task, trial = KEY.fullmatch(key).groups()
    if audit and (audit["model"], audit["task"]) != (model, task):
        raise ValueError("Mismatched audit identity")
    titles = raw.get("tools")
    if titles is not None and (not isinstance(titles, list) or
                               not all(isinstance(title, str) for title in titles)):
        raise ValueError("Invalid tool list")
    size = len(titles) if titles is not None else count(audit.get("tools"))
    if audit and count(audit.get("tools")) != size:
        raise ValueError("Mismatched tool counts")

    def indices(name):
        entries = audit.get(name)
        if entries is not None and (not isinstance(entries, list) or size is None
                                    or any(count(i) is None or i >= size for i in entries)
                                    or len(set(entries)) != len(entries)):
            raise ValueError("Invalid tool indices")
        return entries

    errors, retries = indices("commandError"), indices("retryIndices")
    # Host completion only means dispatch completed. A process can still exit nonzero.
    exits = audit.get("exitCodes")
    failed = set()
    if exits is not None:
        if not isinstance(exits, list) or len(exits) != size or any(
                code is not None and type(code) is not int for code in exits):
            raise ValueError("Invalid command exit codes")
        failed = {i for i, code in enumerate(exits) if code not in (None, 0)}
        if errors is not None:
            if any(exits[i] == 0 for i in errors):
                raise ValueError("Conflicting exit evidence")
            errors = sorted(failed.union(errors))
        elif None not in exits:
            errors = sorted(failed)
    if retries and 0 in retries:
        raise ValueError("First action cannot be a retry")
    missing_rg = audit.get("rgFailed") is True
    correct, strict = check_answer(task, raw.get("answer"))
    initial = initial_route(titles, missing_rg and bool(errors) and 0 in errors)
    return {
        "model": MODELS[model], "task": int(task), "trial": int(trial), "arm": arm,
        "runtime": runtime_evidence(audit),
        "errorClass": ("missing_rg" if missing_rg else "nonzero_exit" if failed else
                       "command_error" if errors else "none" if errors == [] else None),
        "correct": correct, "strictJson": strict,
        "originalPass": raw.get("correct") if type(raw.get("correct")) is bool else None,
        "initialRoute": initial, "toolCalls": size, "modelCalls": count(audit.get("calls")),
        "hostTurnMs": count(audit.get("hostTurnMs")),
        "commandErrors": len(errors) if errors is not None else None,
        "rgFailed": audit.get("rgFailed") if type(audit.get("rgFailed")) is bool else None,
        "firstToolError": 0 in errors if size and errors is not None else None,
        "moreToolsAfterError": size - 1 - min(errors) if errors else 0 if errors == [] else None,
        "confirmedRetries": len(retries) if retries is not None else
                            0 if size is not None and size <= 1 else None,
        **counters(model, raw, audit),
    }


def summarize(rows):
    def measure(name):
        values = [row[name] for row in rows if row[name] is not None]
        return {"known": len(values), "median": median(values) if values else None,
                "total": sum(values) if values and len(values) == len(rows) else None}
    routes = [r["initialRoute"] for r in rows]
    return {"turns": len(rows), "correct": sum(r["correct"] is True for r in rows),
            "unscored": sum(r["correct"] is None for r in rows),
            "strictCorrect": sum(r["strictJson"] is True and r["correct"] is True for r in rows),
            "initialRoutes": {k: routes.count(k) for k in sorted(set(routes))},
            **{key: measure(key) for key in MEASURES}}


def report(captures, audit, prompt_hashes=None):
    if audit.get("answers", EXPECTED) != EXPECTED:
        raise ValueError("Unexpected answer manifest")
    lookup = {}
    for entry in audit.get("records", []):
        identity = entry["arm"], entry["key"]
        if identity in lookup or identity[0] not in ARMS or identity[1] not in captures[identity[0]]:
            raise ValueError("Duplicate or unmatched audit row")
        lookup[identity] = entry
    rows = []
    seen = set()
    for arm in ARMS:
        for key, raw in sorted(captures[arm].items()):
            if not KEY.fullmatch(key):
                raise ValueError("Invalid trial key")
            session = raw.get("sessionId")
            if session:
                if session in seen:
                    raise ValueError("Reused session")
                seen.add(session)
            rows.append(turn(arm, key, raw, lookup.get((arm, key), {})))
    if not rows:
        raise ValueError("No turns")
    starts = {a: [count(lookup.get((a, k), {}).get("timestampMs")) for k in captures[a]]
              for a in ARMS}
    order = "unknown"
    if all(v and None not in v for v in starts.values()):
        order = ("on_first" if max(starts["on"]) < min(starts["off"]) else
                 "off_first" if max(starts["off"]) < min(starts["on"]) else "interleaved")
    groups = []
    for model in MODELS.values():
        for task in EXPECTED:
            pair = [r for r in rows if r["model"] == model and r["task"] == int(task)]
            if not pair:
                continue
            sides = {arm: [r for r in pair if r["arm"] == arm] for arm in ARMS}
            issues = ["no_per_turn_environment_or_prompt_attestation"]
            if order != "interleaved":
                issues.append("unbalanced_or_unknown_order")
            if prompt_hashes is None or prompt_hashes.get(task) != PROMPTS[task]:
                issues.append("runner_prompt_not_verified")
            if {r["trial"] for r in sides["off"]} != {r["trial"] for r in sides["on"]}:
                issues.append("unmatched_trials")
            if any(r["rgFailed"] for r in pair):
                issues.append("rg_unavailable")
            if any(r["correct"] is not True or r["strictJson"] is not True for r in pair):
                issues.append("answer_or_format")
            if any(r["meter"] in ("unknown", "conflict") for r in pair):
                issues.append("unverified_counters")
            if any(r["commandErrors"] != 0 for r in pair):
                issues.append("command_error_or_unknown")
            groups.append({"model": model, "task": int(task), "comparisonBlockedBy": issues,
                           "tokenSavingsPct": None, **{a: summarize(v) for a, v in sides.items()}})
    return {"armOrder": order, "referenceRevision": REVISION, "manifest": {
        key: {"input": path, "gitObject": oid, "promptSha256": PROMPTS[key],
              "runnerPromptMatches": None if prompt_hashes is None else
              prompt_hashes.get(key) == PROMPTS[key]} for key, (path, oid) in FIXTURES.items()},
            "groups": groups, "turns": rows}


def analyze(folder, audit_file=None):
    captures = {arm: load(folder / f"B{arm}.json") for arm in ARMS}
    path = audit_file or folder / "bycoda-audit-1216.json"
    audit = load(path) if audit_file or path.exists() else {}
    runner = folder / "bycoda_run.mjs"
    hashes = None
    if runner.is_file():
        # Only fingerprint simple, unescaped literals. Never execute the archive.
        entries = re.findall(r"^[ \t]*([345]): '([^'\\\r\n]+)',?\s*$",
                             runner.read_text(encoding="utf-8-sig"), re.M)
        hashes = unique([(k, hashlib.sha256(text.encode()).hexdigest()) for k, text in entries])
    return report(captures, audit, hashes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--audit", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        data = analyze(args.input, args.audit)
        text = json.dumps(data, indent=2, allow_nan=False) + "\n"
        if args.output:
            with args.output.open("x", encoding="utf8") as f:
                f.write(text)
        else:
            print(text, end="")
    except FileExistsError:
        parser.error("Choose a new output path")
    except (OSError, ValueError, TypeError, KeyError, AttributeError, RecursionError):
        parser.error("Invalid or unreadable capture, audit, manifest or output")


if __name__ == "__main__":
    main()
