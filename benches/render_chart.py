#!/usr/bin/env python3
"""Render the S12 benchmark chart as a self-contained white-background SVG.

The chart reads the recorded Criterion mean measurements from
``benches/data/s12_measurements.json`` and writes
``benches/charts/throughput.svg``. Only the Python standard library is used,
so regenerating the chart never needs network access or extra packages:

    python -X utf8 benches/render_chart.py

The two throughput curves (before and after optimization) are smooth monotone
cubic curves (Fritsch-Carlson / PCHIP tangents converted to cubic Bezier
segments), so they pass through every measured point without overshooting
between points. Vertical bars at each point show the min-max range of the
per-round throughput across the alternating measurement rounds, and the curves
pass through the median of those rounds.
"""

from __future__ import annotations

import json
import math
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
DATA_PATH = HERE / "data" / "s12_measurements.json"
OUT_PATH = HERE / "charts" / "throughput.svg"

WIDTH = 960
HEIGHT = 580

# Palette: white canvas, slate text, gray baseline, blue optimization, green
# target line. The canvas is explicitly white so the chart looks the same in
# GitHub light and dark themes.
BG = "#ffffff"
BORDER = "#e2e8f0"
GRID = "#e8edf4"
AXIS = "#cbd5e1"
TEXT = "#0f172a"
MUTED = "#64748b"
FAINT = "#94a3b8"
BEFORE = "#94a3b8"
AFTER = "#2563eb"
AFTER_DARK = "#1d4ed8"
TARGET = "#16a34a"
TARGET_DARK = "#15803d"
CARD_BG = "#f8fafc"
CARD_BORDER = "#e2e8f0"
BADGE_BG = "#dcfce7"
BADGE_TEXT = "#15803d"
FONT = (
    "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, "
    "Helvetica, Arial, sans-serif"
)


def rate(words: float, seconds: float) -> float:
    """Throughput in words per second."""
    return words / seconds


def rate_range(words: int, rounds_ms: list[float]) -> tuple[float, float]:
    """Min and max throughput in words per second across measurement rounds."""
    rates = [rate(words, ms / 1000.0) for ms in rounds_ms]
    return min(rates), max(rates)


def fmt_rate(words: float, seconds: float) -> str:
    """Compact throughput label such as ``864k`` or ``1.15M`` words/sec."""
    value = rate(words, seconds)
    if value >= 1_000_000:
        return f"{value / 1_000_000:.2f}M"
    return f"{value / 1_000:.0f}k"


def fmt_ms(seconds: float) -> str:
    """Milliseconds with two decimals."""
    return f"{seconds * 1000:.2f}"


def fmt_axis(value: float) -> str:
    """Y-axis tick label: 0, 250k, 1.0M, 1.25M."""
    if value == 0:
        return "0"
    if value >= 1_000_000:
        millions = value / 1_000_000
        return f"{millions:.0f}M" if abs(millions - round(millions)) < 1e-9 else f"{millions:.2f}M"
    return f"{value / 1_000:.0f}k"


def fmt_plain_pct(delta: float) -> str:
    return f"{delta:+.0f}%".replace("-", "\u2212")


def esc(value: str) -> str:
    return escape(value)


def pchip_slopes(xs: list[float], ys: list[float]) -> list[float]:
    """Shape-preserving cubic slopes (Fritsch-Carlson / SciPy PCHIP)."""
    n = len(xs)
    if n < 2:
        return [0.0] * n
    if n == 2:
        slope = (ys[1] - ys[0]) / (xs[1] - xs[0])
        return [slope, slope]
    h = [xs[i + 1] - xs[i] for i in range(n - 1)]
    delta = [(ys[i + 1] - ys[i]) / h[i] for i in range(n - 1)]
    slopes = [0.0] * n
    for i in range(1, n - 1):
        if delta[i - 1] * delta[i] > 0:
            w1 = 2 * h[i] + h[i - 1]
            w2 = h[i] + 2 * h[i - 1]
            slopes[i] = (w1 + w2) / (w1 / delta[i - 1] + w2 / delta[i])

    def endpoint(h0: float, h1: float, d0: float, d1: float) -> float:
        m = ((2 * h0 + h1) * d0 - h0 * d1) / (h0 + h1)
        if m * d0 <= 0:
            return 0.0
        if d0 * d1 <= 0 and abs(m) > 3 * abs(d0):
            return 3 * d0
        return m

    slopes[0] = endpoint(h[0], h[1], delta[0], delta[1])
    slopes[-1] = endpoint(h[-1], h[-2], delta[-1], delta[-2])
    return slopes


def smooth_path(points: list[tuple[float, float]]) -> str:
    """Cubic Bezier path through points using shape-preserving tangents."""
    xs = [p[0] for p in points]
    ys = [p[1] for p in points]
    slopes = pchip_slopes(xs, ys)
    parts = [f"M {xs[0]:.2f} {ys[0]:.2f}"]
    for i in range(len(points) - 1):
        h = xs[i + 1] - xs[i]
        c1x = xs[i] + h / 3
        c1y = ys[i] + slopes[i] * h / 3
        c2x = xs[i + 1] - h / 3
        c2y = ys[i + 1] - slopes[i + 1] * h / 3
        parts.append(
            f"C {c1x:.2f} {c1y:.2f}, {c2x:.2f} {c2y:.2f}, "
            f"{xs[i + 1]:.2f} {ys[i + 1]:.2f}"
        )
    return " ".join(parts)


def build_svg(data: dict) -> str:
    scaling = data["chart_scaling_unvocalized"]
    by_words = {int(point["words"]): point for point in scaling}
    sizes = sorted(by_words)
    max_primary = data["analysis"]["unvocalized_10k"]

    # Plot geometry.
    plot_left = 96.0
    plot_right = 900.0
    plot_top = 126.0
    plot_bottom = 386.0
    point_pad = 34.0

    all_rates = []
    before_ranges: dict[int, tuple[float, float]] = {}
    after_ranges: dict[int, tuple[float, float]] = {}
    for words in sizes:
        point = by_words[words]
        all_rates.append(rate(words, point["before_seconds"]))
        all_rates.append(rate(words, point["after_seconds"]))
        before_ranges[words] = rate_range(words, point["before_rounds_ms"])
        after_ranges[words] = rate_range(words, point["after_rounds_ms"])
        all_rates.extend(before_ranges[words])
        all_rates.extend(after_ranges[words])
    max_rate = max(all_rates)
    step = 250_000.0
    y_max = max(1_000_000.0, math.ceil(max_rate / step) * step)

    log_min = math.log2(sizes[0])
    log_max = math.log2(sizes[-1])
    x_span = plot_right - plot_left - 2 * point_pad

    def x_pos(words: float) -> float:
        t = (math.log2(words) - log_min) / (log_max - log_min)
        return plot_left + point_pad + t * x_span

    def y_pos(value: float) -> float:
        return plot_bottom - (value / y_max) * (plot_bottom - plot_top)

    before_points = [
        (x_pos(words), y_pos(rate(words, by_words[words]["before_seconds"])))
        for words in sizes
    ]
    after_points = [
        (x_pos(words), y_pos(rate(words, by_words[words]["after_seconds"])))
        for words in sizes
    ]
    before_curve = smooth_path(before_points)
    after_curve = smooth_path(after_points)
    area_curve = (
        f"{after_curve} L {after_points[-1][0]:.2f} {plot_bottom:.2f} "
        f"L {after_points[0][0]:.2f} {plot_bottom:.2f} Z"
    )

    parts: list[str] = []
    add = parts.append
    add('<?xml version="1.0" encoding="UTF-8"?>')
    add(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" '
        f'height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" role="img" '
        'aria-labelledby="chart-title chart-desc">'
    )
    add(
        "<title id=\"chart-title\">Arabic analysis throughput before and after "
        "optimization</title>"
    )
    add(
        "<desc id=\"chart-desc\">White-background line chart of "
        "tantivy-arabic-analyzer throughput in words per second across input "
        "sizes from 1,000 to 20,000 words, comparing the baseline and the "
        "optimized analyzer. Vertical bars at each point show the minimum to "
        "maximum throughput across the alternating measurement rounds.</desc>"
    )
    add("<defs>")
    add(
        '<linearGradient id="areaGradient" x1="0" y1="0" x2="0" y2="1">'
        f'<stop offset="0%" stop-color="{AFTER}" stop-opacity="0.16"/>'
        f'<stop offset="100%" stop-color="{AFTER}" stop-opacity="0.02"/>'
        "</linearGradient>"
    )
    add("</defs>")

    # Canvas: always white, with a soft border so it stands out on any theme.
    add(f'<rect width="{WIDTH}" height="{HEIGHT}" fill="{BG}"/>')
    add(
        f'<rect x="0.5" y="0.5" width="{WIDTH - 1}" height="{HEIGHT - 1}" rx="16" '
        f'fill="none" stroke="{BORDER}"/>'
    )

    # Header.
    add(
        f'<text x="56" y="52" font-family="{FONT}" font-size="26" '
        f'font-weight="700" fill="{TEXT}">Arabic analysis throughput</text>'
    )
    add(
        f'<text x="56" y="78" font-family="{FONT}" font-size="13" '
        f'fill="{MUTED}">arabic_search &#183; unvocalized evaluation corpus '
        "&#183; Criterion mean &#183; median of alternating rounds &#183; "
        "bars = min&#8211;max across rounds</text>"
    )

    # Legend.
    legend_y = 52.0
    before_legend_x = 642.0
    after_legend_x = 752.0
    for lx, label, color in (
        (before_legend_x, "Before", BEFORE),
        (after_legend_x, "After optimization", AFTER),
    ):
        add(
            f'<line x1="{lx}" y1="{legend_y - 4}" x2="{lx + 26}" '
            f'y2="{legend_y - 4}" stroke="{color}" stroke-width="3" '
            'stroke-linecap="round"/>'
        )
        add(
            f'<circle cx="{lx + 13}" cy="{legend_y - 4}" r="4.2" fill="{BG}" '
            f'stroke="{color}" stroke-width="2.2"/>'
        )
        add(
            f'<text x="{lx + 34}" y="{legend_y}" font-family="{FONT}" '
            f'font-size="12.5" font-weight="600" fill="{MUTED}">{label}</text>'
        )

    # Horizontal grid and y-axis tick labels.
    tick_value = 0.0
    y_ticks: list[float] = []
    while tick_value <= y_max + 1e-6:
        y_ticks.append(tick_value)
        tick_value += step
    for tick in y_ticks:
        y = y_pos(tick)
        if tick > 0:
            add(
                f'<line x1="{plot_left:.2f}" y1="{y:.2f}" x2="{plot_right:.2f}" '
                f'y2="{y:.2f}" stroke="{GRID}" stroke-width="1"/>'
            )
        add(
            f'<text x="{plot_left - 12:.2f}" y="{y + 4:.2f}" '
            f'font-family="{FONT}" font-size="12" fill="{MUTED}" '
            f'text-anchor="end">{fmt_axis(tick)}</text>'
        )
    add(
        f'<line x1="{plot_left:.2f}" y1="{plot_bottom:.2f}" '
        f'x2="{plot_right:.2f}" y2="{plot_bottom:.2f}" '
        f'stroke="{AXIS}" stroke-width="1.2"/>'
    )
    mid_y = (plot_top + plot_bottom) / 2
    add(
        f'<text x="26" y="{mid_y:.2f}" font-family="{FONT}" font-size="12" '
        f'fill="{MUTED}" text-anchor="middle" '
        f'transform="rotate(-90 26 {mid_y:.2f})">Throughput (words / second)'
        "</text>"
    )

    # Target line at 200k words/sec.
    target_y = y_pos(200_000.0)
    add(
        f'<line x1="{plot_left:.2f}" y1="{target_y:.2f}" '
        f'x2="{plot_right:.2f}" y2="{target_y:.2f}" stroke="{TARGET}" '
        'stroke-width="1.5" stroke-dasharray="6 5" opacity="0.85"/>'
    )
    add(
        f'<text x="{plot_right:.2f}" y="{target_y - 7:.2f}" font-family="{FONT}" '
        f'font-size="11.5" font-weight="600" fill="{TARGET_DARK}" '
        'text-anchor="end">target &#8805; 200k words/s</text>'
    )

    # Min-max range across alternating measurement rounds. The bars sit behind
    # the curves and are nudged sideways so the before/after ranges at the same
    # input size stay readable.
    def add_range_bar(x: float, bounds: tuple[float, float], color: str, opacity: float) -> None:
        low_rate, high_rate = bounds
        y_top = y_pos(high_rate)
        y_bottom = y_pos(low_rate)
        cap = 4.5
        add(
            f'<line x1="{x:.2f}" y1="{y_top:.2f}" x2="{x:.2f}" '
            f'y2="{y_bottom:.2f}" stroke="{color}" stroke-width="1.3" '
            f'opacity="{opacity}" stroke-linecap="round"/>'
        )
        add(
            f'<line x1="{x - cap:.2f}" y1="{y_top:.2f}" '
            f'x2="{x + cap:.2f}" y2="{y_top:.2f}" stroke="{color}" '
            f'stroke-width="1.3" opacity="{opacity}" stroke-linecap="round"/>'
        )
        add(
            f'<line x1="{x - cap:.2f}" y1="{y_bottom:.2f}" '
            f'x2="{x + cap:.2f}" y2="{y_bottom:.2f}" stroke="{color}" '
            f'stroke-width="1.3" opacity="{opacity}" stroke-linecap="round"/>'
        )

    for words in sizes:
        x = x_pos(words)
        add_range_bar(x - 4.0, before_ranges[words], BEFORE, 0.75)
        add_range_bar(x + 4.0, after_ranges[words], AFTER, 0.45)

    # Area under the optimized curve, then both smooth curves.
    add(f'<path d="{area_curve}" fill="url(#areaGradient)"/>')
    add(
        f'<path d="{before_curve}" fill="none" stroke="{BEFORE}" '
        'stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    add(
        f'<path d="{after_curve}" fill="none" stroke="{AFTER}" '
        'stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>'
    )

    # X-axis ticks and labels.
    for words in sizes:
        x = x_pos(words)
        add(
            f'<line x1="{x:.2f}" y1="{plot_bottom:.2f}" x2="{x:.2f}" '
            f'y2="{plot_bottom + 5:.2f}" stroke="{AXIS}" stroke-width="1.2"/>'
        )
        add(
            f'<text x="{x:.2f}" y="{plot_bottom + 22:.2f}" font-family="{FONT}" '
            f'font-size="12" fill="{MUTED}" text-anchor="middle">'
            f"{words // 1000}k</text>"
        )
    add(
        f'<text x="{(plot_left + plot_right) / 2:.2f}" y="{plot_bottom + 44:.2f}" '
        f'font-family="{FONT}" font-size="12" fill="{MUTED}" '
        'text-anchor="middle">Input size (words, log scale)</text>'
    )

    # Markers. The 10k point gets a soft halo because it is the primary
    # benchmark reported in the README.
    primary_index = sizes.index(10_000)
    px_primary, py_after_primary = after_points[primary_index]
    _, py_before_primary = before_points[primary_index]
    add(
        f'<circle cx="{px_primary:.2f}" cy="{py_after_primary:.2f}" r="10" '
        f'fill="none" stroke="{AFTER}" stroke-width="2" opacity="0.18"/>'
    )
    for points, color in ((before_points, BEFORE), (after_points, AFTER)):
        for x, y in points:
            add(
                f'<circle cx="{x:.2f}" cy="{y:.2f}" r="4.6" fill="{BG}" '
                f'stroke="{color}" stroke-width="2.4"/>'
            )

    # Labels for the 10k point (before below, after above; shifted sideways
    # when the curves are too close vertically for stacked labels).
    unvoc_words = max_primary["words"]
    after_label = fmt_rate(unvoc_words, max_primary["after_seconds"])
    before_label = fmt_rate(unvoc_words, max_primary["before_seconds"])
    if py_before_primary - py_after_primary >= 34:
        label_x = px_primary
        add(
            f'<text x="{label_x:.2f}" y="{py_after_primary - 13:.2f}" '
            f'font-family="{FONT}" font-size="12.5" font-weight="700" '
            f'fill="{AFTER_DARK}" text-anchor="middle" stroke="{BG}" '
            f'stroke-width="4" paint-order="stroke" stroke-linejoin="round">'
            f"{after_label}</text>"
        )
        add(
            f'<text x="{label_x:.2f}" y="{py_before_primary + 21:.2f}" '
            f'font-family="{FONT}" font-size="11.5" font-weight="600" '
            f'fill="{MUTED}" text-anchor="middle" stroke="{BG}" '
            f'stroke-width="4" paint-order="stroke" stroke-linejoin="round">'
            f"{before_label}</text>"
        )
    else:
        add(
            f'<text x="{px_primary + 12:.2f}" y="{py_after_primary - 7:.2f}" '
            f'font-family="{FONT}" font-size="12.5" font-weight="700" '
            f'fill="{AFTER_DARK}" text-anchor="start" stroke="{BG}" '
            f'stroke-width="4" paint-order="stroke" stroke-linejoin="round">'
            f"{after_label}</text>"
        )
        add(
            f'<text x="{px_primary + 12:.2f}" y="{py_before_primary + 16:.2f}" '
            f'font-family="{FONT}" font-size="11.5" font-weight="600" '
            f'fill="{MUTED}" text-anchor="start" stroke="{BG}" '
            f'stroke-width="4" paint-order="stroke" stroke-linejoin="round">'
            f"{before_label}</text>"
        )

    # Callout cards.
    voc = data["analysis"]["vocalized_10k"]
    index_4k = data["indexing_ram"]["4000_docs"]
    unvoc_words = max_primary["words"]
    voc_words = voc["words"]
    unvoc_delta = (
        rate(unvoc_words, max_primary["after_seconds"])
        / rate(unvoc_words, max_primary["before_seconds"])
        - 1
    ) * 100
    voc_delta = (
        rate(voc_words, voc["after_seconds"]) / rate(voc_words, voc["before_seconds"]) - 1
    ) * 100
    index_delta = (index_4k["after_seconds"] / index_4k["before_seconds"] - 1) * 100

    cards = [
        {
            "label": f"UNVOCALIZED &#183; {unvoc_words // 1000}K WORDS",
            "before": fmt_rate(unvoc_words, max_primary["before_seconds"]),
            "after": fmt_rate(unvoc_words, max_primary["after_seconds"]),
            "unit": "words/s",
            "delta": fmt_plain_pct(unvoc_delta),
            "good": unvoc_delta >= 0,
            "sub": f"unvocalized prose &#183; {max_primary['docs']} docs",
        },
        {
            "label": f"VOCALIZED &#183; {voc_words // 1000}K WORDS",
            "before": fmt_rate(voc_words, voc["before_seconds"]),
            "after": fmt_rate(voc_words, voc["after_seconds"]),
            "unit": "words/s",
            "delta": fmt_plain_pct(voc_delta),
            "good": voc_delta >= 0,
            "sub": f"fully vocalized text &#183; {voc['docs']} docs",
        },
        {
            "label": "INDEX BUILD &#183; 4,000 DOCS",
            "before": fmt_ms(index_4k["before_seconds"]),
            "after": fmt_ms(index_4k["after_seconds"]),
            "unit": "ms",
            "delta": fmt_plain_pct(index_delta),
            "good": index_delta <= 0,
            "sub": f"in-memory Tantivy index &#183; {index_4k['docs']:,} docs",
        },
    ]
    card_gap = 16.0
    card_x0 = 56.0
    card_width = (WIDTH - 2 * card_x0 - 2 * card_gap) / 3
    card_y = 452.0
    card_h = 88.0
    for index, card in enumerate(cards):
        x = card_x0 + index * (card_width + card_gap)
        center_x = x + card_width / 2
        add(
            f'<rect x="{x:.2f}" y="{card_y:.2f}" width="{card_width:.2f}" '
            f'height="{card_h:.2f}" rx="12" fill="{CARD_BG}" '
            f'stroke="{CARD_BORDER}" stroke-width="1"/>'
        )
        add(
            f'<text x="{x + 16:.2f}" y="{card_y + 23:.2f}" font-family="{FONT}" '
            f'font-size="10.5" font-weight="700" letter-spacing="0.8" '
            f'fill="{MUTED}">{card["label"]}</text>'
        )
        # Delta badge at the right of the card header.
        badge_text = card["delta"]
        badge_w = 10 + 7.2 * len(badge_text)
        badge_x = x + card_width - 14 - badge_w
        badge_bg = BADGE_BG if card["good"] else "#fee2e2"
        badge_fg = BADGE_TEXT if card["good"] else "#b91c1c"
        add(
            f'<rect x="{badge_x:.2f}" y="{card_y + 9:.2f}" width="{badge_w:.2f}" '
            f'height="20" rx="10" fill="{badge_bg}"/>'
        )
        add(
            f'<text x="{badge_x + badge_w / 2:.2f}" y="{card_y + 23:.2f}" '
            f'font-family="{FONT}" font-size="11" font-weight="700" '
            f'fill="{badge_fg}" text-anchor="middle">{badge_text}</text>'
        )
        # Big before -> after value, laid out with tspans so proportional
        # fonts keep the arrow and unit next to the numbers.
        add(
            f'<text x="{x + 16:.2f}" y="{card_y + 55:.2f}" font-family="{FONT}" '
            f'fill="{FAINT}">'
            f'<tspan font-size="22" font-weight="700">{card["before"]}</tspan>'
            f'<tspan dx="8" font-size="16">&#8594;</tspan>'
            f'<tspan dx="8" font-size="23" font-weight="700" '
            f'fill="{AFTER_DARK}">{card["after"]}</tspan>'
            f'<tspan dx="5" font-size="11" font-weight="600" '
            f'fill="{MUTED}"> {card["unit"]}</tspan>'
            "</text>"
        )
        add(
            f'<text x="{x + 16:.2f}" y="{card_y + 74:.2f}" font-family="{FONT}" '
            f'font-size="10.5" fill="{MUTED}">{card["sub"]}</text>'
        )

    # Footer with measurement environment.
    env = data["environment"]
    os_short = env["os"].split(" (")[0]
    cpu_short = env["cpu"].split(" @")[0]
    rustc_short = env["rustc"].split(" (")[0]
    footer = (
        f"Measured {data['measured_on']} &#183; {os_short} &#183; {cpu_short} "
        f"({env['cores']}c/{env['logical_processors']}t) &#183; "
        f"{env['memory_gib']} GB RAM &#183; rustc {rustc_short} &#183; "
        f"Criterion {data['versions']['criterion']}"
    )
    add(
        f'<text x="{WIDTH / 2:.2f}" y="562" font-family="{FONT}" font-size="10.5" '
        f'fill="{FAINT}" text-anchor="middle">{footer}</text>'
    )
    add("</svg>")
    return "\n".join(parts) + "\n"


def main() -> None:
    data = json.loads(DATA_PATH.read_text(encoding="utf-8"))
    svg = build_svg(data)
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(svg, encoding="utf-8", newline="\n")
    print(f"Wrote {OUT_PATH.relative_to(HERE.parent)}")


if __name__ == "__main__":
    main()
