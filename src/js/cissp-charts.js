/**
 * CISSP Benchmark Interactive Visualizations
 * Data comes from window.CISSP_MODELS, CISSP_PER_QUESTION and CISSP_AGREEMENT
 * (generated/cissp-data.js). Each chart is plain DOM code: it works out its
 * scales, then loops over the data creating SVG elements with el(). A redraw
 * (filter change, resize, sort) removes the chart and draws it again.
 */
import {
    el, extent, linearScale, bandScale, pointScale, drawAxis,
    redYellowGreen, blues, sequentialColor, divergingColor, rgb, linePath,
} from './chart-kit.js';

// ─── Constants ───────────────────────────────────────────────────────────────

const FAMILY_COLORS = {
    'Llama':    'oklch(52% 0.16 275)',  // indigo
    'Gemma':    'oklch(52% 0.14 250)',  // royal blue
    'Gemma 3n': 'oklch(52% 0.12 185)', // deep teal
    'Qwen':     'oklch(52% 0.16 355)', // crimson (Chinese models)
    'DeepSeek': 'oklch(52% 0.16 355)', // same as Qwen — Qwen3 fine-tune
    'Mistral':  'oklch(52% 0.16 55)',  // orange (Mistral brand)
    'Phi':      'oklch(52% 0.14 300)', // violet
    'SmolLM':   'oklch(52% 0.10 130)', // sage
};

const QUANT_OPACITY = {
    'fp16':    1.0,
    'q8_0':    0.75,
    'q6_K':    0.65,
    'q5_K_M':  0.58,
    'q5_K_S':  0.55,
    'q4_K_M':  0.45,
    'q4_K_S':  0.40,
    'unknown': 0.5,
};



const DOMAIN_LABELS = {
    0: 'Practice',
    1: 'D1: Security & Risk',
    2: 'D2: Asset Security',
    3: 'D3: Architecture',
    4: 'D4: Network',
    5: 'D5: IAM',
    6: 'D6: Assessment',
    7: 'D7: Operations',
    8: 'D8: Software Dev',
};

const DOMAIN_SHORT = {
    0: 'Practice',
    1: 'D1: Risk Mgmt',
    2: 'D2: Asset Sec',
    3: 'D3: Architecture',
    4: 'D4: Network',
    5: 'D5: IAM',
    6: 'D6: Assessment',
    7: 'D7: Operations',
    8: 'D8: Software Dev',
};

const BASE_MODELS = [
    { base: 'llama3.1_8b-instruct',         name: 'Llama 3.1 8B',  family: 'Llama'    },
    { base: 'llama3.2_3b-instruct',         name: 'Llama 3.2 3B',  family: 'Llama'    },
    { base: 'llama3.2_1b-instruct',         name: 'Llama 3.2 1B',  family: 'Llama'    },
    { base: 'gemma3_4b-it',                 name: 'Gemma 3 4B',    family: 'Gemma'    },
    { base: 'gemma3_1b-it',                 name: 'Gemma 3 1B',    family: 'Gemma'    },
    { base: 'gemma3n_e4b-it',               name: 'G3n E4B',       family: 'Gemma 3n' },
    { base: 'gemma3n_e2b-it',               name: 'G3n E2B',       family: 'Gemma 3n' },
    { base: 'qwen3_8b',                     name: 'Qwen3 8B',      family: 'Qwen'     },
    { base: 'qwen3_4b',                     name: 'Qwen3 4B',      family: 'Qwen'     },
    { base: 'qwen3_1.7b',                   name: 'Qwen3 1.7B',    family: 'Qwen'     },
    { base: 'ministral-3_8b-instruct-2512', name: 'Ministral 8B',  family: 'Mistral'  },
    { base: 'ministral-3_3b-instruct-2512', name: 'Ministral 3B',  family: 'Mistral'  },
    { base: 'mistral_7b-instruct',          name: 'Mistral 7B',    family: 'Mistral'  },
    { base: 'deepseek-r1_8b-0528-qwen3',    name: 'DeepSeek R1',   family: 'DeepSeek' },
    { base: 'phi4-mini_3.8b',               name: 'Phi-4 Mini',    family: 'Phi'      },
    { base: 'smollm3_3b',                   name: 'SmolLM3 3B',    family: 'SmolLM'   },
];

// ─── Helpers ─────────────────────────────────────────────────────────────────

function baseOf(key) {
    return key.replace(/-(fp16|q[0-9_a-zA-Z]+)$/, '');
}

function keysForBases(selectedBases, quantFilter, allModels) {
    return allModels
        .filter(m => selectedBases.has(baseOf(m.key)))
        .filter(m => quantFilter.has(m.quantization))
        .map(m => m.key);
}

// ─── Shared Tooltip ──────────────────────────────────────────────────────────

let tooltip; // one element for every chart, created with the first chart

/** Show `html()` in the tooltip while the pointer is over `node`. */
function addTooltip(node, html) {
    tooltip ??= document.getElementById('cissp-tooltip')
        ?? el(document.body, 'div', { id: 'cissp-tooltip', class: 'cissp-tooltip' });
    node.addEventListener('mousemove', event => {
        tooltip.innerHTML = html();
        tooltip.style.display = 'block';
        const x = event.pageX + 12;
        const y = event.pageY - 28;
        tooltip.style.left = Math.min(x, window.innerWidth - tooltip.offsetWidth - 16) + 'px';
        tooltip.style.top = Math.max(y, 8) + 'px';
    });
    node.addEventListener('mouseleave', () => { tooltip.style.display = 'none'; });
}

// ─── Shared chart parts ──────────────────────────────────────────────────────

/**
 * Add an <svg> to `parent`, sized for a width × height plot with margins
 * around it. Returns the <g> whose origin is the plot's top-left corner.
 */
function addPlot(parent, width, height, margin) {
    const svg = el(parent, 'svg', {
        width: width + margin.left + margin.right,
        height: height + margin.top + margin.bottom,
    });
    return el(svg, 'g', { transform: `translate(${margin.left},${margin.top})` });
}

/** Horizontal grid lines across the plot at the y-axis ticks. */
function drawGrid(plot, yScale, tickCount, width) {
    drawAxis(plot, 'left', yScale, {
        attrs: { class: 'cissp-grid' }, tickCount, tickSize: -width, format: () => '', line: false,
    });
}

/** An axis title centred on (x, y). */
function xAxisTitle(plot, text, x, y) {
    el(plot, 'text', { x, y, 'text-anchor': 'middle', class: 'cissp-axis-label', text });
}

/** An axis title reading upwards, centred `centerY` down the plot and `x` across (negative: left of it). */
function yAxisTitle(plot, text, centerY, x) {
    el(plot, 'text', {
        transform: 'rotate(-90)', x: -centerY, y: x, 'text-anchor': 'middle', class: 'cissp-axis-label', text,
    });
}

/** The small coloured circle that marks a model's family in tables. */
function familyDot(family) {
    return el(null, 'span', { class: 'cissp-family-dot', style: { background: FAMILY_COLORS[family] || '#888' } });
}

// ─── Chart 1: Accuracy vs Speed Scatter ──────────────────────────────────────

class ScatterChart {
    constructor(containerId, models) {
        this.el = document.getElementById(containerId);
        if (!this.el) return;
        this.models = models;
        this.xMode = 'toks';
        this._lastSelectedBases = new Set(BASE_MODELS.map(m => m.base));
        this._renderControls(); // also initializes this._lastQuantFilter
        document.addEventListener('modelfilter', (e) => {
            this._lastSelectedBases = e.detail.selectedBases;
            this.update(this._lastSelectedBases, this._lastQuantFilter);
        });
        this.update(this._lastSelectedBases, this._lastQuantFilter);
        let _resizeTimer;
        new ResizeObserver(() => {
            clearTimeout(_resizeTimer);
            _resizeTimer = setTimeout(() => this.update(this._lastSelectedBases, this._lastQuantFilter), 100);
        }).observe(this.el);
    }

    _renderControls() {
        const ctrl = el(this.el, 'div', { class: 'cissp-chart-controls' });
        el(ctrl, 'span', { class: 'cissp-ctrl-label', text: 'X-axis: ' });

        const setMode = (mode) => {
            this.xMode = mode;
            btnToks.className = 'cissp-btn' + (mode === 'toks' ? ' cissp-btn-active' : '');
            btnTime.className = 'cissp-btn' + (mode === 'time' ? ' cissp-btn-active' : '');
            this.update(this._lastSelectedBases, this._lastQuantFilter);
        };
        const btnToks = el(ctrl, 'button', {
            class: 'cissp-btn cissp-btn-active', text: 'Tokens/sec', on: { click: () => setMode('toks') },
        });
        const btnTime = el(ctrl, 'button', {
            class: 'cissp-btn', text: 'Wall time (min)', on: { click: () => setMode('time') },
        });

        // Quant precision picker (inline, owned by ScatterChart)
        const CORE_QUANTS = [
            { value: 'fp16',   label: 'FP16'   },
            { value: 'q8_0',   label: 'Q8_0'   },
            { value: 'q4_K_M', label: 'Q4_K_M' },
        ];
        const EXT_QUANTS = [
            { value: 'q6_K',   label: 'Q6_K'   },
            { value: 'q5_K_M', label: 'Q5_K_M' },
            { value: 'q5_K_S', label: 'Q5_K_S' },
            { value: 'q4_K_S', label: 'Q4_K_S' },
        ];

        this._lastQuantFilter = new Set(['fp16']);
        this._quantPills = {};

        const quantSection = el(this.el, 'div', { class: 'cissp-quant-section' });
        el(quantSection, 'span', { class: 'cissp-quant-label', text: 'Scatter precision:' });

        for (const [opts, extraClass] of [[CORE_QUANTS, ''], [EXT_QUANTS, ' cissp-quant-ext-row']]) {
            const row = el(quantSection, 'div', { class: 'cissp-pills' + extraClass });
            for (const opt of opts) {
                this._quantPills[opt.value] = el(row, 'button', {
                    class: 'cissp-pill',
                    text: opt.label,
                    style: { 'border-color': 'var(--color-text-muted)' },
                    on: {
                        click: () => {
                            if (this._lastQuantFilter.has(opt.value)) {
                                this._lastQuantFilter.delete(opt.value);
                            } else {
                                this._lastQuantFilter.add(opt.value);
                            }
                            this._syncQuantPills();
                            this.update(this._lastSelectedBases, this._lastQuantFilter);
                        },
                    },
                });
            }
        }
        this._syncQuantPills();
    }

    _syncQuantPills() {
        for (const [value, pill] of Object.entries(this._quantPills)) {
            const active = this._lastQuantFilter.has(value);
            pill.className = 'cissp-pill' + (active ? ' active' : '');
            pill.style.background = active ? 'var(--color-text-muted)' : 'transparent';
            pill.style.color = active ? 'var(--color-bg)' : 'var(--color-text-muted)';
        }
    }

    update(selectedBases, quantFilter) {
        this._lastSelectedBases = selectedBases;
        this._lastQuantFilter = quantFilter;
        const keySet = new Set(keysForBases(selectedBases, quantFilter, this.models));
        const data = this.models.filter(m => keySet.has(m.key));
        this._draw(data);
    }

    _draw(data) {
        const margin = { top: 20, right: 20, bottom: 50, left: 60 };
        const width = this.el.clientWidth - margin.left - margin.right;
        const height = 380 - margin.top - margin.bottom;

        this.el.querySelector('svg')?.remove();
        const plot = addPlot(this.el, width, height, margin);

        const byTokens = this.xMode === 'toks';
        const xKey = byTokens ? 'avg_tokens_per_sec' : 'wall_time_min';

        // With no models selected the extents are undefined and the axes get no ticks
        const [xMin, xMax] = extent(data.map(d => d[xKey]));
        const [accMin, accMax] = extent(data.map(d => d.accuracy * 100));
        const xScale = linearScale([xMin * 0.92, xMax * 1.08], [0, width], { nice: true });
        const yScale = linearScale([Math.max(0, accMin - 3), Math.min(100, accMax + 3)], [height, 0], { nice: true });

        // Bubble area follows peak VRAM, so the radius follows its square root
        const [, maxVram] = extent(data.map(d => d.peak_vram_mb || 4000));
        const radiusScale = linearScale([0, Math.sqrt(maxVram)], [4, 20]);
        const radius = d => radiusScale(Math.sqrt(d.peak_vram_mb || 6000));

        drawGrid(plot, yScale, 6, width);
        drawAxis(plot, 'bottom', xScale, { attrs: { transform: `translate(0,${height})` }, tickCount: 6 });
        drawAxis(plot, 'left', yScale, { tickCount: 6, format: d => d + '%' });
        xAxisTitle(plot, byTokens ? 'Tokens / second' : 'Wall time (minutes)', width / 2, height + 42);
        yAxisTitle(plot, 'Accuracy (%)', height / 2, -48);

        // Bubbles
        for (const d of data) {
            const bubble = el(plot, 'circle', {
                cx: xScale(d[xKey]),
                cy: yScale(d.accuracy * 100),
                r: radius(d),
                fill: FAMILY_COLORS[d.family] || '#888',
                'fill-opacity': QUANT_OPACITY[d.quantization] ?? 0.7,
                style: { stroke: 'var(--color-bg)', cursor: 'pointer' },
                'stroke-width': 1.5,
            });
            addTooltip(bubble, () => `
                <strong>${d.display_name}</strong><br>
                Quant: ${d.quantization}<br>
                Accuracy: ${(d.accuracy * 100).toFixed(1)}%<br>
                ${byTokens ? 'Tokens/sec' : 'Wall time'}: ${byTokens ? d.avg_tokens_per_sec.toFixed(1) : d.wall_time_min.toFixed(1) + ' min'}<br>
                Peak VRAM: ${d.peak_vram_mb ? (d.peak_vram_mb / 1024).toFixed(1) + ' GB' : 'N/A'}
            `);
        }

        // Labels above the bubbles, drawn after them so no bubble covers a label
        const onlyFP16 = data.every(d => d.quantization === 'fp16');
        for (const d of data) {
            el(plot, 'text', {
                class: 'bubble-label',
                x: xScale(d[xKey]),
                y: yScale(d.accuracy * 100) - radius(d) - 4,
                'text-anchor': 'middle',
                'font-size': '10px',
                style: { fill: 'var(--color-text-muted)' },
                text: onlyFP16 ? d.short_name : `${d.short_name} ${d.quantization.toUpperCase()}`,
            });
        }
    }
}

// ─── Chart 2: Domain Heatmap ──────────────────────────────────────────────────

class HeatmapChart {
    constructor(containerId, models) {
        this.el = document.getElementById(containerId);
        if (!this.el) return;
        this.models = models;
        this.sortDomain = null;
        this.sortAsc = false;
        document.addEventListener('modelfilter', (e) => {
            this.update(e.detail.selectedBases);
        });
        this.update(new Set(BASE_MODELS.map(m => m.base)));
        let _resizeTimer;
        new ResizeObserver(() => {
            clearTimeout(_resizeTimer);
            _resizeTimer = setTimeout(() => this._draw(this._sorted()), 100);
        }).observe(this.el.parentElement || this.el);
    }

    update(selectedBases) {
        // Always FP16 only, default order matches BASE_MODELS
        const baseOrder = BASE_MODELS.map(m => m.base);
        this._baseData = this.models
            .filter(m => m.quantization === 'fp16' && selectedBases.has(baseOf(m.key)))
            .sort((a, b) => baseOrder.indexOf(baseOf(a.key)) - baseOrder.indexOf(baseOf(b.key)));
        this._draw(this._sorted());
    }

    _sorted() {
        if (this.sortDomain === null) return [...this._baseData];
        const d = this.sortDomain;
        return [...this._baseData].sort((a, b) => {
            const av = a.domain_accuracy?.[d] ?? 0;
            const bv = b.domain_accuracy?.[d] ?? 0;
            return this.sortAsc ? av - bv : bv - av;
        });
    }

    // Header click: sort descending, then ascending, then back to the default order
    _sortBy(domain) {
        if (this.sortDomain === domain) {
            if (!this.sortAsc) { this.sortAsc = true; }
            else { this.sortDomain = null; }
        } else {
            this.sortDomain = domain;
            this.sortAsc = false;
        }
        this._draw(this._sorted());
    }

    _draw(data) {
        this.el.querySelector('svg')?.remove();
        if (data.length === 0) return;

        const domains = [1, 2, 3, 4, 5, 6, 7, 8, 0];
        const margin = { top: 20, right: 20, bottom: 55, left: 105 };
        const cellH = 22;
        const cellW = Math.max(90, Math.floor((this.el.clientWidth - margin.left - margin.right) / domains.length));
        const width = cellW * domains.length;
        const height = cellH * data.length;

        const plot = addPlot(this.el, width, height, margin);

        // Red (25%) → yellow (60%) → green (95%)
        const heat = sequentialColor(redYellowGreen, [0.25, 0.95]);

        // Column headers (clickable to sort)
        domains.forEach((domain, col) => {
            const sorted = domain === this.sortDomain;
            el(plot, 'text', {
                class: 'col-header',
                x: col * cellW + cellW / 2,
                y: -6,
                'text-anchor': 'middle',
                'font-size': '11px',
                style: { fill: sorted ? 'var(--color-primary)' : 'var(--color-text-muted)', cursor: 'pointer' },
                'font-weight': sorted ? '700' : 'normal',
                text: DOMAIN_SHORT[domain] + (sorted ? (this.sortAsc ? ' ▲' : ' ▼') : ' ⇅'),
                on: { click: () => this._sortBy(domain) },
            });
        });

        // One row per model: its name, the coloured cells, then the numbers on top
        data.forEach((model, i) => {
            const row = el(plot, 'g', { class: 'row', transform: `translate(0,${i * cellH})` });
            const accuracies = domains.map(domain => model.domain_accuracy?.[domain] ?? null);

            el(row, 'text', {
                x: -6,
                y: cellH / 2 + 4,
                'text-anchor': 'end',
                'font-size': '11px',
                fill: FAMILY_COLORS[model.family] || '#333',
                text: model.display_name,
            });

            accuracies.forEach((accuracy, col) => {
                const cell = el(row, 'rect', {
                    x: col * cellW,
                    y: 0,
                    width: cellW - 2,
                    height: cellH - 2,
                    rx: 2,
                    style: { fill: accuracy !== null ? rgb(heat(accuracy)) : 'var(--color-row-alt)' },
                });
                if (accuracy === null) return;
                addTooltip(cell, () => `
                    <strong>${model.display_name}</strong><br>
                    ${DOMAIN_LABELS[domains[col]]}<br>
                    Accuracy: ${(accuracy * 100).toFixed(1)}%
                `);
            });

            accuracies.forEach((accuracy, col) => {
                let fill = 'var(--color-text-subtle)';
                if (accuracy !== null) {
                    // dark text on light cells, light text on dark ones
                    const [r, g, b] = heat(accuracy);
                    fill = (r * 0.299 + g * 0.587 + b * 0.114) > 140 ? '#111' : '#eee';
                }
                el(row, 'text', {
                    class: 'cell-text',
                    x: col * cellW + cellW / 2 - 1,
                    y: cellH / 2 + 4,
                    'text-anchor': 'middle',
                    'font-size': '10px',
                    style: { fill },
                    text: accuracy !== null ? Math.round(accuracy * 100) + '%' : '',
                });
            });
        });

        // Color legend
        const legendW = 160;
        const legendX = width / 2 - legendW / 2;
        const legendY = height + 30;

        const grad = el(el(plot, 'defs'), 'linearGradient', { id: 'heatmap-grad' });
        for (let i = 0; i <= 10; i++) {
            el(grad, 'stop', { offset: (i * 10) + '%', 'stop-color': rgb(heat(0.25 + (i / 10) * 0.7)) });
        }
        el(plot, 'rect', { x: legendX, y: legendY, width: legendW, height: 10, fill: 'url(#heatmap-grad)' });

        const legendText = { 'font-size': '10px', style: { fill: 'var(--color-text-muted)' } };
        el(plot, 'text', { x: legendX, y: legendY + 22, ...legendText, text: '25%' });
        el(plot, 'text', { x: legendX + legendW / 2, y: legendY + 22, 'text-anchor': 'middle', ...legendText, text: '60%' });
        el(plot, 'text', { x: legendX + legendW, y: legendY + 22, 'text-anchor': 'end', ...legendText, text: '95%' });
    }
}

// ─── Chart 3: Quantization ────────────────────────────────────────────────────

class QuantChart {
    constructor(containerId, models) {
        this.el = document.getElementById(containerId);
        if (!this.el) return;
        this.models = models;
        this.deltaQuant = 'q8_0';
        this._lastBases = new Set(BASE_MODELS.map(m => m.base));
        document.addEventListener('modelfilter', (e) => {
            this.update(e.detail.selectedBases);
        });
        this.update(this._lastBases);
        let _resizeTimer;
        new ResizeObserver(() => {
            clearTimeout(_resizeTimer);
            _resizeTimer = setTimeout(() => this._draw(this._lastBases), 100);
        }).observe(this.el);
    }

    update(selectedBases) {
        this._lastBases = selectedBases;
        this._draw(selectedBases);
    }

    _draw(selectedBases) {
        this.el.querySelector('svg')?.remove();
        this.el.querySelector('.cissp-quant-panels')?.remove();

        if (selectedBases.size === 0) return;

        // Group all models by base
        const byBase = {};
        for (const m of this.models) {
            const base = baseOf(m.key);
            if (!byBase[base]) byBase[base] = [];
            byBase[base].push(m);
        }

        const container = el(this.el, 'div', { class: 'cissp-quant-panels' });
        this._drawDeltaPanel(container, selectedBases, byBase);
        this._drawCombinedPanel(container, selectedBases, byBase);
    }

    _drawCombinedPanel(container, selectedBases, byBase) {
        const panel = el(container, 'div', { class: 'cissp-quant-panel' });
        el(panel, 'h4', { class: 'cissp-panel-title', text: 'Peak VRAM & runtime' });

        const baseOrder = BASE_MODELS.map(m => m.base);
        const modelData = [...selectedBases]
            .sort((a, b) => baseOrder.indexOf(a) - baseOrder.indexOf(b))
            .map(base => {
                const runs = byBase[base] || [];
                const fp16 = runs.find(m => m.quantization === 'fp16');
                const q8   = runs.find(m => m.quantization === 'q8_0');
                const q4   = runs.find(m => m.quantization === 'q4_K_M');
                if (!fp16 || fp16.peak_vram_mb === null) return null;
                const fp16_sec = fp16.wall_time_min * 60;
                return {
                    base,
                    name: fp16.short_name,
                    family: fp16.family,
                    fp16_vram: fp16.peak_vram_mb / 1024,
                    q8_vram:   (q8?.peak_vram_mb  ?? fp16.peak_vram_mb) / 1024,
                    q4_vram:   (q4?.peak_vram_mb  ?? fp16.peak_vram_mb) / 1024,
                    fp16_sec,
                    q8_sec: q8 ? q8.wall_time_min * 60 : fp16_sec,
                    q4_sec: q4 ? q4.wall_time_min * 60 : fp16_sec,
                };
            })
            .filter(Boolean);

        if (modelData.length === 0) return;

        // Sort by FP16 VRAM descending — matches standalone VRAM panel ordering
        modelData.sort((a, b) => b.fp16_vram - a.fp16_vram);

        const margin  = { top: 20, right: 110, bottom: 70, left: 60 };
        const hVram   = 120;
        const hTime   = 90;
        const width   = Math.max(400, this.el.clientWidth - margin.left - margin.right);

        const plot = addPlot(panel, width, hVram + hTime, margin);

        const zeroY = hVram;  // y-coord of the dividing line

        const xScale = bandScale(modelData.map(d => d.base), [0, width], 0.25);

        // VRAM scale: 0 at zeroY, maxVram at y=0 (grows upward)
        const maxVram    = Math.max(...modelData.map(d => d.fp16_vram)) * 1.12;
        const yVram      = linearScale([0, maxVram], [zeroY, 0]);

        // Runtime scale: 0 at zeroY, grows downward (max = longest FP16 run)
        const maxRuntime = Math.max(...modelData.map(d => d.fp16_sec)) * 1.12;
        const yTime      = linearScale([0, maxRuntime], [0, hTime]);

        // Grid (upper section only)
        drawGrid(plot, yVram, 4, width);

        // Dividing line
        el(plot, 'line', {
            x1: 0, x2: width, y1: zeroY, y2: zeroY,
            style: { stroke: 'var(--color-chip-border)' }, 'stroke-width': 1,
        });

        // VRAM y-axis (left, upper)
        drawAxis(plot, 'left', yVram, { tickCount: 4, format: d => d.toFixed(0) + ' GB' });

        // Runtime y-axis (left, lower) — origin translated to zeroY
        drawAxis(plot, 'left', yTime, {
            attrs: { transform: `translate(0,${zeroY})` }, tickCount: 3, format: d => d > 0 ? d + 's' : '',
        });

        // x-axis tick marks at dividing line
        drawAxis(plot, 'bottom', xScale, {
            attrs: { transform: `translate(0,${zeroY})` }, format: () => '', tickSize: 4,
        });

        // VRAM stacked bars — upward from zeroY
        for (const m of modelData) {
            const segs = [
                { bot: 0,         top: m.q4_vram,   op: 1.0  },
                { bot: m.q4_vram, top: m.q8_vram,   op: 0.55 },
                { bot: m.q8_vram, top: m.fp16_vram, op: 0.3  },
            ];
            for (const s of segs) {
                const sy = yVram(s.top);
                const sh = yVram(s.bot) - yVram(s.top);
                if (sh < 0.5) continue;
                const bar = el(plot, 'rect', {
                    x: xScale(m.base), y: sy, width: xScale.bandwidth, height: sh,
                    fill: FAMILY_COLORS[m.family] || '#888', 'fill-opacity': s.op,
                });
                addTooltip(bar, () => `
                    <strong>${m.name}</strong><br>
                    FP16: ${m.fp16_vram.toFixed(1)} GB<br>
                    Q8_0: ${m.q8_vram.toFixed(1)} GB<br>
                    Q4_K_M: ${m.q4_vram.toFixed(1)} GB
                `);
            }
        }

        // Runtime stacked bars — downward from zeroY, mirroring VRAM opacity convention:
        //   top segment (lightest, touches dividing line): FP16 − Q8 overhead
        //   middle segment: Q8 − Q4 overhead
        //   bottom segment (darkest): Q4 base runtime
        for (const m of modelData) {
            const fp16H  = yTime(m.fp16_sec);
            const q8H    = yTime(m.q8_sec);
            const q4H    = yTime(m.q4_sec);
            const segs = [
                { y: zeroY,          h: q4H,         op: 1.0  },  // Q4 base
                { y: zeroY + q4H,    h: q8H  - q4H,  op: 0.55 },  // Q8−Q4 overhead
                { y: zeroY + q8H,    h: fp16H - q8H, op: 0.3  },  // FP16−Q8 overhead
            ];
            for (const s of segs) {
                if (s.h < 0.5) continue;
                const bar = el(plot, 'rect', {
                    x: xScale(m.base), y: s.y, width: xScale.bandwidth, height: s.h,
                    fill: '#6b7280', 'fill-opacity': s.op,
                });
                addTooltip(bar, () => `
                    <strong>${m.name}</strong><br>
                    FP16: ${m.fp16_sec.toFixed(0)} s<br>
                    Q8_0: ${m.q8_sec.toFixed(0)} s<br>
                    Q4_K_M: ${m.q4_sec.toFixed(0)} s
                `);
            }
        }

        // Model labels below the time savings section
        for (const m of modelData) {
            const cx = xScale(m.base) + xScale.bandwidth / 2;
            el(plot, 'text', {
                class: 'comb-label',
                transform: `translate(${cx},${zeroY + hTime + 8}) rotate(-40)`,
                'text-anchor': 'end',
                'font-size': '10px',
                fill: FAMILY_COLORS[m.family] || '#444',
                text: m.name,
            });
        }

        // Axis labels
        yAxisTitle(plot, 'Peak VRAM (GB)', hVram / 2, -48);
        yAxisTitle(plot, 'Runtime (s)', zeroY + hTime / 2, -48);

        // Legend (right side) — same items for both sections
        const legendX = width + 10;
        const legendItems = [
            { label: 'Q4_K_M',  op: 1.0  },
            { label: '+ Q8_0',  op: 0.55 },
            { label: '+ FP16',  op: 0.3  },
        ];
        legendItems.forEach((item, i) => {
            el(plot, 'rect', {
                x: legendX, y: i * 18, width: 12, height: 12, fill: '#888', 'fill-opacity': item.op, rx: 2,
            });
            el(plot, 'text', {
                x: legendX + 16, y: i * 18 + 10,
                'font-size': '10px', style: { fill: 'var(--color-text-muted)' },
                text: item.label,
            });
        });

        el(panel, 'p', { class: 'cissp-panel-note', text: 'Combined VRAM & runtime at FP16, Q8_0, and Q4_K_M.' });
    }

    _drawDeltaPanel(container, selectedBases, byBase) {
        const AVAILABLE_QUANTS = ['q8_0', 'q4_K_M'];
        const QUANT_LABELS = { q8_0: 'Q8_0', q4_K_M: 'Q4_K_M' };
        const QUANT_ORDER  = [this.deltaQuant];

        // Build per-model data: collect all available quant deltas vs FP16
        const modelData = [];
        for (const base of selectedBases) {
            const runs = byBase[base] || [];
            const fp16 = runs.find(m => m.quantization === 'fp16');
            if (!fp16) continue;

            const quants = QUANT_ORDER
                .map(q => ({ q, run: runs.find(m => m.quantization === q) }))
                .filter(({ run }) => run)
                .map(({ q, run }) => ({
                    quant: q,
                    delta: (run.accuracy - fp16.accuracy) * 100,
                    q_acc: run.accuracy * 100,
                    fp16_acc: fp16.accuracy * 100,
                }));

            if (quants.length === 0) continue;

            // Sort key: q4_K_M if available, else the most-compressed present
            const sortDelta = (quants.find(q => q.quant === 'q4_K_M') ?? quants[quants.length - 1]).delta;

            modelData.push({
                base,
                name: fp16.short_name,
                family: fp16.family,
                fp16_acc: fp16.accuracy * 100,
                sortDelta,
                quants,
            });
        }

        const panel = el(container, 'div', { class: 'cissp-quant-panel' });

        // Title row with quant toggle pills
        const titleRow = el(panel, 'div', { class: 'cissp-delta-title-row' });
        el(titleRow, 'h4', { class: 'cissp-panel-title', text: 'Accuracy drop vs FP16 — by quantization level' });
        const toggleRow = el(titleRow, 'div', { class: 'cissp-delta-toggle-row' });
        for (const q of AVAILABLE_QUANTS) {
            el(toggleRow, 'button', {
                class: 'cissp-delta-toggle' + (this.deltaQuant === q ? ' active' : ''),
                text: QUANT_LABELS[q],
                on: {
                    click: () => {
                        if (this.deltaQuant !== q) {
                            this.deltaQuant = q;
                            this._draw(this._lastBases);
                        }
                    },
                },
            });
        }

        if (modelData.length === 0) {
            el(panel, 'p', { class: 'cissp-placeholder', text: 'No models have quantization benchmark data.' });
            return;
        }

        // Sort by q4_K_M delta (most hurt → leftmost)
        modelData.sort((a, b) => a.sortDelta - b.sortDelta);

        const margin = { top: 30, right: 20, bottom: 70, left: 65 };
        const width = Math.max(400, this.el.clientWidth - margin.left - margin.right);
        const height = 260 - margin.top - margin.bottom;

        const plot = addPlot(panel, width, height, margin);

        const xScale = bandScale(modelData.map(d => d.base), [0, width], 0.25);

        const allDeltas = modelData.flatMap(d => d.quants.map(q => q.delta));
        const yMin = Math.min(Math.min(...allDeltas) - 1, -0.5);
        const yMax = Math.max(Math.max(...allDeltas) + 1, 0.5);
        const yScale = linearScale([yMin, yMax], [height, 0], { nice: true });

        drawGrid(plot, yScale, 5, width);

        // Zero reference line
        const y0 = yScale(0);
        el(plot, 'line', {
            x1: 0, x2: width, y1: y0, y2: y0,
            style: { stroke: 'var(--color-text-subtle)' }, 'stroke-dasharray': '4,2', 'stroke-width': 1,
        });

        // Axes
        drawAxis(plot, 'bottom', xScale, { attrs: { transform: `translate(0,${height})` }, format: () => '' });
        drawAxis(plot, 'left', yScale, { tickCount: 5, format: d => (d >= 0 ? '+' : '') + d.toFixed(1) + '%' });
        yAxisTitle(plot, 'Accuracy change (pp)', height / 2, -52);

        // Mini-bars: each model slot is divided equally among its quant levels
        for (const m of modelData) {
            const slotX = xScale(m.base);
            const barW = xScale.bandwidth / m.quants.length;

            m.quants.forEach((q, qi) => {
                const bar = el(plot, 'rect', {
                    x: slotX + qi * barW,
                    y: q.delta < 0 ? y0 : yScale(q.delta),
                    width: Math.max(1, barW - 1),
                    height: Math.abs(yScale(q.delta) - y0),
                    fill: FAMILY_COLORS[m.family] || '#888',
                    rx: 1,
                });
                addTooltip(bar, () => `
                    <strong>${m.name}</strong><br>
                    ${q.quant}: ${q.q_acc.toFixed(1)}%<br>
                    Δ FP16: ${q.delta >= 0 ? '+' : ''}${q.delta.toFixed(1)} pp
                `);
            });
        }

        // Rotated model name labels
        for (const m of modelData) {
            const cx = xScale(m.base) + xScale.bandwidth / 2;
            el(plot, 'text', {
                class: 'bar-label',
                transform: `translate(${cx},${height + 12}) rotate(-40)`,
                'text-anchor': 'end',
                'font-size': '10px',
                fill: FAMILY_COLORS[m.family] || '#444',
                text: m.name,
            });
        }

        el(panel, 'p', { class: 'cissp-panel-note', text: 'Accuracy drop vs FP16 per model. Toggle Q8_0 / Q4_K_M above.' });
    }

}

// ─── Standalone ladder chart (full quant ladder, static — not filter-driven) ─

function drawLadderPanel(containerEl, panelEl, bases, byBase) {
    const margin = { top: 20, right: 20, bottom: 50, left: 60 };
    const width = Math.max(400, containerEl.clientWidth - margin.left - margin.right);
    const height = 300 - margin.top - margin.bottom;

    const plot = addPlot(panelEl, width, height, margin);

    // The quant levels these bases were run at, most precise first
    const runs = bases.flatMap(base => byBase[base] || []);
    const quantOrder = ['fp16', 'q8_0', 'q6_K', 'q5_K_M', 'q5_K_S', 'q4_K_M', 'q4_K_S']
        .filter(q => runs.some(m => m.quantization === q));

    const xScale = pointScale(quantOrder, [0, width], 0.3);

    const allAccuracies = runs.filter(m => quantOrder.includes(m.quantization)).map(m => m.accuracy * 100);
    const yMin = Math.max(0, Math.min(...allAccuracies) - 3);
    const yMax = Math.min(100, Math.max(...allAccuracies) + 3);
    const yScale = linearScale([yMin, yMax], [height, 0], { nice: true });

    drawGrid(plot, yScale, 5, width);
    drawAxis(plot, 'bottom', xScale, { attrs: { transform: `translate(0,${height})` } });
    drawAxis(plot, 'left', yScale, { tickCount: 5, format: d => d + '%' });
    xAxisTitle(plot, 'Quantization level', width / 2, height + 42);
    yAxisTitle(plot, 'Accuracy (%)', height / 2, -48);

    // One line per model, with a dot at each quant level it was run at
    for (const base of bases) {
        const modelRuns = (byBase[base] || [])
            .filter(m => quantOrder.includes(m.quantization))
            .sort((a, b) => quantOrder.indexOf(a.quantization) - quantOrder.indexOf(b.quantization));

        if (modelRuns.length === 0) continue;
        const color = FAMILY_COLORS[modelRuns[0].family] || '#888';

        el(plot, 'path', {
            fill: 'none',
            stroke: color,
            'stroke-width': 2,
            d: linePath(modelRuns.map(m => [xScale(m.quantization), yScale(m.accuracy * 100)])),
        });

        for (const m of modelRuns) {
            const dot = el(plot, 'circle', {
                cx: xScale(m.quantization),
                cy: yScale(m.accuracy * 100),
                r: 5,
                fill: color,
                style: { stroke: 'var(--color-bg)' },
                'stroke-width': 1.5,
            });
            addTooltip(dot, () => `
                <strong>${m.display_name}</strong><br>
                Quant: ${m.quantization}<br>
                Accuracy: ${(m.accuracy * 100).toFixed(1)}%<br>
                Δ FP16: ${(m.delta_fp16 !== null ? (m.delta_fp16 >= 0 ? '+' : '') + m.delta_fp16.toFixed(1) : 'N/A')}%
            `);
        }

        // Label at FP16 point
        const fp16run = modelRuns.find(r => r.quantization === 'fp16');
        if (fp16run) {
            el(plot, 'text', {
                x: xScale('fp16'),
                y: yScale(fp16run.accuracy * 100) - 8,
                'text-anchor': 'middle',
                'font-size': '10px',
                fill: color,
                text: fp16run.short_name,
            });
        }
    }
}

// ─── Ladder chart init (static, not filter-driven) ───────────────────────────

function initLadderChart(containerId, models) {
    const container = document.getElementById(containerId);
    if (!container) return;
    const byBase = {};
    for (const m of models) {
        const base = baseOf(m.key);
        if (!byBase[base]) byBase[base] = [];
        byBase[base].push(m);
    }
    const extendedBases = BASE_MODELS.map(m => m.base).filter(b => (byBase[b] || []).length > 3);
    if (extendedBases.length === 0) return;
    const panels = el(container, 'div', { class: 'cissp-quant-panels' });
    const panelEl = el(panels, 'div', { class: 'cissp-quant-panel' });
    drawLadderPanel(container, panelEl, extendedBases, byBase);
    let _resizeTimer;
    new ResizeObserver(() => {
        clearTimeout(_resizeTimer);
        _resizeTimer = setTimeout(() => {
            panelEl.innerHTML = '';
            drawLadderPanel(container, panelEl, extendedBases, byBase);
        }, 100);
    }).observe(container);
}

// ─── Chart 4: Question Difficulty ────────────────────────────────────────────

class DifficultyChart {
    constructor(containerId, perQuestion, models) {
        this.el = document.getElementById(containerId);
        if (!this.el) return;
        this.perQuestion = perQuestion;
        this.models = models;
        document.addEventListener('modelfilter', (e) => {
            this.update(e.detail.selectedBases);
        });
        this._lastBases = new Set(BASE_MODELS.map(m => m.base));
        this.update(this._lastBases);
        let _resizeTimer;
        new ResizeObserver(() => {
            clearTimeout(_resizeTimer);
            _resizeTimer = setTimeout(() => this.update(this._lastBases), 100);
        }).observe(this.el);
    }

    update(selectedBases) {
        this._lastBases = selectedBases;
        const fp16Keys = this.models
            .filter(m => m.quantization === 'fp16' && selectedBases.has(baseOf(m.key)))
            .map(m => m.key);
        if (!this.perQuestion) return;
        if (fp16Keys.length === 0) { // every model struck: an empty chart, not the last one drawn
            this.el.querySelector('svg')?.remove();
            return;
        }

        // dist[k] = how many questions exactly k of the models got right
        const dist = new Array(fp16Keys.length + 1).fill(0);
        for (const q of this.perQuestion) {
            dist[fp16Keys.filter(k => q.results[k] === 1).length]++;
        }

        this._draw(dist);
    }

    _draw(dist) {
        const maxN = dist.length - 1;
        const margin = { top: 20, right: 20, bottom: 50, left: 60 };
        const width = this.el.clientWidth - margin.left - margin.right;
        const height = 320 - margin.top - margin.bottom;

        this.el.querySelector('svg')?.remove();
        const plot = addPlot(this.el, width, height, margin);

        const buckets = dist.map((_, bucket) => bucket); // 0..maxN
        const xScale = bandScale(buckets, [0, width], 0.1);
        const yScale = linearScale([0, Math.max(...dist) * 1.1], [height, 0]);

        function bucketColor(n) {
            const pct = maxN > 0 ? n / maxN : 0;
            if (pct <= 0.2) return '#ef4444';
            if (pct <= 0.45) return '#f97316';
            if (pct <= 0.7)  return '#eab308';
            return '#22c55e';
        }

        drawGrid(plot, yScale, 5, width);
        drawAxis(plot, 'bottom', xScale, {
            attrs: { transform: `translate(0,${height})` },
            tickValues: maxN > 8 ? buckets.filter(bucket => bucket % 2 === 0) : buckets,
        });
        drawAxis(plot, 'left', yScale, { tickCount: 5 });
        xAxisTitle(plot, `Models correct (out of ${maxN})`, width / 2, height + 42);
        yAxisTitle(plot, 'Number of questions', height / 2, -48);

        const total = dist.reduce((a, b) => a + b, 0);

        dist.forEach((count, bucket) => {
            const bar = el(plot, 'rect', {
                x: xScale(bucket),
                y: yScale(count),
                width: xScale.bandwidth,
                height: height - yScale(count),
                fill: bucketColor(bucket),
                rx: 2,
            });
            addTooltip(bar, () => {
                const pct = total > 0 ? ((count / total) * 100).toFixed(1) : 0;
                return `
                    <strong>${bucket} of ${maxN} models correct</strong><br>
                    Questions: ${count} (${pct}%)
                `;
            });
        });
    }
}

// ─── Chart 5: Agreement Matrix ────────────────────────────────────────────────

class AgreementMatrix {
    constructor(containerId, models) {
        this.el = document.getElementById(containerId);
        if (!this.el) return;
        this.models = models;
        document.addEventListener('modelfilter', (e) => {
            this._update(e.detail.selectedBases);
        });
        this._update(new Set(BASE_MODELS.map(m => m.base)));
        let _resizeTimer;
        new ResizeObserver(() => {
            clearTimeout(_resizeTimer);
            _resizeTimer = setTimeout(() => this._draw(this._fp16), 100);
        }).observe(this.el.parentElement || this.el);
    }

    _update(selectedBases) {
        const fp16 = this.models
            .filter(m => m.quantization === 'fp16' && selectedBases.has(baseOf(m.key)))
            .sort((a, b) => a.family.localeCompare(b.family) || a.key.localeCompare(b.key));
        this._fp16 = fp16;
        this._draw(fp16);
    }

    _draw(fp16Models) {
        if (!window.CISSP_AGREEMENT) return;
        if (fp16Models.length === 0) { // every model struck: an empty chart, not the last one drawn
            this.el.querySelector('svg')?.remove();
            return;
        }

        const keys = fp16Models.map(m => m.key);
        const n = keys.length;

        // Jaccard similarity from pre-computed agreement data
        const { wrong_counts, pairs } = window.CISSP_AGREEMENT;
        const matrix = [];
        for (let i = 0; i < n; i++) {
            matrix[i] = [];
            for (let j = 0; j < n; j++) {
                if (i === j) { matrix[i][j] = { jaccard: 1, inter: 0, union: 0 }; continue; }
                const ki = keys[i], kj = keys[j];
                const pairKey = ki < kj ? `${ki}|${kj}` : `${kj}|${ki}`;
                const inter = pairs[pairKey] ?? 0;
                const union = (wrong_counts[ki] ?? 0) + (wrong_counts[kj] ?? 0) - inter;
                matrix[i][j] = { jaccard: union > 0 ? inter / union : 0, inter, union };
            }
        }

        const margin = { top: 30, right: 80, bottom: 120, left: 160 };
        const cell = Math.max(22, Math.floor((this.el.clientWidth - margin.left - margin.right) / n));
        const width = cell * n;
        const height = cell * n;

        this.el.querySelector('svg')?.remove();
        const plot = addPlot(this.el, width, height, margin);

        const shade = sequentialColor(blues, [0, 1]);

        // Row labels
        fp16Models.forEach((m, i) => {
            el(plot, 'text', {
                class: 'row-label',
                x: -6,
                y: i * cell + cell / 2 + 4,
                'text-anchor': 'end',
                'font-size': '11px',
                fill: FAMILY_COLORS[m.family] || '#333',
                text: m.short_name,
            });
        });

        // Col labels
        fp16Models.forEach((m, i) => {
            el(plot, 'text', {
                class: 'col-label',
                transform: `translate(${i * cell + cell / 2 + 4},${height + 8}) rotate(45)`,
                'text-anchor': 'start',
                'font-size': '11px',
                fill: FAMILY_COLORS[m.family] || '#333',
                text: m.short_name,
            });
        });

        // Cells
        for (let i = 0; i < n; i++) {
            matrix[i].forEach((pair, j) => {
                const rect = el(plot, 'rect', {
                    x: j * cell,
                    y: i * cell,
                    width: cell - 1,
                    height: cell - 1,
                    rx: 1,
                    fill: rgb(shade(pair.jaccard)),
                });
                addTooltip(rect, () => i === j
                    ? `<strong>${fp16Models[i].display_name}</strong><br>Self`
                    : `
                        <strong>${fp16Models[i].short_name}</strong> vs <strong>${fp16Models[j].short_name}</strong><br>
                        Jaccard: ${(pair.jaccard * 100).toFixed(1)}%<br>
                        Agreed on wrong answer: ${pair.inter} questions<br>
                        Total wrong (either): ${pair.union}
                    `);
            });

            // Cell text for diagonal
            el(plot, 'text', {
                x: i * cell + cell / 2,
                y: i * cell + cell / 2 + 4,
                'text-anchor': 'middle',
                'font-size': '9px',
                fill: '#fff',
                text: '1.0',
            });
        }

        // Color legend
        const legendW = 120;
        const legendX = width / 2 - legendW / 2;
        const legendY = height + 80;

        const grad = el(el(plot, 'defs'), 'linearGradient', { id: 'agreement-grad' });
        for (let i = 0; i <= 10; i++) {
            el(grad, 'stop', { offset: (i * 10) + '%', 'stop-color': rgb(shade(i / 10)) });
        }
        el(plot, 'rect', { x: legendX, y: legendY, width: legendW, height: 10, fill: 'url(#agreement-grad)' });

        const legendText = { 'font-size': '10px', style: { fill: 'var(--color-text-muted)' } };
        el(plot, 'text', { x: legendX, y: legendY + 22, ...legendText, text: '0%' });
        el(plot, 'text', { x: legendX + legendW, y: legendY + 22, 'text-anchor': 'end', ...legendText, text: '100%' });
        el(plot, 'text', {
            x: legendX + legendW / 2, y: legendY - 4, 'text-anchor': 'middle', ...legendText,
            text: 'Jaccard similarity (wrong-answer sets)',
        });
    }
}

// ─── Sortable Tables ─────────────────────────────────────────────────────────

function familyForText(text) {
    const t = text.toLowerCase();
    if (t.includes('gemma 3n') || t.includes('gemma3n') || t.includes('g3n')) return 'Gemma 3n';
    if (t.includes('gemma')) return 'Gemma';
    if (t.includes('llama')) return 'Llama';
    if (t.includes('qwen')) return 'Qwen';
    if (t.includes('ministral') || t.includes('mistral')) return 'Mistral';
    if (t.includes('deepseek'))                    return 'DeepSeek';
    if (t.includes('phi-4') || t.includes('phi4')) return 'Phi';
    if (t.includes('smollm'))                      return 'SmolLM';
    return null;
}

/** Make every header cell of a table clickable, with a sort arrow; returns the header cells. */
function addSortHeaders(table, onClick) {
    const ths = [...table.querySelectorAll('thead th')];
    ths.forEach((th, ci) => {
        th.classList.add('cissp-th-sortable');
        el(th, 'span', { class: 'cissp-sort-ind', text: ' ⇅' });
        th.addEventListener('click', () => onClick(ci));
    });
    return ths;
}

function showSortArrows(ths, sortCol, sortAsc) {
    ths.forEach((th, ci) => {
        th.querySelector('.cissp-sort-ind').textContent =
            ci === sortCol ? (sortAsc ? ' ▲' : ' ▼') : ' ⇅';
    });
}

// Sorts a table written in the page's HTML by reordering its <tr> elements, so each
// row keeps its data-base, click handler and struck state wherever it ends up.
function makeSortable(tableId) {
    const table = document.getElementById(tableId);
    if (!table) return;
    const tbody = table.querySelector('tbody');

    // Rows in the page's order (the unsorted state), with each cell's sort value
    const rows = [...tbody.querySelectorAll('tr')].map(tr => {
        const tds = [...tr.querySelectorAll('td')];
        const vals = tds.map(td => {
            const n = parseFloat(td.textContent.replace(/[%+, ]/g, ''));
            return isNaN(n) ? td.textContent.trim() : n;
        });
        // Family color dot on model name (col 0)
        const family = tds[0] && familyForText(tds[0].textContent.trim());
        if (family) tds[0].prepend(familyDot(family));
        return { tr, vals };
    });

    let sortCol = -1, sortAsc = true;

    const ths = addSortHeaders(table, ci => {
        if (sortCol === ci) {
            if (sortAsc) { sortAsc = false; }
            else { sortCol = -1; }
        } else {
            sortCol = ci;
            sortAsc = true;
        }
        render();
    });

    function render() {
        showSortArrows(ths, sortCol, sortAsc);

        const sorted = [...rows];
        if (sortCol >= 0) {
            sorted.sort((a, b) => {
                const va = a.vals[sortCol], vb = b.vals[sortCol];
                const cmp = (typeof va === 'number' && typeof vb === 'number')
                    ? va - vb : String(va).localeCompare(String(vb));
                return sortAsc ? cmp : -cmp;
            });
        }
        tbody.append(...sorted.map(row => row.tr)); // appending an attached row moves it
    }

    render();
}

// The models the row filter keeps (null until a row is struck: all of them). The two
// tables below rebuild their rows on every sort or pill click, so each of their
// renders ends by applying it again.
let tableFilter = null;

function filterTableRows(selectedBases = tableFilter) {
    if (!selectedBases) return;
    tableFilter = selectedBases;
    const selectedFamilies = new Set(
        [...selectedBases]
            .map(base => BASE_MODELS.find(m => m.base === base)?.family)
            .filter(Boolean)
    );
    const tableIds = ['cissp-table-baseline', 'cissp-table-quant'];
    for (const id of tableIds) {
        const table = document.getElementById(id);
        if (!table) continue;
        table.querySelectorAll('tbody tr').forEach(tr => {
            if (tr.dataset.base) {
                tr.style.display = selectedBases.has(tr.dataset.base) ? '' : 'none';
            } else {
                const text = tr.querySelector('td')?.textContent || '';
                const family = familyForText(text);
                tr.style.display = (!family || selectedFamilies.has(family)) ? '' : 'none';
            }
        });
    }
}

function initModelTableFilter() {
    const table = document.getElementById('cissp-table-models');
    if (!table) return;
    const selectedBases = new Set(BASE_MODELS.map(m => m.base));
    table.querySelectorAll('tbody tr').forEach(tr => {
        const base = tr.dataset.base;
        if (!base) return;
        tr.addEventListener('click', () => {
            if (selectedBases.has(base)) selectedBases.delete(base);
            else selectedBases.add(base);
            tr.classList.toggle('cissp-struck', !selectedBases.has(base));
            document.dispatchEvent(new CustomEvent('modelfilter', {
                detail: { selectedBases: new Set(selectedBases) }
            }));
        });
    });
}

function initFilterBadge() {
    const badge = document.getElementById('cissp-filter-badge');
    const countEl = document.getElementById('cissp-filter-badge-count');
    const table = document.getElementById('cissp-table-models');
    if (!badge || !table) return;

    const total = BASE_MODELS.length;
    let tableVisible = true;
    let selectedCount = total;

    const obs = new IntersectionObserver(entries => {
        tableVisible = entries[0].isIntersecting;
        updateBadge();
    }, { threshold: 0 });
    obs.observe(table);

    document.addEventListener('modelfilter', e => {
        selectedCount = e.detail.selectedBases.size;
        updateBadge();
    });

    function updateBadge() {
        const isFiltered = selectedCount < total;
        const show = isFiltered && !tableVisible;
        badge.hidden = !show;
        if (show) countEl.textContent = `${selectedCount} / ${total} models`;
    }
}

function initBaselineQuant(tableId, models) {
    const table = document.getElementById(tableId);
    if (!table) return;

    const LEVELS = [
        { value: 'fp16',   label: 'FP16'   },
        { value: 'q8_0',   label: 'Q8_0'   },
        { value: 'q4_K_M', label: 'Q4_K_M' },
    ];
    const TOTAL_Q = 1303;
    const ACTIVE_BG     = 'oklch(60% 0.17 155)';
    const ACTIVE_BORDER = 'oklch(55% 0.17 155)';

    // Index CISSP_MODELS by base key + quantization
    const byBase = {};
    models.forEach(m => {
        const base = baseOf(m.key);
        if (!byBase[base]) byBase[base] = {};
        byBase[base][m.quantization] = m;
    });

    function modelStats(m) {
        if (!m) return null;
        return {
            acc:          m.accuracy * 100,
            correct:      Math.round(m.accuracy * TOTAL_Q),
            tokensPerSec: m.avg_tokens_per_sec,
            wallTime:     m.wall_time_min,
            vramGb:       m.peak_vram_mb != null ? m.peak_vram_mb / 1024 : null,
        };
    }

    function fmtParams(m) {
        if (!m) return '';
        if (m.params_total !== m.params_eff) {
            return m.params_total + 'B/' + m.params_eff + 'B*';
        }
        return m.params_eff + 'B';
    }

    // Build row data from BASE_MODELS + CISSP_MODELS
    const rows = BASE_MODELS
        .map(bm => {
            const entry = byBase[bm.base];
            if (!entry?.fp16) return null;
            return {
                base:    bm.base,
                name:    entry.fp16.display_name,
                family:  bm.family,
                params:  fmtParams(entry.fp16),
                quant: {
                    fp16:   modelStats(entry.fp16),
                    q8_0:   modelStats(entry.q8_0),
                    q4_K_M: modelStats(entry.q4_K_M),
                },
            };
        })
        .filter(Boolean);

    // Rows are shaded red → green over the range of FP16 accuracies
    const [accMin, accMax] = extent(rows.map(r => r.quant.fp16?.acc ?? 0));
    const rowColor = sequentialColor(redYellowGreen, [accMin, accMax]);

    let currentLevel = 'fp16';
    let sortCol = -1, sortAsc = true;

    // Build pill selector and insert above the table-responsive wrapper
    const selWrap = el(null, 'div', { class: 'cissp-baseline-quant-sel' });
    el(selWrap, 'span', { class: 'cissp-quant-label', text: 'Precision:' });
    const pillsRow = el(selWrap, 'div', { class: 'cissp-pills' });
    const pillEls = {};
    const showLevel = () => {
        for (const [value, pill] of Object.entries(pillEls)) {
            const on = value === currentLevel;
            pill.classList.toggle('active', on);
            pill.style.background  = on ? ACTIVE_BG     : 'transparent';
            pill.style.borderColor = on ? ACTIVE_BORDER : 'var(--color-chip-border)';
        }
    };
    for (const lv of LEVELS) {
        pillEls[lv.value] = el(pillsRow, 'button', {
            class: 'cissp-pill',
            text: lv.label,
            on: {
                click: () => {
                    currentLevel = lv.value;
                    showLevel();
                    sortCol = -1; sortAsc = true;
                    render();
                },
            },
        });
    }
    showLevel();
    table.closest('.table-responsive').before(selWrap);

    // Sortable column headers
    const COL_KEYS = ['name', 'params', 'acc', 'correct', 'vramGb', 'tokensPerSec', 'wallTime'];
    const ths = addSortHeaders(table, ci => {
        if (sortCol === ci) { if (sortAsc) sortAsc = false; else sortCol = -1; }
        else { sortCol = ci; sortAsc = true; }
        render();
    });

    function getCellVal(row, ci) {
        const key = COL_KEYS[ci];
        if (key === 'name' || key === 'params') return row[key];
        const q = row.quant[currentLevel];
        return q?.[key] ?? null;
    }

    const tbody = table.querySelector('tbody');

    function render() {
        showSortArrows(ths, sortCol, sortAsc);

        const sorted = [...rows];
        if (sortCol >= 0) {
            sorted.sort((a, b) => {
                const va = getCellVal(a, sortCol), vb = getCellVal(b, sortCol);
                if (va == null && vb == null) return 0;
                if (va == null) return 1;
                if (vb == null) return -1;
                const cmp = (typeof va === 'number' && typeof vb === 'number')
                    ? va - vb : String(va).localeCompare(String(vb));
                return sortAsc ? cmp : -cmp;
            });
        } else {
            sorted.sort((a, b) => (b.quant[currentLevel]?.acc ?? 0) - (a.quant[currentLevel]?.acc ?? 0));
        }

        tbody.innerHTML = '';
        for (const r of sorted) {
            const q = r.quant[currentLevel]; // undefined if the model wasn't run at this level
            const tr = el(tbody, 'tr', { 'data-base': r.base });

            el(tr, 'td').append(familyDot(r.family), r.name);
            el(tr, 'td', { text: r.params });
            el(tr, 'td', { text: q ? q.acc.toFixed(1) + '%' : '—' });
            el(tr, 'td', { text: q ? q.correct.toLocaleString() : '—' });
            el(tr, 'td', { text: q?.vramGb != null ? q.vramGb.toFixed(1) : '—' });
            el(tr, 'td', { text: q ? q.tokensPerSec.toFixed(1) : '—' });
            el(tr, 'td', { text: q ? q.wallTime.toFixed(1) : '—' });

            // Row shading by accuracy
            tr.style.backgroundColor = rgb(rowColor(q?.acc ?? accMin), 0.2);
        }
        filterTableRows();
    }

    render();
}

function initQuantDeltaTable(tableId, models) {
    const table = document.getElementById(tableId);
    if (!table) return;

    const byBase = {};
    models.forEach(m => {
        const base = baseOf(m.key);
        if (!byBase[base]) byBase[base] = {};
        byBase[base][m.quantization] = m;
    });

    // Cell colours: red for worse than FP16, green for better
    const accColor  = divergingColor(redYellowGreen, [-5, 0, 5]);
    const tokColor  = divergingColor(redYellowGreen, [-40, 0, 40]);
    // Negative VRAM delta = less VRAM = good = green
    const vramColor = divergingColor(redYellowGreen, [2000, 0, -12000]);

    function fmtDelta(val, decimals, suffix) {
        const sign = val > 0 ? '+' : '';
        return `${sign}${val.toFixed(decimals)}${suffix}`;
    }

    const rowData = BASE_MODELS
        .map(bm => {
            const entry = byBase[bm.base];
            if (!entry?.fp16) return null;
            const fp16 = entry.fp16;
            const q8   = entry.q8_0;
            const q4   = entry.q4_K_M;
            return {
                base:    bm.base,
                name:    bm.name,
                family:  bm.family,
                fp16Acc: fp16.accuracy * 100,
                accQ8:   q8  ? (q8.accuracy  - fp16.accuracy)  * 100 : null,
                accQ4:   q4  ? (q4.accuracy  - fp16.accuracy)  * 100 : null,
                tokQ8:   q8  ? q8.avg_tokens_per_sec  - fp16.avg_tokens_per_sec  : null,
                tokQ4:   q4  ? q4.avg_tokens_per_sec  - fp16.avg_tokens_per_sec  : null,
                vramQ8:  (q8  && fp16.peak_vram_mb && q8.peak_vram_mb)  ? q8.peak_vram_mb  - fp16.peak_vram_mb  : null,
                vramQ4:  (q4  && fp16.peak_vram_mb && q4.peak_vram_mb)  ? q4.peak_vram_mb  - fp16.peak_vram_mb  : null,
            };
        })
        .filter(Boolean)
        .sort((a, b) => b.fp16Acc - a.fp16Acc);

    const COL_KEYS = ['name', 'accQ8', 'accQ4', 'tokQ8', 'tokQ4', 'vramQ8', 'vramQ4'];
    let sortCol = -1, sortAsc = true;

    const ths = addSortHeaders(table, ci => {
        if (sortCol === ci) sortAsc = !sortAsc;
        else { sortCol = ci; sortAsc = true; }
        render();
    });

    const tbody = table.querySelector('tbody');

    function render() {
        showSortArrows(ths, sortCol, sortAsc);

        const sorted = [...rowData];
        if (sortCol >= 0) {
            const key = COL_KEYS[sortCol];
            sorted.sort((a, b) => {
                const va = a[key], vb = b[key];
                if (va == null && vb == null) return 0;
                if (va == null) return 1;
                if (vb == null) return -1;
                const cmp = typeof va === 'number' ? va - vb : String(va).localeCompare(String(vb));
                return sortAsc ? cmp : -cmp;
            });
        }

        tbody.innerHTML = '';
        for (const d of sorted) {
            const tr = el(tbody, 'tr', { 'data-base': d.base });
            el(tr, 'td').append(familyDot(d.family), d.name);

            const deltaCells = [
                { val: d.accQ8,  fmt: v => fmtDelta(v, 1, 'pp'), color: accColor  },
                { val: d.accQ4,  fmt: v => fmtDelta(v, 1, 'pp'), color: accColor  },
                { val: d.tokQ8,  fmt: v => fmtDelta(v, 1, ''),   color: tokColor  },
                { val: d.tokQ4,  fmt: v => fmtDelta(v, 1, ''),   color: tokColor  },
                { val: d.vramQ8, fmt: v => fmtDelta(v / 1024, 1, ' GB'), color: vramColor },
                { val: d.vramQ4, fmt: v => fmtDelta(v / 1024, 1, ' GB'), color: vramColor },
            ];
            for (const { val, fmt, color } of deltaCells) {
                const td = el(tr, 'td', { text: val != null ? fmt(val) : '—' });
                if (val != null) td.style.backgroundColor = rgb(color(val), 0.35);
            }
        }
        filterTableRows();
    }

    render();
}

function initTables(models) {
    makeSortable('cissp-table-models');
    initBaselineQuant('cissp-table-baseline', models);
    initQuantDeltaTable('cissp-table-quant', models);

    document.addEventListener('modelfilter', (e) => {
        filterTableRows(e.detail.selectedBases);
    });
}

// ─── Main init ───────────────────────────────────────────────────────────────

function init() {
    if (typeof window.CISSP_MODELS === 'undefined' || typeof window.CISSP_PER_QUESTION === 'undefined') {
        console.warn('CISSP chart data not available. Skipping chart initialization.');
        return;
    }

    const models = window.CISSP_MODELS;
    const perQuestion = window.CISSP_PER_QUESTION;

    // Enrich models with computed fields
    const fp16Map = {};
    for (const m of models) {
        if (m.quantization === 'fp16') fp16Map[m.key.replace(/-fp16$/, '')] = m.accuracy;
    }

    for (const m of models) {
        // Remap 'Other' family to specific families
        if (m.family === 'Other') {
            if (m.key.startsWith('deepseek'))  m.family = 'DeepSeek';
            else if (m.key.startsWith('phi4')) m.family = 'Phi';
            else if (m.key.startsWith('smollm')) m.family = 'SmolLM';
        }

        m.wall_time_min = m.total_time_sec / 60;
        const base = baseOf(m.key);
        m.delta_fp16 = fp16Map[base] !== undefined
            ? (m.accuracy - fp16Map[base]) * 100
            : null;
    }

    // Init charts
    new ScatterChart('cissp-scatter', models);
    new HeatmapChart('cissp-heatmap', models);
    new QuantChart('cissp-quant', models);
    initLadderChart('cissp-quant-ladder', models);
    new DifficultyChart('cissp-difficulty', perQuestion, models);
    new AgreementMatrix('cissp-agreement', models);
    initTables(models);
    initModelTableFilter();
    initFilterBadge();
}

if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
} else {
    init();
}
