/**
 * chart-kit: what cissp-charts.js needs to draw SVG charts with plain DOM calls.
 *
 *   el(parent, tag, props)            create an element, set it up, append it
 *   linearScale / bandScale / pointScale   value → pixel functions
 *   drawAxis(parent, side, scale, options) an axis line with ticks and labels
 *   sequentialColor / divergingColor  value → [r, g, b] on a colour ramp
 *   rgb, extent, linePath             small formatting and array helpers
 *
 * Limits. The kit does what today's charts need and no more. This is the full
 * list (the function docs repeat only the main ones). Before a new chart relies on one of
 * these, extend the kit (d3's source, credited below, shows how):
 *   - linearScale: the domain must ascend, there is no clamping, and only a
 *     linear transform (for sqrt or log, transform the values and the domain
 *     yourself, as the scatter's bubble radius does).
 *   - bandScale / pointScale: the range must ascend, domain values must be
 *     unique (duplicates are not merged and scramble the layout), padding stays
 *     within 0..1, and values are looked up by identity (strings and numbers
 *     are fine, two equal Date objects are not). A value that is not in the
 *     domain gives undefined: el() skips an attribute set to it, but arithmetic
 *     on it (scale(v) + scale.bandwidth / 2) writes "NaN".
 *   - drawAxis: 'left' and 'bottom' only (anything else throws), a positive
 *     tickCount, no rotated or wrapped labels, and `attrs` can't change the
 *     axis's fill, font or text-anchor. A linear scale doesn't expose its
 *     (niced) domain.
 *   - Colour scales: a NaN or undefined value gives NaN channels (no error),
 *     and null counts as 0 and gives a real, wrong colour: check for a missing
 *     value before calling. Only the two ramps below exist.
 *   - linePath: straight segments only, every point must be a real [x, y]
 *     (a missing point is not skipped, and a gap can't be drawn), and a single
 *     point draws nothing visible.
 *   - el: `text`, `style` and `on` are not available as attribute names; every
 *     other key is written as an attribute with its value as a string (so
 *     `hidden: false` hides, and it is `class`, not `className`); `style` takes
 *     an object of CSS property names ('border-color', not borderColor, and
 *     not a string); with a null parent the element is HTML, so build SVG
 *     inside an <svg>, and HTML inside a <foreignObject> isn't supported.
 *     Nothing is diffed: a redraw removes the old <svg> and starts again.
 *   - No transitions, zoom, brushes, stacks, arcs, or time and log scales.
 *
 * Charts are drawn once and thrown away on redraw, so nothing here tracks
 * elements or data: a chart is a loop that calls el().
 */

/*
 * Credits. (A plain comment: the notice lives in this source file, and minifying drops
 * it from the built bundle.)
 * The tick positions, tick labels, band layout, axis markup and colour ramps
 * reproduce d3 v7 (https://d3js.org) so the charts look as they did when d3
 * drew them. Those parts are derived from d3, ISC License:
 *
 *   Copyright 2010-2024 Mike Bostock
 *
 *   Permission to use, copy, modify, and/or distribute this software for any
 *   purpose with or without fee is hereby granted, provided that the above
 *   copyright notice and this permission notice appear in all copies.
 *
 *   THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
 *   REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY
 *   AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
 *   INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM
 *   LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR
 *   OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
 *   PERFORMANCE OF THIS SOFTWARE.
 *
 * The RdYlGn and Blues colour lists are ColorBrewer schemes (https://colorbrewer2.org):
 * Copyright 2002 Cynthia Brewer, Mark Harrower, and The Pennsylvania State
 * University. Licensed under the Apache License, Version 2.0
 * (http://www.apache.org/licenses/LICENSE-2.0).
 */

const SVG_NS = 'http://www.w3.org/2000/svg';

// ─── Elements ────────────────────────────────────────────────────────────────

/**
 * Create a <tag> element, append it to `parent` (pass null to leave it
 * detached) and return it. An <svg>, and anything created inside one, is an
 * SVG element; everything else is HTML.
 *
 * `props` are attributes, except three names:
 *   text:  the element's text content
 *   style: { 'css-property': value }, set through element.style, which the
 *          page's CSP allows (a style="…" attribute would be blocked). Colours
 *          that follow the theme go here, as var(--…) only works in CSS
 *   on:    { eventName: listener }
 * A null or undefined attribute or style value is skipped.
 */
export function el(parent, tag, props = {}) {
    const svg = tag === 'svg' || parent?.namespaceURI === SVG_NS;
    const node = svg ? document.createElementNS(SVG_NS, tag) : document.createElement(tag);
    for (const [name, value] of Object.entries(props)) {
        if (value == null) {
            continue;
        } else if (name === 'text') {
            node.textContent = value;
        } else if (name === 'style') {
            for (const [property, v] of Object.entries(value)) {
                if (v != null) node.style.setProperty(property, v);
            }
        } else if (name === 'on') {
            for (const [type, listener] of Object.entries(value)) node.addEventListener(type, listener);
        } else {
            node.setAttribute(name, value);
        }
    }
    parent?.appendChild(node);
    return node;
}

// ─── Arrays ──────────────────────────────────────────────────────────────────

/** [smallest, largest] of the numbers, ignoring null and NaN; both undefined if there are none. */
export function extent(values) {
    let lo, hi;
    for (const v of values) {
        if (v == null || Number.isNaN(v)) continue;
        if (lo === undefined || v < lo) lo = v;
        if (hi === undefined || v > hi) hi = v;
    }
    return [lo, hi];
}

// ─── Ticks (d3-array ticks.js: round steps of 1, 2 or 5 × 10^k) ──────────────

const e10 = Math.sqrt(50), e5 = Math.sqrt(10), e2 = Math.sqrt(2);

// The ticks between start and stop are i × inc for the integers i1..i2. A
// negative inc means "divide by -inc" instead, which keeps steps like 0.1 exact.
function tickSpec(start, stop, count) {
    const step = (stop - start) / Math.max(0, count),
        power = Math.floor(Math.log10(step)),
        error = step / Math.pow(10, power),
        factor = error >= e10 ? 10 : error >= e5 ? 5 : error >= e2 ? 2 : 1;
    let i1, i2, inc;
    if (power < 0) {
        inc = Math.pow(10, -power) / factor;
        i1 = Math.round(start * inc);
        i2 = Math.round(stop * inc);
        if (i1 / inc < start) ++i1;
        if (i2 / inc > stop) --i2;
        inc = -inc;
    } else {
        inc = Math.pow(10, power) * factor;
        i1 = Math.round(start / inc);
        i2 = Math.round(stop / inc);
        if (i1 * inc < start) ++i1;
        if (i2 * inc > stop) --i2;
    }
    if (i2 < i1 && 0.5 <= count && count < 2) return tickSpec(start, stop, count * 2);
    return [i1, i2, inc];
}

/** About `count` round numbers from start up to stop. */
function ticks(start, stop, count) {
    if (start === stop) return [start];
    const [i1, i2, inc] = tickSpec(start, stop, count);
    if (!(i2 >= i1)) return []; // also when the domain is NaN (no data)
    return Array.from({ length: i2 - i1 + 1 }, (_, i) => (inc < 0 ? (i1 + i) / -inc : (i1 + i) * inc));
}

/**
 * Label format for ticks `step` apart: as many decimals as the step needs,
 * thousands separated by commas, and a real minus sign (U+2212).
 */
function tickFormat(step) {
    // a zero or non-finite step (no data) falls back to 6 decimals, as d3 does
    const digits = step && isFinite(step) ? Math.max(0, -Number(Math.abs(step).toExponential().split('e')[1])) : 6;
    return x => {
        const fixed = Math.abs(x).toFixed(digits);
        const [int, frac] = fixed.split('.');
        const grouped = int.replace(/\B(?=(\d{3})+$)/g, ',') + (frac ? '.' + frac : '');
        return (x < 0 && +fixed !== 0 ? '−' : '') + grouped;
    };
}

// ─── Scales ──────────────────────────────────────────────────────────────────
// A scale is a function from a data value to a pixel position. It also carries
// what drawAxis needs: .range, and .ticks()/.tickFormat() or .domain/.bandwidth.

/**
 * Numbers: domain [d0, d1] maps linearly onto range [r0, r1], which may run
 * either way. `nice: true` first widens the domain outwards to round numbers.
 *
 * Limits: the domain must ascend (d0 below d1): a descending one gets no ticks,
 * and `nice` was never checked for it. Values outside the domain are extrapolated, not
 * clamped. A null or NaN value gives undefined; an undefined domain end (the
 * extent of no data) gives NaN positions and no ticks, which draws an empty axis.
 */
export function linearScale(domain, range, { nice = false } = {}) {
    let [d0, d1] = domain.map(Number);
    if (nice) [d0, d1] = niceDomain(d0, d1, 10);
    const [r0, r1] = range;
    const span = d1 - d0;
    const scale = x => {
        if (x == null || Number.isNaN(x = +x)) return undefined;
        const t = span ? (x - d0) / span : Number.isNaN(span) ? NaN : 0.5;
        return r0 * (1 - t) + r1 * t;
    };
    scale.range = range;
    scale.ticks = count => ticks(d0, d1, count);
    scale.tickFormat = count => {
        const inc = tickSpec(d0, d1, count)[2];
        return tickFormat(inc < 0 ? 1 / -inc : inc);
    };
    return scale;
}

// Widen [start, stop] (start < stop) to whole tick steps (d3-scale linear.js nice()).
function niceDomain(start, stop, count) {
    const original = [start, stop];
    let previous;
    for (let i = 0; i < 10; i++) {
        const inc = tickSpec(start, stop, count)[2];
        if (inc === previous) return [start, stop];
        if (inc > 0) {
            start = Math.floor(start / inc) * inc;
            stop = Math.ceil(stop / inc) * inc;
        } else if (inc < 0) {
            start = Math.ceil(start * inc) / inc;
            stop = Math.floor(stop * inc) / inc;
        } else {
            break; // NaN (no data)
        }
        previous = inc;
    }
    return original;
}

/**
 * Categories as bars: each domain value gets an equal band of the range
 * [r0, r1] (r0 < r1). scale(value) is the band's start and scale.bandwidth its
 * width; `padding` is the gap between and around bands, as a fraction of the
 * distance from one band's start to the next (d3-scale band.js).
 *
 * Limits (pointScale too): the range must ascend, positions are not rounded to
 * whole pixels, and a value missing from the domain gives undefined.
 */
export function bandScale(domain, range, padding = 0) {
    return bands(domain, range, padding, padding);
}

/**
 * Categories as points: the domain values are spread evenly over the range,
 * with `padding` steps of space before the first and after the last.
 */
export function pointScale(domain, range, padding = 0) {
    return bands(domain, range, 1, padding);
}

function bands(domain, range, inner, outer) {
    const [r0, r1] = range;
    const n = domain.length;
    const step = (r1 - r0) / Math.max(1, n - inner + outer * 2);
    const first = r0 + (r1 - r0 - step * (n - inner)) * 0.5;
    const position = new Map(domain.map((value, i) => [value, first + step * i]));
    const scale = value => position.get(value);
    scale.domain = domain;
    scale.range = range;
    scale.bandwidth = step * (1 - inner);
    return scale;
}

// ─── Axes ────────────────────────────────────────────────────────────────────

/**
 * Draw an axis for `scale` into a new <g> in `parent`, in d3-axis's markup:
 *
 *   <g fill="none" font-size="10" font-family="sans-serif" text-anchor=…>
 *     <path class="domain" …/>                        the axis line
 *     <g class="tick" transform=…><line/><text/></g>  one per tick
 *
 * side: 'left' (vertical, labels to its left) or 'bottom' (horizontal, labels below).
 * options:
 *   attrs       attributes for the <g>, e.g. a transform to move the axis
 *   tickCount   roughly how many ticks a linear scale gets (default 10)
 *   tickValues  exact tick values, instead of the scale's own
 *   format      value → label (default: the scale's number format, or the value)
 *   tickSize    tick length in px (default 6); negative draws the other way,
 *               which is how grid lines are made
 *   line        false to leave out the axis line
 */
export function drawAxis(parent, side, scale, options = {}) {
    const { attrs = {}, tickCount = 10, tickValues, format, tickSize = 6, line = true } = options;
    if (side !== 'left' && side !== 'bottom') throw new Error(`drawAxis: side '${side}' is not supported`);
    const left = side === 'left';
    const values = tickValues ?? (scale.ticks ? scale.ticks(tickCount) : scale.domain);
    const label = format ?? (scale.tickFormat ? scale.tickFormat(tickCount) : String);
    // half a pixel puts 1px lines on the pixel grid, unless the screen is HiDPI
    const offset = window.devicePixelRatio > 1 ? 0 : 0.5;
    const r0 = scale.range[0] + offset, r1 = scale.range[1] + offset;
    // ticks of a band scale go at the middle of each band
    const center = scale.bandwidth === undefined ? 0 : Math.max(0, scale.bandwidth - offset * 2) / 2;
    const out = left ? -tickSize : tickSize; // towards the labels

    const g = el(parent, 'g', {
        ...attrs, fill: 'none', 'font-size': 10, 'font-family': 'sans-serif', 'text-anchor': left ? 'end' : 'middle',
    });
    if (line) {
        el(g, 'path', {
            class: 'domain', stroke: 'currentColor',
            d: left ? `M${out},${r0}H${offset}V${r1}H${out}` : `M${r0},${out}V${offset}H${r1}V${out}`,
        });
    }
    const labelGap = (left ? -1 : 1) * (Math.max(tickSize, 0) + 3);
    for (const value of values) {
        const at = scale(value) + center + offset;
        const tick = el(g, 'g', { class: 'tick', opacity: 1, transform: left ? `translate(0,${at})` : `translate(${at},0)` });
        el(tick, 'line', { stroke: 'currentColor', [left ? 'x2' : 'y2']: out });
        el(tick, 'text', {
            fill: 'currentColor', [left ? 'x' : 'y']: labelGap, dy: left ? '0.32em' : '0.71em', text: label(value),
        });
    }
    return g;
}

// ─── Colour ──────────────────────────────────────────────────────────────────
// Colours are [r, g, b] arrays (0-255); rgb() turns one into a CSS colour.

/** 'rgb(r, g, b)', or 'rgba(r, g, b, alpha)' when alpha is below 1. */
export function rgb([r, g, b], alpha = 1) {
    return alpha === 1 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

// A ColorBrewer ramp as d3-scale-chromatic builds it: a smooth curve (uniform
// cubic B-spline, d3-interpolate basis.js) through the scheme's colours, per
// channel. Returns t in [0, 1] → [r, g, b].
function colorRamp(scheme) {
    const colors = scheme.match(/.{6}/g).map(hex => parseInt(hex, 16));
    const n = colors.length - 1;
    const spline = values => t => {
        const i = t <= 0 ? (t = 0) : t >= 1 ? (t = 1, n - 1) : Math.floor(t * n);
        const v1 = values[i], v2 = values[i + 1];
        const v0 = i > 0 ? values[i - 1] : 2 * v1 - v2;
        const v3 = i < n - 1 ? values[i + 2] : 2 * v2 - v1;
        const t1 = (t - i / n) * n, t2 = t1 * t1, t3 = t2 * t1;
        return ((1 - 3 * t1 + 3 * t2 - t3) * v0
            + (4 - 6 * t2 + 3 * t3) * v1
            + (1 + 3 * t1 + 3 * t2 - 3 * t3) * v2
            + t3 * v3) / 6;
    };
    const channels = [16, 8, 0].map(shift => spline(colors.map(c => (c >> shift) & 255)));
    return t => channels.map(channel => Math.max(0, Math.min(255, Math.round(channel(t)))));
}

/** Red → yellow → green. */
export const redYellowGreen = colorRamp('a50026d73027f46d43fdae61fee08bffffbfd9ef8ba6d96a66bd631a9850006837');
/** Near-white → dark blue. */
export const blues = colorRamp('f7fbffdeebf7c6dbef9ecae16baed64292c62171b508519c08306b');

// Both scales multiply by a reciprocal computed once, as d3-scale does, so the
// colours come out the same to the last bit.

/**
 * value → colour: `from` is the ramp's start, `to` its end; values outside get the end colours.
 * Limit (divergingColor too): a NaN or undefined value gives NaN channels, and rgb() of
 * that is not a colour; null counts as 0 and gives a real colour. Check for a missing
 * value before calling.
 */
export function sequentialColor(ramp, [from, to]) {
    const k = from === to ? 0 : 1 / (to - from);
    return value => ramp(k === 0 ? 0.5 : (value - from) * k);
}

/** value → colour: `mid` is the ramp's middle; each side of it has its own scale to `low` and `high`. */
export function divergingColor(ramp, [low, mid, high]) {
    const kLow = low === mid ? 0 : 0.5 / (mid - low);
    const kHigh = mid === high ? 0 : 0.5 / (high - mid);
    const sign = mid < low ? -1 : 1; // low may be the larger number
    return value => ramp(0.5 + (value - mid) * (sign * value < sign * mid ? kLow : kHigh));
}

// ─── Paths ───────────────────────────────────────────────────────────────────

/**
 * Path data for straight lines through [x, y] points, to 3 decimals.
 * Limits: every point must hold two numbers (a missing one is written into the path as
 * "NaN" and the browser drops the whole line; filter first, and draw separate paths for
 * a gap), an empty list gives "M" (invalid), and one point gives a path with no length.
 */
export function linePath(points) {
    const round = v => Math.round(v * 1000) / 1000;
    return 'M' + points.map(([x, y]) => `${round(x)},${round(y)}`).join('L');
}
