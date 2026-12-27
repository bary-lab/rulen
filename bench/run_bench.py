#!/usr/bin/env python3
"""Reproducible local benchmark suite comparing rulen vs Graphviz (dot) vs Mermaid-CLI (mmdc)."""

import json
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RULEN = ROOT / "target/release-lite/rulen"
DOT = Path(shutil.which("dot") or "/opt/homebrew/bin/dot")
MMDC_DIR = Path(os.environ.get("MMDC_DIR", str(ROOT / "bench/mmdc-bench")))
MMDC = Path(shutil.which("mmdc") or str(MMDC_DIR / "node_modules/.bin/mmdc"))

OUT_DIR = ROOT / "renders/bench"
OUT_DIR.mkdir(parents=True, exist_ok=True)


def run_timed(cmd):
    t0 = time.perf_counter()
    res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True)
    dt_ms = (time.perf_counter() - t0) * 1000.0
    return dt_ms, res.stdout.decode("utf-8", "ignore")


def dir_size_bytes(path: Path) -> int:
    if not path.exists():
        return 0
    if path.is_file():
        return path.stat().st_size
    total = 0
    for root, _, files in os.walk(path):
        for f in files:
            fp = Path(root) / f
            if fp.is_file() and not fp.is_symlink():
                total += fp.stat().st_size
    return total


def main():
    results = {}

    # 1. Footprint measurements
    rulen_bytes = RULEN.stat().st_size
    dot_bin_bytes = DOT.resolve().stat().st_size
    gv_cellar = Path("/opt/homebrew/Cellar/graphviz")
    gv_cellar_bytes = dir_size_bytes(gv_cellar)
    mmdc_modules_bytes = dir_size_bytes(MMDC_DIR / "node_modules")
    puppeteer_cache = Path.home() / ".cache/puppeteer"
    puppeteer_bytes = dir_size_bytes(puppeteer_cache)

    results["footprint"] = {
        "rulen_binary_bytes": rulen_bytes,
        "dot_binary_bytes": dot_bin_bytes,
        "graphviz_cellar_bytes": gv_cellar_bytes,
        "mmdc_node_modules_bytes": mmdc_modules_bytes,
        "puppeteer_chrome_cache_bytes": puppeteer_bytes,
        "mmdc_total_bytes": mmdc_modules_bytes + puppeteer_bytes,
    }

    rulen_in = str(ROOT / "examples/01_cloud_microservices.rulen")
    dot_in = str(ROOT / "bench/microservices.dot")
    mmd_in = str(ROOT / "bench/microservices.mmd")

    # 2. Generate visual comparison PNGs
    run_timed([str(RULEN), "render", rulen_in, "--autofix", "--theme", "linear-dark", "--scale", "2.0", "-o", str(OUT_DIR / "rulen_dark.png")])
    run_timed([str(RULEN), "render", rulen_in, "--autofix", "--theme", "stripe-light", "--scale", "2.0", "-o", str(OUT_DIR / "rulen_light.png")])
    run_timed([str(DOT), "-Tpng", "-Gdpi=180", dot_in, "-o", str(OUT_DIR / "graphviz_dot.png")])

    mmdc_ok = False
    try:
        run_timed([str(MMDC), "-i", mmd_in, "-o", str(OUT_DIR / "mermaid_cli.png"), "-s", "2", "-b", "white"])
        mmdc_ok = True
    except Exception as e:
        print("mmdc png failed:", e)

    # 3. Single-shot cold CLI spawns (median of 5)
    rulen_svg_cold = [run_timed([str(RULEN), "render", rulen_in, "-o", str(OUT_DIR / "tmp_rulen.svg")])[0] for _ in range(5)]
    rulen_png1_cold = [run_timed([str(RULEN), "render", rulen_in, "--scale", "1.0", "-o", str(OUT_DIR / "tmp_rulen.png")])[0] for _ in range(5)]
    dot_svg_cold = [run_timed([str(DOT), "-Tsvg", dot_in, "-o", str(OUT_DIR / "tmp_dot.svg")])[0] for _ in range(5)]
    dot_png_cold = [run_timed([str(DOT), "-Tpng", dot_in, "-o", str(OUT_DIR / "tmp_dot.png")])[0] for _ in range(5)]

    mmdc_svg_cold = []
    mmdc_png_cold = []
    if mmdc_ok:
        for _ in range(3):
            mmdc_svg_cold.append(run_timed([str(MMDC), "-i", mmd_in, "-o", str(OUT_DIR / "tmp_mmd.svg")])[0])
            mmdc_png_cold.append(run_timed([str(MMDC), "-i", mmd_in, "-o", str(OUT_DIR / "tmp_mmd.png")])[0])

    # 4. Batch 100 diagrams!
    # 4a. rulen native batch 100 SVG (all 6 real-world diagrams cycling 100x)
    t_rulen_batch100_svg, out_batch_svg = run_timed([str(RULEN), "bench", str(ROOT / "examples"), "--iterations", "100", "--format", "svg"])
    # 4b. rulen 100 CLI process spawns (SVG)
    t0 = time.perf_counter()
    for _ in range(100):
        subprocess.run([str(RULEN), "render", rulen_in, "-o", str(OUT_DIR / "tmp_rulen.svg")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    rulen_100_cli_svg_ms = (time.perf_counter() - t0) * 1000.0

    # 4c. Graphviz dot 100 CLI spawns (SVG & PNG)
    t0 = time.perf_counter()
    for _ in range(100):
        subprocess.run([str(DOT), "-Tsvg", dot_in, "-o", str(OUT_DIR / "tmp_dot.svg")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    dot_100_svg_ms = (time.perf_counter() - t0) * 1000.0

    t0 = time.perf_counter()
    for _ in range(100):
        subprocess.run([str(DOT), "-Tpng", dot_in, "-o", str(OUT_DIR / "tmp_dot.png")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    dot_100_png_ms = (time.perf_counter() - t0) * 1000.0

    # 4d. Mermaid-CLI 5 real runs -> exact 5-run time & 100x projection
    mmdc_5_svg_ms = None
    if mmdc_ok:
        t0 = time.perf_counter()
        for _ in range(5):
            subprocess.run([str(MMDC), "-i", mmd_in, "-o", str(OUT_DIR / "tmp_mmd.svg")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        mmdc_5_svg_ms = (time.perf_counter() - t0) * 1000.0

    # 5. Layout quality eval across all 6 flagship diagrams
    evals = {}
    for f in sorted((ROOT / "examples").glob("*.rulen")):
        _, jout = run_timed([str(RULEN), "eval", str(f), "--autofix", "--json"])
        evals[f.stem] = json.loads(jout)

    results["timing_ms"] = {
        "rulen_cold_svg_median": round(statistics.median(rulen_svg_cold), 2),
        "rulen_cold_png1x_median": round(statistics.median(rulen_png1_cold), 2),
        "dot_cold_svg_median": round(statistics.median(dot_svg_cold), 2),
        "dot_cold_png_median": round(statistics.median(dot_png_cold), 2),
        "mmdc_cold_svg_median": round(statistics.median(mmdc_svg_cold), 2) if mmdc_svg_cold else None,
        "mmdc_cold_png_median": round(statistics.median(mmdc_png_cold), 2) if mmdc_png_cold else None,
        "rulen_batch100_inproc_svg": round(t_rulen_batch100_svg, 2),
        "rulen_batch100_inproc_log": out_batch_svg.strip(),
        "rulen_100_cli_spawns_svg": round(rulen_100_cli_svg_ms, 2),
        "dot_100_cli_spawns_svg": round(dot_100_svg_ms, 2),
        "dot_100_cli_spawns_png": round(dot_100_png_ms, 2),
        "mmdc_5_cli_spawns_svg": round(mmdc_5_svg_ms, 2) if mmdc_5_svg_ms else None,
        "mmdc_100_projected_svg": round(mmdc_5_svg_ms * 20.0, 2) if mmdc_5_svg_ms else None,
    }
    results["evals"] = evals

    # Clean temp files
    for tmp in OUT_DIR.glob("tmp_*"):
        tmp.unlink(missing_ok=True)

    out_json = OUT_DIR / "benchmark_results.json"
    out_json.write_text(json.dumps(results, indent=2))
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
