// Mobile navbar toggle (#10). CSS animates the open/close (grid-template-rows
// 0fr -> 1fr), so all the script does is flip .show and aria-expanded.

function setOpen(toggler, open) {
    const target = document.getElementById(toggler.getAttribute('aria-controls'));
    if (!target) return;
    target.classList.toggle('show', open);
    toggler.setAttribute('aria-expanded', String(open));
}

document.addEventListener('click', event => {
    const toggler = event.target.closest('.navbar-toggler');
    if (toggler) {
        setOpen(toggler, toggler.getAttribute('aria-expanded') !== 'true');
        return;
    }

    // Close the menu when a nav link is followed (mobile UX)
    if (event.target.closest('a.nav-link')) {
        document.querySelectorAll('.navbar-toggler[aria-expanded="true"]').forEach(t => setOpen(t, false));
    }
});
