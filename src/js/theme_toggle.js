// Colour-scheme toggle (#15): cycles automatic -> light -> dark. "Automatic"
// removes [data-theme] so color-scheme follows the OS; light/dark pin it and are
// remembered in localStorage (applied before first paint by the inline script
// in top.php).

const root = document.documentElement;
const ORDER = ['auto', 'light', 'dark'];
const LABELS = {
    auto: 'Color scheme: automatic (follows your system)',
    light: 'Color scheme: light',
    dark: 'Color scheme: dark',
};

const current = () => root.dataset.theme || 'auto';

function apply(theme) {
    try {
        if (theme === 'auto') {
            delete root.dataset.theme;
            localStorage.removeItem('theme');
        } else {
            root.dataset.theme = theme;
            localStorage.setItem('theme', theme);
        }
    } catch {
        // Storage blocked (private mode etc.): the choice just isn't remembered
    }
    document.querySelectorAll('.theme-toggle').forEach(button => {
        button.setAttribute('aria-label', LABELS[theme]);
        button.title = LABELS[theme];
    });
}

apply(current());

document.addEventListener('click', event => {
    if (event.target.closest('.theme-toggle')) {
        apply(ORDER[(ORDER.indexOf(current()) + 1) % ORDER.length]);
    }
});
