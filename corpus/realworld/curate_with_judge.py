#!/usr/bin/env python3
"""2-Family Judge Curation Gate for the Unspine Real-World Benchmark Corpus.

Family 1 (Direct Visual): `corpus/realworld/assets/judge_gemini.json`
  Produced by direct visual inspection of each rendered preview PNG.

Family 2 (Stateless Vision API Cross-Check): `muse-wonder-full-1.0`
  Called BLIND (no trap flag or internal tags leaked!) via
  `bench/research/api_client.py` under `exp_id="REALWORLD-CORPUS-CURATE"`,
  rate-limited to <= 7.5 RPM (min_interval_s=8.2s) with a HARD $0.25 USD cap.

Final Admission Rule:
  - Clean commercial-safe license (CC BY 4.0 / CC0 1.0 / Public Domain)
  - BOTH judges vote ADMIT (realism >= 4 and signal >= 4), OR
    mean_realism >= 4.0 AND mean_signal >= 4.0 with neither judge < 3.5
    on either realism or signal.

Outputs (committed to git):
  - corpus/realworld/manifest.json (admitted suite + rejected audit trail)
  - corpus/realworld/SHA256SUMS    (SHA-256 of every admitted asset file)
"""

from __future__ import annotations

import argparse
import datetime as dt
import io
import json
import re
import sys
from pathlib import Path
from typing import Any

from PIL import Image

REPO_ROOT = Path(__file__).resolve().parents[2]
OUT_ROOT = REPO_ROOT / "corpus" / "realworld"
ASSETS_DIR = OUT_ROOT / "assets"
CANDIDATES_JSON = ASSETS_DIR / "candidates.json"
GEMINI_JSON = ASSETS_DIR / "judge_gemini.json"
META_JSON = ASSETS_DIR / "judge_meta.json"
MANIFEST_JSON = OUT_ROOT / "manifest.json"
SHA256SUMS = OUT_ROOT / "SHA256SUMS"

EXP_ID = "REALWORLD-CORPUS-CURATE"
HARD_CAP_USD = 0.25
ALLOWED_LICENSES = {"CC BY 4.0", "CC0 1.0", "PUBLIC DOMAIN", "CC0"}


def _exp_spent_usd(api_client: Any) -> float:
    total = 0.0
    if api_client.SPEND_LOG.is_file():
        for line in api_client.SPEND_LOG.read_text(encoding="utf-8", errors="ignore").splitlines():
            line = line.strip()
            if not line:
                continue
            try:
                row = json.loads(line)
            except Exception:
                continue
            if row.get("exp_id") == EXP_ID:
                total += float(row.get("cost_usd", 0.0) or 0.0)
    return total


def _encode_preview_jpeg(preview_path: Path, max_dim: int = 1024) -> bytes:
    im = Image.open(preview_path).convert("RGB")
    im.thumbnail((max_dim, max_dim), Image.Resampling.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, format="JPEG", quality=82, optimize=True)
    return buf.getvalue()


def _parse_judge_json(raw: str | None) -> dict[str, Any]:
    if not raw or not isinstance(raw, str):
        raise ValueError(f"Judge returned empty/non-string content: {raw!r}")
    m = re.search(r"\{.*\}", raw, re.S)
    if not m:
        raise ValueError(f"Judge returned non-JSON: {raw[:200]}")
    obj = json.loads(m.group(0))
    realism = float(obj["user_realism"])
    signal = float(obj["eval_signal"])
    verdict = str(obj.get("verdict", "")).upper().strip()
    if verdict not in ("ADMIT", "REJECT"):
        verdict = "ADMIT" if (realism >= 4.0 and signal >= 4.0) else "REJECT"
    return {
        "user_realism": round(realism, 2),
        "eval_signal": round(signal, 2),
        "difficulty_tags": list(obj.get("difficulty_tags") or [])[:8],
        "verdict": verdict,
        "rationale": str(obj.get("rationale", ""))[:320],
    }


def run_meta_judge(model_short: str, limit: int | None = None) -> int:
    sys.path.insert(0, str(REPO_ROOT / "bench" / "research"))
    import api_client  # type: ignore

    data = json.loads(CANDIDATES_JSON.read_text(encoding="utf-8"))
    candidates = data["candidates"]

    cached: dict[str, Any] = {}
    if META_JSON.is_file():
        cached = json.loads(META_JSON.read_text(encoding="utf-8"))

    calls_made = 0
    for idx, c in enumerate(candidates, 1):
        cid = c["id"]
        if cid in cached:
            print(f"  [SKIP] {idx:2d}/{len(candidates)} {cid} (cached)")
            continue
        if limit is not None and calls_made >= limit:
            break

        spent = _exp_spent_usd(api_client)
        if spent + 0.015 > HARD_CAP_USD:
            print(f"  [STOP] Budget cap reached for {EXP_ID}: ${spent:.4f} / ${HARD_CAP_USD:.2f}")
            return 1

        preview_path = ASSETS_DIR / c["preview_png"]
        jpeg_bytes = _encode_preview_jpeg(preview_path, max_dim=900)
        img_url = api_client.encode_image_data_url(jpeg_bytes, "image/jpeg")

        # Blind prompt: NO trap label, NO title, NO internal tags leaked!
        prompt = (
            "You are curating a benchmark suite for a PDF/image-to-EPUB 3 ebook converter "
            "(used by real readers sending books, essays, reports, papers, scanned pages, "
            "smartphone book photos, web article screenshots, and study slides to Kindle/Apple Books/Ridi/Kobo).\n"
            f"Candidate preview sheet: modality={c['modality']}, pages={c['expected_pages']}, lang={c['lang']}.\n"
            "Score STRICTLY from what you actually see in the rendered image:\n"
            "- user_realism (1-5): Would real users genuinely convert this document/image to an EPUB ebook? "
            "(1 = never, e.g. abstract art, receipt, blank/corrupted noise; 3 = marginal; 4-5 = realistic ebook source)\n"
            "- eval_signal (1-5): Does it test meaningful, non-trivial EPUB conversion capabilities "
            "(prose flow, chapters, footnotes, tables/spans, math/code, CJK/tategaki/ruby, aged scan, 2-up spread, "
            "phone-photo perspective/EXIF rotation, screenshots/slides)? "
            "(1 = zero readable text/useless; 4-5 = strong distinct eval signal)\n"
            '- verdict: "ADMIT" only if user_realism >= 4 AND eval_signal >= 4, else "REJECT".\n'
            'Return STRICT JSON ONLY:\n'
            '{"user_realism": <int 1-5>, "eval_signal": <int 1-5>, "difficulty_tags": ["..."], "verdict": "ADMIT"|"REJECT", "rationale": "<1-2 concise sentences>"}'
        )

        resp = api_client.chat_completion(
            exp_id=EXP_ID,
            model=model_short,
            messages=[
                {
                    "role": "user",
                    "content": [
                        {"type": "text", "text": prompt},
                        {"type": "image_url", "image_url": {"url": img_url, "detail": "low"}},
                    ],
                }
            ],
            reasoning_effort="low",
            max_tokens=1536,
            temperature=0.0,
            min_interval_s=8.2 if calls_made > 0 else 0.0,
        )
        calls_made += 1
        content = resp.get("content") or ""
        try:
            parsed = _parse_judge_json(content)
        except Exception as e:
            print(f"  [WARN] {cid} parse failed ({e}); skipping to avoid blind guess")
            continue
        parsed["cost_usd"] = round(float(resp.get("cost_usd", 0.0) or 0.0), 6)
        parsed["prompt_tokens"] = int(resp.get("prompt_tokens", 0) or 0)
        parsed["completion_tokens"] = int(resp.get("completion_tokens", 0) or 0)
        parsed["model"] = model_short
        cached[cid] = parsed
        META_JSON.write_text(json.dumps(cached, ensure_ascii=False, indent=2), encoding="utf-8")
        new_spent = _exp_spent_usd(api_client)
        print(
            f"  [META] {idx:2d}/{len(candidates)} {cid:28s} | "
            f"R={parsed['user_realism']} S={parsed['eval_signal']} -> {parsed['verdict']:6s} | "
            f"cost=${parsed['cost_usd']:.4f} (total ${new_spent:.4f})"
        )
    return 0


def _decide(g: dict[str, Any], m: dict[str, Any], license_name: str) -> tuple[bool, str]:
    if license_name.upper().strip() not in ALLOWED_LICENSES:
        return False, f"license_not_allowed:{license_name}"
    gr, gs = float(g["user_realism"]), float(g["eval_signal"])
    mr, ms = float(m["user_realism"]), float(m["eval_signal"])
    mean_r = (gr + mr) / 2.0
    mean_s = (gs + ms) / 2.0
    both_admit = (g["verdict"] == "ADMIT" and m["verdict"] == "ADMIT")
    consensus_score = (mean_r >= 4.0 and mean_s >= 4.0 and min(gr, gs, mr, ms) >= 3.5)
    if both_admit:
        return True, "both_judges_admit"
    if consensus_score:
        return True, "mean_ge_4_no_lt_3.5"
    return False, f"judge_reject (G:{gr}/{gs} {g['verdict']}, M:{mr}/{ms} {m['verdict']})"


def _exp_spent_usd_from_log() -> float:
    log_path = REPO_ROOT / "bench" / "spend.jsonl"
    if not log_path.is_file():
        return 0.0
    total = 0.0
    for line in log_path.read_text(encoding="utf-8", errors="ignore").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            row = json.loads(line)
        except Exception:
            continue
        if row.get("exp_id") == EXP_ID:
            total += float(row.get("cost_usd", 0.0) or 0.0)
    return total


def merge_manifest() -> int:
    cands = json.loads(CANDIDATES_JSON.read_text(encoding="utf-8"))["candidates"]
    g_map = json.loads(GEMINI_JSON.read_text(encoding="utf-8"))
    m_map = json.loads(META_JSON.read_text(encoding="utf-8"))

    admitted: list[dict[str, Any]] = []
    rejected: list[dict[str, Any]] = []
    checksum_lines: list[str] = []

    for c in cands:
        cid = c["id"]
        if cid not in g_map:
            raise RuntimeError(f"Missing Family 1 (Gemini) judge score for {cid}")
        g = g_map[cid]
        if cid not in m_map:
            # Budget cap stopped Family 2 before this candidate; never admit without both families.
            m = {
                "user_realism": None,
                "eval_signal": None,
                "difficulty_tags": [],
                "verdict": "SKIPPED_BUDGET_CAP",
                "rationale": f"Skipped because {EXP_ID} reached hard cap (${HARD_CAP_USD:.2f}).",
            }
            keep, reason = False, f"budget_cap_skipped (G:{g['user_realism']}/{g['eval_signal']} {g['verdict']})"
            agreement = "SKIPPED"
            mean_r = float(g["user_realism"])
            mean_s = float(g["eval_signal"])
        else:
            m = m_map[cid]
            keep, reason = _decide(g, m, c["license"])
            agreement = "AGREE" if g["verdict"] == m["verdict"] else "SPLIT"
            mean_r = round((float(g["user_realism"]) + float(m["user_realism"])) / 2.0, 2)
            mean_s = round((float(g["eval_signal"]) + float(m["eval_signal"])) / 2.0, 2)
        entry = {
            k: v
            for k, v in c.items()
            if k not in ("preview_png",)
        }
        entry["status"] = "ADMIT" if keep else "REJECT"
        entry["admission_reason"] = reason
        entry["judge"] = {
            "gemini": g,
            "meta": m,
            "agreement": agreement,
            "mean_realism": mean_r,
            "mean_signal": mean_s,
        }
        if keep:
            admitted.append(entry)
            for rel, digest in sorted((c.get("sha256") or {}).items()):
                checksum_lines.append(f"{digest}  assets/{rel}")
        else:
            rejected.append(entry)

    meta_total_cost = round(_exp_spent_usd_from_log(), 6)
    pdf_count = sum(1 for x in admitted if x["modality"] == "pdf")
    img_count = sum(1 for x in admitted if x["modality"] in ("image", "multi_image"))
    langs: dict[str, int] = {}
    cats: dict[str, int] = {}
    lics: dict[str, int] = {}
    for x in admitted:
        langs[x["lang"]] = langs.get(x["lang"], 0) + 1
        cats[x["category"]] = cats.get(x["category"], 0) + 1
        lics[x["license"]] = lics.get(x["license"], 0) + 1

    manifest = {
        "corpus": "unspine-realworld-v1",
        "schema_version": 1,
        "curated_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "curation_gate": {
            "family_1": "direct_visual_judge",
            "family_2": "muse-wonder-full-1.0 (reasoning_effort=low, blind)",
            "exp_id": EXP_ID,
            "meta_api_spend_usd": meta_total_cost,
            "hard_cap_usd": HARD_CAP_USD,
            "rule": "Commercial-safe license AND (both ADMIT OR mean>=4.0 with neither<3.5)",
        },
        "summary": {
            "candidates_evaluated": len(cands),
            "admitted_total": len(admitted),
            "rejected_total": len(rejected),
            "admitted_pdf": pdf_count,
            "admitted_image_sets": img_count,
            "admitted_by_lang": dict(sorted(langs.items())),
            "admitted_by_category": dict(sorted(cats.items())),
            "admitted_by_license": dict(sorted(lics.items())),
            "judge_agreement_count": sum(1 for x in (admitted + rejected) if x["judge"]["agreement"] == "AGREE"),
            "judge_evaluated_both_count": sum(1 for x in (admitted + rejected) if x["judge"]["agreement"] in ("AGREE", "SPLIT")),
            "judge_budget_skipped_count": sum(1 for x in (admitted + rejected) if x["judge"]["agreement"] == "SKIPPED"),
            "trap_controls_rejected": sum(1 for x in rejected if x.get("is_trap_control")),
            "trap_controls_total": sum(1 for x in cands if x.get("is_trap_control")),
        },
        "items": admitted,
        "rejected_items": rejected,
    }
    MANIFEST_JSON.write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")
    SHA256SUMS.write_text("\n".join(sorted(checksum_lines)) + "\n", encoding="utf-8")
    print(json.dumps(manifest["summary"], ensure_ascii=False, indent=2))
    print(f"Wrote {MANIFEST_JSON} and {SHA256SUMS}")
    return 0


def verify_checksums() -> int:
    import hashlib
    if not SHA256SUMS.is_file():
        print("Missing SHA256SUMS", file=sys.stderr)
        return 1
    bad = 0
    total = 0
    for line in SHA256SUMS.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        expected, rel = line.split("  ", 1)
        p = OUT_ROOT / rel
        total += 1
        if not p.is_file():
            print(f"MISSING: {rel}", file=sys.stderr)
            bad += 1
            continue
        h = hashlib.sha256(p.read_bytes()).hexdigest()
        if h != expected:
            print(f"MISMATCH: {rel}", file=sys.stderr)
            bad += 1
    print(f"Verified {total - bad}/{total} admitted assets OK")
    return 0 if bad == 0 else 1


def main() -> int:
    ap = argparse.ArgumentParser(description="2-Family Judge Curation Gate")
    ap.add_argument("--run-meta", action="store_true")
    ap.add_argument("--model", type=str, default="muse-wonder-full-1.0")
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--merge-manifest", action="store_true")
    ap.add_argument("--verify-checksums", action="store_true")
    args = ap.parse_args()

    rc = 0
    if args.run_meta:
        rc = run_meta_judge(args.model, limit=args.limit)
        if rc != 0:
            return rc
    if args.merge_manifest:
        rc = merge_manifest()
        if rc != 0:
            return rc
    if args.verify_checksums:
        rc = verify_checksums()
    if not (args.run_meta or args.merge_manifest or args.verify_checksums):
        ap.print_help()
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
