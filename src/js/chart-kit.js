/**
 * chart-kit: the small part of d3 that cissp-charts.js uses, written out.
 *
 * Same names, call shapes and output as d3 v7 (d3-selection 3, d3-array 3.2,
 * d3-scale 4, d3-axis 3, d3-scale-chromatic 3, d3-color 3, d3-shape 3.2) for
 * exactly the calls the charts make, so the DOM they build is the same. It is
 * not a general d3: a method the charts don't call is missing (calling it is a
 * TypeError, not a silent no-op), and the arithmetic follows d3's line for
 * line where the output depends on it (tick steps, nice(), band layout, the
 * colour splines). Not implemented: transitions, enter()/exit(), keyed joins,
 * clamp/round/invert, scales with more than two domain stops (diverging:
 * three), curves other than linear, and colour parsing beyond "rgb(r, g, b)".
 *
 * Derived from d3 (https://d3js.org), ISC License:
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

// ─── Selection ───────────────────────────────────────────────────────────────
// Groups of nodes as in d3, so a nested selectAll passes the index within each
// parent to callbacks, and data(fn) is called with the parent's datum.

class Selection {
    constructor(groups, parents, data) {
        this._groups = groups;
        this._parents = parents;
        this._data = data; // set by data(), consumed by join()
    }

    _each(fn) {
        for (const group of this._groups) {
            group.forEach((node, i) => { if (node) fn.call(node, node.__data__, i, group); });
        }
        return this;
    }

    _map(fn) { // one node in, at most one node out; the datum follows (as d3's select)
        return new Selection(this._groups.map(group => group.map((node, i) => {
            const sub = node && fn.call(node, node.__data__, i, group);
            if (sub && '__data__' in node) sub.__data__ = node.__data__;
            return sub || null;
        })), this._parents);
    }

    select(selector) { return this._map(function () { return this.querySelector(selector); }); }

    selectAll(selector) {
        const nodes = this._groups.flat().filter(Boolean);
        return new Selection(nodes.map(n => [...n.querySelectorAll(selector)]), nodes);
    }

    append(name) { return this._map(function () { return this.appendChild(create(this, name)); }); }

    remove() { return this._each(function () { this.remove(); }); }

    // Index join: data[i] goes to the i-th existing node, new nodes are appended
    // for the rest and leftover nodes are removed (d3's join with no key).
    data(value) {
        return new Selection(this._groups, this._parents, this._groups.map((_, j) => {
            const p = this._parents[j];
            return typeof value === 'function' ? value.call(p, p && p.__data__, j, this._parents) : value;
        }));
    }

    join(name) {
        return new Selection(this._groups.map((group, j) => {
            const data = this._data[j], parent = this._parents[j];
            group.slice(data.length).forEach(node => node.remove());
            return data.map((d, i) => {
                const node = group[i] || parent.appendChild(create(parent, name));
                node.__data__ = d;
                return node;
            });
        }), this._parents);
    }

    datum(value) { return this._each(function () { this.__data__ = value; }); }

    attr(name, value) {
        return this._each(function (d, i, g) {
            const v = typeof value === 'function' ? value.call(this, d, i, g) : value;
            if (v == null) this.removeAttribute(name); else this.setAttribute(name, v);
        });
    }

    // element.style, not the style attribute: allowed under a CSP without 'unsafe-inline'
    style(name, value) {
        return this._each(function (d, i, g) {
            const v = typeof value === 'function' ? value.call(this, d, i, g) : value;
            if (v == null) this.style.removeProperty(name); else this.style.setProperty(name, v);
        });
    }

    text(value) {
        return this._each(function (d, i, g) {
            const v = typeof value === 'function' ? value.call(this, d, i, g) : value;
            this.textContent = v == null ? '' : v;
        });
    }

    html(value) {
        return this._each(function (d, i, g) {
            const v = typeof value === 'function' ? value.call(this, d, i, g) : value;
            this.innerHTML = v == null ? '' : v;
        });
    }

    on(type, listener) {
        return this._each(function () {
            this.addEventListener(type, function (event) { listener.call(this, event, this.__data__); });
        });
    }

    each(fn) { return this._each(fn); }

    call(fn, ...args) { fn(this, ...args); return this; }
}

// An <svg> starts the SVG namespace; its descendants inherit it (d3's creator).
function create(parent, name) {
    return name === 'svg' || parent.namespaceURI === SVG_NS
        ? document.createElementNS(SVG_NS, name)
        : document.createElement(name);
}

export function select(node) {
    return new Selection([[node]], [document.documentElement]);
}

// ─── Arrays (d3-array: null and NaN values are ignored) ──────────────────────

function values(data, accessor) {
    return accessor ? Array.from(data, (d, i) => accessor(d, i, data)) : Array.from(data);
}

export function min(data, accessor) {
    let m;
    for (const v of values(data, accessor)) {
        if (v != null && (m > v || (m === undefined && v >= v))) m = v;
    }
    return m;
}

export function max(data, accessor) {
    let m;
    for (const v of values(data, accessor)) {
        if (v != null && (m < v || (m === undefined && v >= v))) m = v;
    }
    return m;
}

export function extent(data, accessor) {
    const v = values(data, accessor);
    return [min(v), max(v)];
}

export function sum(data, accessor) {
    let s = 0;
    for (let v of values(data, accessor)) if ((v = +v)) s += v;
    return s;
}

export function range(start, stop, step = 1) {
    if (stop === undefined) [start, stop] = [0, start];
    const n = Math.max(0, Math.ceil((stop - start) / step)) | 0;
    return Array.from({ length: n }, (_, i) => start + i * step);
}

// ─── Ticks (d3-array ticks.js, verbatim maths: steps of 1, 2 or 5 × 10^k) ────

const e10 = Math.sqrt(50), e5 = Math.sqrt(10), e2 = Math.sqrt(2);

function tickSpec(start, stop, count) {
    const step = (stop - start) / Math.max(0, count),
        power = Math.floor(Math.log10(step)),
        error = step / Math.pow(10, power),
        factor = error >= e10 ? 10 : error >= e5 ? 5 : error >= e2 ? 2 : 1;
    let i1, i2, inc;
    if (power < 0) { // a negative inc means "divide by -inc", which keeps 0.1 exact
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

function ticks(start, stop, count) {
    if (!(count > 0)) return [];
    if (start === stop) return [start];
    const reverse = stop < start;
    const [i1, i2, inc] = reverse ? tickSpec(stop, start, count) : tickSpec(start, stop, count);
    if (!(i2 >= i1)) return [];
    const n = i2 - i1 + 1;
    return Array.from({ length: n }, (_, i) => {
        const k = reverse ? i2 - i : i1 + i;
        return inc < 0 ? k / -inc : k * inc;
    });
}

const tickIncrement = (start, stop, count) => tickSpec(start, stop, count)[2];

function tickStep(start, stop, count) {
    const reverse = stop < start;
    const inc = reverse ? tickIncrement(stop, start, count) : tickIncrement(start, stop, count);
    return (reverse ? -1 : 1) * (inc < 0 ? 1 / -inc : inc);
}

// d3's default tick label: format(",.Nf") with N from the tick step
// (precisionFixed), so 1,000 is grouped and negatives get U+2212 MINUS SIGN.
function fixedFormat(step) {
    // a zero or non-finite step falls back to d3-format's default precision, 6
    const digits = step && isFinite(step) ? Math.max(0, -Number(Math.abs(step).toExponential().split('e')[1])) : 6;
    return x => {
        x = +x;
        let s = Math.abs(x).toFixed(digits);
        const negative = (x < 0 || 1 / x < 0) && +s !== 0;
        const [int, frac] = s.split('.');
        s = int.replace(/\B(?=(\d{3})+$)/g, ',') + (frac ? '.' + frac : '');
        return (negative ? '−' : '') + s;
    };
}

// ─── Scales ──────────────────────────────────────────────────────────────────

// Continuous scale over a two-stop domain (d3-scale continuous.js bimap):
// normalise to t, then a * (1 - t) + b * t; `transform` makes it a sqrt scale.
function continuous(transform) {
    let domain = [0, 1], range = [0, 1], map;
    const rescale = () => {
        let [d0, d1] = domain.map(transform), [r0, r1] = range;
        if (d1 < d0) [d0, d1, r0, r1] = [d1, d0, r1, r0];
        const span = d1 - d0;
        map = x => {
            const t = span ? (x - d0) / span : isNaN(span) ? NaN : 0.5;
            return r0 * (1 - t) + r1 * t;
        };
        return scale;
    };
    function scale(x) {
        return x == null || isNaN(x = +x) ? undefined : map(transform(x));
    }
    scale.domain = function (d) {
        if (!arguments.length) return domain.slice();
        domain = Array.from(d, Number);
        return rescale();
    };
    scale.range = function (r) {
        if (!arguments.length) return range.slice();
        range = Array.from(r);
        return rescale();
    };
    scale.ticks = (count = 10) => ticks(domain[0], domain[1], count);
    scale.tickFormat = (count = 10) => fixedFormat(tickStep(domain[0], domain[1], count));
    // Widen the domain to whole tick steps (d3-scale linear.js nice()).
    scale.nice = (count = 10) => {
        let [start, stop] = domain, prestep;
        const reversed = stop < start;
        if (reversed) [start, stop] = [stop, start];
        for (let iter = 0; iter < 10; iter++) {
            const step = tickIncrement(start, stop, count);
            if (step === prestep) {
                domain = reversed ? [stop, start] : [start, stop];
                return rescale();
            } else if (step > 0) {
                start = Math.floor(start / step) * step;
                stop = Math.ceil(stop / step) * step;
            } else if (step < 0) {
                start = Math.ceil(start * step) / step;
                stop = Math.floor(stop * step) / step;
            } else {
                break;
            }
            prestep = step;
        }
        return scale;
    };
    return rescale();
}

export const scaleLinear = () => continuous(x => x);
export const scaleSqrt = () => continuous(x => (x < 0 ? -Math.sqrt(-x) : Math.sqrt(x)));

// Band scale (d3-scale band.js rescale(), align 0.5, no rounding).
// A point scale is a band scale with inner padding 1, so bandwidth 0.
function band(point) {
    let domain = [], index = new Map(), r0 = 0, r1 = 1, inner = point ? 1 : 0, outer = 0;
    let starts = [], bandwidth = 0;
    const rescale = () => {
        const n = domain.length, reverse = r1 < r0;
        let start = reverse ? r1 : r0;
        const stop = reverse ? r0 : r1;
        const step = (stop - start) / Math.max(1, n - inner + outer * 2);
        start += (stop - start - step * (n - inner)) * 0.5;
        bandwidth = step * (1 - inner);
        starts = domain.map((_, i) => start + step * i);
        if (reverse) starts.reverse();
        return scale;
    };
    function scale(d) {
        const i = index.get(d);
        return i === undefined ? undefined : starts[i];
    }
    scale.domain = function (d) {
        if (!arguments.length) return domain.slice();
        domain = [];
        index = new Map();
        for (const v of d) if (!index.has(v)) index.set(v, domain.push(v) - 1);
        return rescale();
    };
    scale.range = function (r) {
        if (!arguments.length) return [r0, r1];
        [r0, r1] = [+r[0], +r[1]];
        return rescale();
    };
    scale.padding = p => {
        if (point) outer = +p; else inner = Math.min(1, (outer = +p));
        return rescale();
    };
    scale.bandwidth = () => bandwidth;
    return scale;
}

export const scaleBand = () => band(false);
export const scalePoint = () => band(true);

// Sequential and diverging colour scales (d3-scale sequential.js, diverging.js):
// note d3 multiplies by a precomputed reciprocal, kept here for identical output.
export function scaleSequential(interpolator = t => t) {
    let t0 = 0, k10 = 1;
    const scale = x => (x == null || isNaN(x = +x) ? undefined : interpolator(k10 === 0 ? 0.5 : (x - t0) * k10));
    scale.domain = ([a, b]) => {
        t0 = +a;
        k10 = t0 === +b ? 0 : 1 / (+b - t0);
        return scale;
    };
    scale.interpolator = f => { interpolator = f; return scale; };
    return scale;
}

export function scaleDiverging(interpolator = t => t) {
    let t1 = 0.5, k10 = 1, k21 = 1, s = 1;
    const scale = x => (isNaN(x = +x) ? undefined
        : interpolator(0.5 + (x - t1) * (s * x < s * t1 ? k10 : k21)));
    scale.domain = ([a, b, c]) => {
        const t0 = +a, t2 = +c;
        t1 = +b;
        k10 = t0 === t1 ? 0 : 0.5 / (t1 - t0);
        k21 = t1 === t2 ? 0 : 0.5 / (t2 - t1);
        s = t1 < t0 ? -1 : 1;
        return scale;
    };
    return scale;
}

// ─── Axes (d3-axis: same elements, attributes and order) ─────────────────────
// <g fill="none" font-size="10" font-family="sans-serif" text-anchor=…>
//   <path class="domain" stroke="currentColor" d=…/>
//   <g class="tick" opacity="1" transform=…><line stroke=… x2|y2=…/><text fill=… x|y=… dy=…>…</text></g>…

function axis(left, scale) {
    let tickArgs = [], tickValues = null, tickFormat = null, inner = 6, outer = 6;

    function draw(selection) {
        // d3 shifts by half a pixel for crisp 1px lines, except on HiDPI screens
        const offset = window.devicePixelRatio > 1 ? 0 : 0.5;
        const k = left ? -1 : 1, x = left ? 'x' : 'y';
        const vals = tickValues ?? (scale.ticks ? scale.ticks(...tickArgs) : scale.domain());
        const format = tickFormat ?? (scale.tickFormat ? scale.tickFormat(...tickArgs) : d => d);
        const spacing = Math.max(inner, 0) + 3;
        const r = scale.range(), r0 = +r[0] + offset, r1 = +r[r.length - 1] + offset;
        const center = scale.bandwidth ? Math.max(0, scale.bandwidth() - offset * 2) / 2 : null;
        const position = center === null ? d => +scale(d) : d => +scale(d) + center;

        selection.each(function () {
            const svg = (parent, name, attrs) => {
                const el = parent.appendChild(document.createElementNS(SVG_NS, name));
                for (const [a, v] of Object.entries(attrs)) el.setAttribute(a, v);
                return el;
            };
            svg(this, 'path', {
                class: 'domain', stroke: 'currentColor',
                d: left
                    ? (outer ? `M${k * outer},${r0}H${offset}V${r1}H${k * outer}` : `M${offset},${r0}V${r1}`)
                    : (outer ? `M${r0},${k * outer}V${offset}H${r1}V${k * outer}` : `M${r0},${offset}H${r1}`),
            });
            vals.forEach((d, i) => {
                const p = position(d) + offset;
                const tick = svg(this, 'g', {
                    class: 'tick', opacity: 1, transform: left ? `translate(0,${p})` : `translate(${p},0)`,
                });
                svg(tick, 'line', { stroke: 'currentColor', [x + '2']: k * inner });
                const label = svg(tick, 'text', { fill: 'currentColor', [x]: k * spacing, dy: left ? '0.32em' : '0.71em' });
                const v = typeof format === 'function' ? format(d, i) : format;
                label.textContent = v == null ? '' : v;
            });
            for (const [a, v] of Object.entries({
                fill: 'none', 'font-size': 10, 'font-family': 'sans-serif', 'text-anchor': left ? 'end' : 'middle',
            })) this.setAttribute(a, v);
        });
    }

    draw.ticks = (...args) => { tickArgs = args; return draw; };
    draw.tickValues = v => { tickValues = v == null ? null : Array.from(v); return draw; };
    draw.tickFormat = f => { tickFormat = f; return draw; };
    draw.tickSize = s => { inner = outer = +s; return draw; };
    return draw;
}

export const axisLeft = scale => axis(true, scale);
export const axisBottom = scale => axis(false, scale);

// ─── Colour ──────────────────────────────────────────────────────────────────
// ColorBrewer ramps as d3-scale-chromatic builds them: a uniform cubic B-spline
// through the largest scheme's colours, per RGB channel (d3-interpolate
// rgbBasis), rounded to integers in "rgb(r, g, b)".

const clampByte = v => Math.max(0, Math.min(255, Math.round(v) || 0));

function rgbBasis(scheme) {
    const colors = scheme.match(/.{6}/g).map(h => parseInt(h, 16));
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
    const [r, g, b] = [16, 8, 0].map(shift => spline(colors.map(c => (c >> shift) & 255)));
    return t => `rgb(${clampByte(r(t))}, ${clampByte(g(t))}, ${clampByte(b(t))})`;
}

export const interpolateRdYlGn = rgbBasis('a50026d73027f46d43fdae61fee08bffffbfd9ef8ba6d96a66bd631a9850006837');
export const interpolateBlues = rgbBasis('f7fbffdeebf7c6dbef9ecae16baed64292c62171b508519c08306b');

// Parses only what the ramps above return; set .opacity, then formatRgb().
export function color(str) {
    const m = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(str);
    if (!m) throw new Error(`chart-kit color(): expected "rgb(r, g, b)", got ${str}`);
    return {
        r: +m[1], g: +m[2], b: +m[3], opacity: 1,
        formatRgb() {
            const a = isNaN(this.opacity) ? 1 : Math.max(0, Math.min(1, this.opacity));
            const rgb = `${clampByte(this.r)}, ${clampByte(this.g)}, ${clampByte(this.b)}`;
            return a === 1 ? `rgb(${rgb})` : `rgba(${rgb}, ${a})`;
        },
    };
}

// ─── Line (d3-shape line + curveLinear; coordinates rounded to 3 decimals) ───

export function line() {
    let x = d => d[0], y = d => d[1], defined = () => true;
    const round = v => Math.round(v * 1000) / 1000;
    function path(data) {
        let out = '', run = 0;
        const end = () => { if (run === 1) out += 'Z'; run = 0; }; // d3 closes a lone point
        data.forEach((d, i) => {
            if (!defined(d, i, data)) return end();
            out += `${run ? 'L' : 'M'}${round(+x(d, i, data))},${round(+y(d, i, data))}`;
            run++;
        });
        end();
        return out || null;
    }
    path.x = f => { x = f; return path; };
    path.y = f => { y = f; return path; };
    path.defined = f => { defined = f; return path; };
    return path;
}
