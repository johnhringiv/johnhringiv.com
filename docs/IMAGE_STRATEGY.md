# Image Strategy Documentation

## Overview

This project implements a build-time image optimization strategy that pre-generates all responsive image sizes during Docker build, eliminating the need for runtime image processing and the VIPS dependency in production.

## Key Benefits

- **Reduced container size**: ~40MB saved by removing VIPS from runtime container
- **Better performance**: No runtime image processing overhead
- **Modern formats**: AVIF for responsive images (70-80% smaller than JPEG)
- **Progressive enhancement**: Original images as fallback for older browsers

## Image Processing Pipeline

### 1. Build Time (Docker)

During `docker build`, the script `scripts/generate_images_build.py` (libvips via `pyvips`):

- Finds images in `www/generated/site.db` (research/press images, blog post OG images and `blog_image`s), `c.img(...)` calls in `server/templates/`, and the `og_image` of each `PageInfo::website(...)` in `server/src/pages.rs`
- Reads the width presets, OG size and output directory from the constants in `server/src/render.rs`, so build and runtime can't drift
- Generates AVIF versions at predefined widths (400w, 600w, 800w, 1200w, 1600w, 2400w)
- Creates Open Graph images at 1200x630 (keeping original format for social media compatibility)
- Stores all generated images in `/app/www/generated/`

### 2. Runtime

The server (`responsive_image()` and `og_image_path()` in `server/src/render.rs`):

- Serves pre-generated AVIF images via srcset
- Falls back to original images for browsers without AVIF support
- Includes original images in srcset when they fall between generated sizes

## Image Formats

### Responsive Images (AVIF)

- **Format**: AVIF
- **Quality settings**:
  - 400w and below: 94% quality
  - 400w-1600w: 92% quality  
  - 1600w+: 90% quality
- **Compression**: 70-80% smaller than JPEG at comparable visual quality
- **Usage**: All responsive images in srcset

### Open Graph Images  

- **Format**: Original (JPEG/PNG)
- **Dimensions**: Fit within 1200x630 while maintaining aspect ratio
- **Quality**: 85% for JPEG
- **Reason**: Social platforms don't support AVIF

### Original Images (Fallback)

- **Purpose**: Fallback for browsers without AVIF support
- **Usage**:
  - `src` attribute (fallback)
  - Added to srcset when size falls between generated widths
  - Example: 1143px original included at "1143w" between 800w and 1200w AVIF

## Implementation Details

### Template Helper

```html
<!-- Responsive image with srcset: c.img(src, preset, alt, class, sizes, style) -->
{{ c.img("/img/photo.jpg", "standard", "Description", "img-fluid", "(min-width: 768px) 50vw, 100vw", "") }}
```

- `sizes` is one string; its parts are joined by `", "`. Empty means `100vw`
- `style` is an optional inline style (`""` for none)
- Use string literals for the source path and preset: the build script finds images by matching `c.img("<path>", "<preset>"` in the templates

Open Graph images need no helper: set `og_image` on the post in `data/blog_posts.toml` (or in `PageInfo::website(...)` in `server/src/pages.rs`), and `PageInfo` emits the pre-generated `/generated/og_images/<name>_1200x630.<ext>` path (`og_image_path()`).

### Sizes Attribute for Bootstrap Grid

The sizes attribute should match Bootstrap column widths for optimal image selection:

```text
Bootstrap column width mappings (768px = md breakpoint)
col-md-3  →  "(min-width: 768px) 25vw, 100vw"   25% width
col-md-4  →  "(min-width: 768px) 33vw, 100vw"   33% width
col-md-5  →  "(min-width: 768px) 42vw, 100vw"   42% width
col-md-6  →  "(min-width: 768px) 50vw, 100vw"   50% width
col-md-8  →  "(min-width: 768px) 67vw, 100vw"   67% width
```

```html
<!-- col-md-5 -->
{{ c.img("/img/x.jpg", "column", "Alt text", "img-fluid", "(min-width: 768px) 42vw, 100vw", "") }}
<!-- col-md-6 -->
{{ c.img("/img/x.png", "standard", "Alt text", "img-fluid", "(min-width: 768px) 50vw, 100vw", "") }}
```

**Key Points:**

- `768px` corresponds to Bootstrap's `md` breakpoint
- Below 768px: images are full-width (`100vw`) as columns stack
- Above 768px: images match their column percentage of viewport width
- Helps browser select appropriately sized images from srcset

**Known Limitation:**

- Current sizes attributes assume columns take full viewport width percentages
- Doesn't account for Bootstrap container margins that center content
- On wide screens, actual image width is smaller than calculated viewport percentage
- This results in slightly oversized images being selected, which is acceptable
- Alternative would be complex breakpoint-specific calculations accounting for container max-widths

### Interactive Features

#### Image Modal System

Images with the `image-modal-content` class enable click-to-zoom functionality:

- Click image to open full-size version in modal overlay
- Modal displays `img.src` (already full-resolution) by default
- Optional `data-modal-src` attribute can specify different modal image
- Preloading on hover improves performance
- Implemented via lightweight JavaScript without dependencies
- No additional classes needed since `img.src` serves the original image

#### Zoom-Aware Image Swapping

Automatic high-resolution image swapping when users zoom:

- **Mobile**: Detects pinch zoom via Visual Viewport API (scale ≥ 1.1x)
- **Desktop**: Detects Ctrl+wheel and Ctrl+Plus zoom gestures
- **Behavior**: One-way upgrade from responsive to original high-res images
- **Optimization**: Only swaps images currently visible in viewport
- **Performance**: Never downgrades back to responsive versions
- **Implementation**: `zoom_detection.js` loaded globally via footer
- **Trigger**: Removes `srcset` and forces original `src` on zoom detection
- **Visual feedback**: Adds `zoomed-high-res` class for potential CSS styling

This ensures users get crisp, full-resolution images during zoom operations without manually implementing fallbacks for each responsive image.

### Width Presets

- `standard`: [400, 600, 800, 1200, 1600, 2400]
- `hero`: [576, 768, 1200, 1920, 2880, 3840]
- `column`: [400, 600, 800, 1200]
- `thumbnail`: [200, 400, 600]

### Directory Structure

```text
www/
├── img/                    # Original images
│   ├── blog/
│   └── abstracts/
└── generated/             # Build-time generated images
    └── img/
        ├── blog/
        │   ├── image_400w.avif
        │   ├── image_600w.avif
        │   └── image_1200x630.jpg  # OG image
        └── abstracts/
```

## Docker Build Process

### Dependencies (Build Stage)

```dockerfile
RUN apk --no-cache add python3 vips vips-heif libheif-aom inkscape
COPY --from=ghcr.io/astral-sh/uv:0.11.26 /uv /usr/local/bin/uv
COPY pyproject.toml uv.lock ./
RUN uv sync --frozen --no-dev --no-cache   # pyvips + cffi, hash-checked from uv.lock
```

### Image Generation

```dockerfile
# Pre-generate all responsive image sizes
RUN python3 scripts/generate_images_build.py
```

### Runtime Container

- No VIPS dependency
- Only serves pre-generated images
- `FROM scratch`: just the Rust server binary and the files it serves

## Browser Support

### Modern Browsers (AVIF Support)

- Chrome 85+
- Firefox 93+
- Safari 16+ (macOS 13+)
- Receive highly optimized AVIF images

### Legacy Browsers

- Automatically receive original JPEG/PNG via `src` fallback
- Full functionality maintained

## Performance Metrics

### File Size Comparisons

- **Original JPEG**: 1.18 MB (self_pic.jpg)
- **400w AVIF**: 28 KB (97.6% reduction)
- **800w AVIF**: 97 KB (91.8% reduction)
- **1200w AVIF**: 266 KB (77.4% reduction)

### Size Scaling

- 1200w → 1600w: ~25-45% size increase
- Getting 78% more pixels for 25-45% more file size

## Best Practices

### Adding New Images

1. Place original in appropriate `www/img/` subdirectory
2. Use `{{ c.img(...) }}` in the page template, or set it as an `og_image`
3. Rebuild Docker image to generate sizes
4. Verify srcset in browser DevTools

### Image Guidelines

- **Photos**: Use JPEG originals
- **Screenshots**: Use PNG for text clarity
- **Graphics**: Use PNG for transparency
- **OG Images**: Design at 1200x630 or larger

### Quality Considerations

- Text-heavy screenshots benefit from higher quality settings
- Current settings (92-94%) optimized for text clarity
- Natural photos can use lower quality (85-90%)

## Troubleshooting

### Images Not Generating

1. Check script output during Docker build
2. Verify pyvips loads: `python3 -c "import pyvips; print(pyvips.version(0), pyvips.version(1))"`
3. Ensure source images exist in `www/img/`

### Srcset Not Working

1. Check browser AVIF support
2. Verify generated files exist in container
3. Check console for 404 errors

### Soft/Blurry Images

- Increase quality settings in `generate_images_build.py`
- Current: 92% base, 94% small, 90% large
- Consider using PNG for text-heavy images

## Future Considerations

### Potential Optimizations

- WebP fallback for better legacy browser support
- Dynamic quality based on image content analysis
- Lazy generation for rarely accessed images
- CDN integration for generated images

### Format Migration

- Monitor JPEG XL adoption
- Consider WebP as intermediate format
- Evaluate AVIF encoder improvements
