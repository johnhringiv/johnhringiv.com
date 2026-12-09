<!-- Image lightbox: native <dialog> (#9). showModal() gives Esc to close, a focus
     trap, an inert page behind it, top-layer stacking and focus restore. -->
<dialog class="image-modal-popup" aria-label="Enlarged image">
    <button type="button" class="image-modal-close" aria-label="Close">&times;</button>
    <div class="wrapper">
        <img src="data:," alt="">
        <p class="description"></p>
    </div>
</dialog>
