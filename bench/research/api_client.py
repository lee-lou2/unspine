#!/usr/bin/env python3
"""Hard-capped, file-locked API client for Mission 2 research experiments.

Enforces:
- Cumulative budget cap: $25.00 USD hard stop
- Daily (UTC) budget cap: $12.00 USD hard stop (supervisor approved advice-33; cumulative $25.00 unchanged)
- Strict model prefix pinning (matches configured UNSPINE_VISION_MODEL prefix from env)
- Atomic file-locked spend logging to bench/spend.jsonl
- Never logs or prints API keys or internal endpoint URLs
"""

from __future__ import annotations

import base64
import datetime as dt
import fcntl
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
SPEND_LOG = REPO_ROOT / "bench" / "spend.jsonl"
SPEND_LOCK = REPO_ROOT / "bench" / ".spend.lock"

TOTAL_HARD_CAP_USD = 25.00
DAILY_HARD_CAP_USD = 12.00

# Conservative USD per 1M tokens (input, output) when provider doesn't return explicit cost
MODEL_RATES_PER_1M: dict[str, tuple[float, float]] = {
    "muse-ember-1.0": (0.15, 0.60),
    "muse-ember-1.1": (0.15, 0.60),
    "muse-spark-1.1": (0.30, 1.20),
    "muse-spark-1.2": (0.30, 1.20),
    "muse-spark-1.3": (0.35, 1.40),
    "muse-wonder-1.0": (1.50, 6.00),
    "muse-wonder-full-1.0": (3.00, 12.00),
    "d1.3-ultra": (0.10, 0.00),
}


class BudgetExceededError(RuntimeError):
    pass


def _load_dotenv() -> dict[str, str]:
    env = dict(os.environ)
    dotenv = REPO_ROOT / ".env"
    if dotenv.is_file():
        for raw in dotenv.read_text(encoding="utf-8", errors="ignore").splitlines():
            line = raw.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            k = k.strip()
            v = v.strip().strip('"').strip("'")
            env.setdefault(k, v)
    return env


def _utc_today() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d")


def _utc_now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def read_spend_totals() -> tuple[float, float, int]:
    """Return (total_usd, today_utc_usd, call_count)."""
    if not SPEND_LOG.is_file():
        return 0.0, 0.0, 0
    today = _utc_today()
    total = 0.0
    daily = 0.0
    calls = 0
    for line in SPEND_LOG.read_text(encoding="utf-8", errors="ignore").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            row = json.loads(line)
        except Exception:
            continue
        c = float(row.get("cost_usd", 0.0) or 0.0)
        total += c
        if str(row.get("ts_utc", "")).startswith(today):
            daily += c
        calls += 1
    return total, daily, calls


def estimate_cost_usd(model: str, prompt_tokens: int, completion_tokens: int) -> float:
    base = model.split("/", 1)[-1].removesuffix("-contributor")
    in_rate, out_rate = MODEL_RATES_PER_1M.get(base, (1.50, 6.00))
    return (prompt_tokens / 1_000_000.0) * in_rate + (completion_tokens / 1_000_000.0) * out_rate


def _record_spend(entry: dict[str, Any]) -> None:
    SPEND_LOG.parent.mkdir(parents=True, exist_ok=True)
    with open(SPEND_LOCK, "a+", encoding="utf-8") as lf:
        fcntl.flock(lf.fileno(), fcntl.LOCK_EX)
        try:
            with open(SPEND_LOG, "a", encoding="utf-8") as f:
                f.write(json.dumps(entry, ensure_ascii=False) + "\n")
                f.flush()
        finally:
            fcntl.flock(lf.fileno(), fcntl.LOCK_UN)


def _check_budget_locked(reserve_usd: float = 0.02) -> tuple[float, float]:
    SPEND_LOG.parent.mkdir(parents=True, exist_ok=True)
    with open(SPEND_LOCK, "a+", encoding="utf-8") as lf:
        fcntl.flock(lf.fileno(), fcntl.LOCK_SH)
        try:
            total, daily, _ = read_spend_totals()
        finally:
            fcntl.flock(lf.fileno(), fcntl.LOCK_UN)
    if total + reserve_usd > TOTAL_HARD_CAP_USD:
        raise BudgetExceededError(
            f"Total experiment cap reached: ${total:.4f} / ${TOTAL_HARD_CAP_USD:.2f}"
        )
    if daily + reserve_usd > DAILY_HARD_CAP_USD:
        raise BudgetExceededError(
            f"Daily UTC experiment cap reached: ${daily:.4f} / ${DAILY_HARD_CAP_USD:.2f}"
        )
    return total, daily


def resolve_vision_model(short_or_full: str, env: dict[str, str] | None = None) -> str:
    env = env or _load_dotenv()
    configured = env.get("UNSPINE_VISION_MODEL", "").strip()
    if not configured:
        raise RuntimeError("Missing required UNSPINE_VISION_MODEL environment variable")
    allowed_prefix = configured.split("/", 1)[0] + "/" if "/" in configured else ""
    if "/" in short_or_full:
        if allowed_prefix and not short_or_full.startswith(allowed_prefix):
            raise ValueError(
                f"Refusing model '{short_or_full}': must stay on configured prefix '{allowed_prefix}'"
            )
        return short_or_full
    return f"{allowed_prefix}{short_or_full}" if allowed_prefix else short_or_full


def encode_image_data_url(image_bytes: bytes, mime: str = "image/jpeg") -> str:
    b64 = base64.b64encode(image_bytes).decode("ascii")
    return f"data:{mime};base64,{b64}"


def chat_completion(
    *,
    exp_id: str,
    model: str,
    messages: list[dict[str, Any]],
    reasoning_effort: str | None = "low",
    max_tokens: int = 6144,
    temperature: float | None = 0.0,
    response_format: dict[str, Any] | None = None,
    timeout_s: int = 180,
    min_interval_s: float = 0.0,
    max_retries: int = 3,
) -> dict[str, Any]:
    """Call OpenAI-compatible vision chat completion with hard budget cap and spend logging."""
    env = _load_dotenv()
    base_url = env.get("UNSPINE_VISION_API_BASE", "").rstrip("/")
    api_key = env.get("UNSPINE_VISION_API_KEY", "")
    if not base_url or not api_key:
        raise RuntimeError("Missing UNSPINE_VISION_API_BASE or UNSPINE_VISION_API_KEY")

    full_model = resolve_vision_model(model, env)
    _check_budget_locked(reserve_usd=0.02)

    payload: dict[str, Any] = {
        "model": full_model,
        "messages": messages,
        "max_tokens": max_tokens,
    }
    if reasoning_effort:
        payload["reasoning_effort"] = reasoning_effort
    if temperature is not None:
        payload["temperature"] = temperature
    if response_format is not None:
        payload["response_format"] = response_format

    body = json.dumps(payload).encode("utf-8")
    url = f"{base_url}/chat/completions"

    if min_interval_s > 0:
        time.sleep(min_interval_s)

    last_err: str | None = None
    for attempt in range(max_retries + 1):
        t0 = time.monotonic()
        req = urllib.request.Request(
            url,
            data=body,
            headers={
                "Authorization": f"Bearer {api_key}",
                "Content-Type": "application/json",
                "User-Agent": "unspine-research/1.0",
            },
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=timeout_s) as resp:
                raw = resp.read().decode("utf-8")
            latency_ms = int((time.monotonic() - t0) * 1000)
            data = json.loads(raw)
            usage = data.get("usage") or {}
            pt = int(usage.get("prompt_tokens") or 0)
            ct = int(usage.get("completion_tokens") or 0)
            cached = int((usage.get("prompt_tokens_details") or {}).get("cached_tokens") or 0)
            reasoning = int(
                (usage.get("completion_tokens_details") or {}).get("reasoning_tokens") or 0
            )
            explicit_cost = usage.get("cost")
            cost_usd = (
                float(explicit_cost)
                if explicit_cost is not None
                else estimate_cost_usd(full_model, pt, ct)
            )
            _record_spend(
                {
                    "ts_utc": _utc_now_iso(),
                    "exp_id": exp_id,
                    "provider": "vision_proxy",
                    "model": full_model.split("/", 1)[-1],
                    "reasoning_effort": reasoning_effort,
                    "prompt_tokens": pt,
                    "completion_tokens": ct,
                    "cached_tokens": cached,
                    "reasoning_tokens": reasoning,
                    "cost_usd": round(cost_usd, 6),
                    "latency_ms": latency_ms,
                    "status": 200,
                }
            )
            return {
                "data": data,
                "content": (data.get("choices") or [{}])[0].get("message", {}).get("content", ""),
                "finish_reason": (data.get("choices") or [{}])[0].get("finish_reason"),
                "prompt_tokens": pt,
                "completion_tokens": ct,
                "reasoning_tokens": reasoning,
                "cost_usd": cost_usd,
                "latency_ms": latency_ms,
            }
        except urllib.error.HTTPError as e:
            latency_ms = int((time.monotonic() - t0) * 1000)
            code = e.code
            err_body = ""
            try:
                err_body = e.read().decode("utf-8", errors="ignore")[:240]
            except Exception:
                pass
            last_err = f"HTTP {code}: {err_body}"
            _record_spend(
                {
                    "ts_utc": _utc_now_iso(),
                    "exp_id": exp_id,
                    "provider": "vision_proxy",
                    "model": full_model.split("/", 1)[-1],
                    "reasoning_effort": reasoning_effort,
                    "prompt_tokens": 0,
                    "completion_tokens": 0,
                    "cost_usd": 0.0,
                    "latency_ms": latency_ms,
                    "status": code,
                    "error": last_err[:120],
                }
            )
            if code in (429, 500, 502, 503, 504) and attempt < max_retries:
                backoff = [15, 30, 60][min(attempt, 2)]
                time.sleep(backoff)
                continue
            raise RuntimeError(last_err) from None
        except Exception as e:
            latency_ms = int((time.monotonic() - t0) * 1000)
            last_err = f"{type(e).__name__}: {str(e)[:160]}"
            _record_spend(
                {
                    "ts_utc": _utc_now_iso(),
                    "exp_id": exp_id,
                    "provider": "vision_proxy",
                    "model": full_model.split("/", 1)[-1],
                    "reasoning_effort": reasoning_effort,
                    "prompt_tokens": 0,
                    "completion_tokens": 0,
                    "cost_usd": 0.0,
                    "latency_ms": latency_ms,
                    "status": 0,
                    "error": last_err[:120],
                }
            )
            if attempt < max_retries:
                time.sleep(10 * (attempt + 1))
                continue
            raise RuntimeError(last_err) from None
    raise RuntimeError(last_err or "Unknown API error")


def log_cli_spend(
    *,
    exp_id: str,
    model: str,
    cost_usd: float,
    prompt_tokens: int = 0,
    completion_tokens: int = 0,
    latency_ms: int = 0,
    note: str = "",
) -> None:
    """Record spend produced by an `unspine convert` CLI invocation into bench/spend.jsonl."""
    _record_spend(
        {
            "ts_utc": _utc_now_iso(),
            "exp_id": exp_id,
            "provider": "unspine_cli",
            "model": model.split("/", 1)[-1],
            "prompt_tokens": prompt_tokens,
            "completion_tokens": completion_tokens,
            "cost_usd": round(float(cost_usd), 6),
            "latency_ms": latency_ms,
            "status": 200,
            "note": note[:120],
        }
    )


def print_summary() -> None:
    total, daily, calls = read_spend_totals()
    by_exp: dict[str, float] = {}
    by_model: dict[str, float] = {}
    if SPEND_LOG.is_file():
        for line in SPEND_LOG.read_text(encoding="utf-8", errors="ignore").splitlines():
            if not line.strip():
                continue
            try:
                r = json.loads(line)
            except Exception:
                continue
            c = float(r.get("cost_usd", 0.0) or 0.0)
            by_exp[r.get("exp_id", "?")] = by_exp.get(r.get("exp_id", "?"), 0.0) + c
            by_model[r.get("model", "?")] = by_model.get(r.get("model", "?"), 0.0) + c
    print(f"Total Spend : ${total:.4f} / ${TOTAL_HARD_CAP_USD:.2f} (remaining ${TOTAL_HARD_CAP_USD - total:.4f})")
    print(f"Today (UTC) : ${daily:.4f} / ${DAILY_HARD_CAP_USD:.2f} (remaining ${DAILY_HARD_CAP_USD - daily:.4f})")
    print(f"Total Calls : {calls}")
    if by_exp:
        print("By Experiment:")
        for k, v in sorted(by_exp.items()):
            print(f"  {k}: ${v:.4f}")
    if by_model:
        print("By Model:")
        for k, v in sorted(by_model.items()):
            print(f"  {k}: ${v:.4f}")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "summary":
        print_summary()
    else:
        print("Usage: python3 bench/research/api_client.py summary")
