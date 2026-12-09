// Colour-scheme toggle (#15): one sun/moon button. The page follows the OS
// until the visitor clicks; a click switches to the other scheme and remembers
// it in localStorage (applied before first paint by the inline script in
// top.php). Switching back to what the OS prefers clears the choice, so the
// site follows the OS again. No separate "automatic" state to explain.

const root = document.documentElement;
const osDark = window.matchMedia('(prefers-color-scheme: dark)');

const osScheme = () => (osDark.matches ? 'dark' : 'light');
const effective = () => root.dataset.theme || osScheme();

function updateLabels() {
    const label = effective() === 'dark' ? 'Switch to light mode' : 'Switch to dark mode';
    document.querySelectorAll('.theme-toggle').forEach(button => {
        button.setAttribute('aria-label', label);
        button.title = label;
    });
}

function choose(scheme) {
    try {
        if (scheme === osScheme()) {
            delete root.dataset.theme; // matches the OS: follow it again
            localStorage.removeItem('theme');
        } else {
            root.dataset.theme = scheme;
            localStorage.setItem('theme', scheme);
        }
    } catch {
        // Storage blocked (private mode etc.): applies to this page only
        root.dataset.theme = scheme;
    }
    updateLabels();
}

updateLabels();
osDark.addEventListener('change', updateLabels);

document.addEventListener('click', event => {
    if (event.target.closest('.theme-toggle')) {
        choose(effective() === 'dark' ? 'light' : 'dark');
    }
});
