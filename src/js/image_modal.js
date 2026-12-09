// Image lightbox on a native <dialog> (#9). The browser handles Esc, the focus
// trap, inertness of the page behind and focus restore; CSS handles the scroll
// lock (html:has(dialog[open])) and the open/close animation.

const dialog = document.querySelector('dialog.image-modal-popup');

if (dialog) {
    const modalImg = dialog.querySelector('img');
    const description = dialog.querySelector('.description');

    // Any click inside the open lightbox (image, backdrop or close button) closes it
    dialog.addEventListener('click', () => dialog.close());

    // Track which images have been preloaded to avoid redundant fetches
    const preloadedImages = new WeakSet();

    // All images inside .image-modal-content, or images with the class directly
    document.querySelectorAll('.image-modal-content img, img.image-modal-content').forEach(img => {
        // Preload the full-size image on hover (only once per image)
        img.addEventListener('mouseenter', () => {
            if (!preloadedImages.has(img)) {
                new Image().src = img.dataset.modalSrc || img.src;
                preloadedImages.add(img);
            }
        });

        img.addEventListener('click', e => {
            e.stopPropagation();
            // data-modal-src can name a different (larger) image than the one shown
            modalImg.src = img.dataset.modalSrc || img.src;
            modalImg.alt = img.alt;
            description.textContent = img.dataset.description ?? '';
            dialog.showModal();
        });
    });
}
