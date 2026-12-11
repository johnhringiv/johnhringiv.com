#!/usr/bin/env python3
"""Build-time image generation: pre-generates every responsive AVIF size and every
Open Graph image so the runtime image never needs libvips.

Run from the project root (the Docker build does this automatically):

    python3 scripts/generate_images_build.py

Needs libvips (8.15+, for the `keep` save option) with AVIF support and the `pyvips`
binding, plus Inkscape for SVG Open Graph sources. Image discovery reads
www/generated/site.db, so run scripts/build_db.py first.

Output filenames, sizes and presets must match what the server (server/src/render.rs)
looks up at runtime, so the constants below are read from that file rather than copied.
"""

import os
import re
import sqlite3
import subprocess
import sys
from glob import glob

import pyvips

DOC_ROOT = os.path.realpath("www")
RENDER_RS = os.path.realpath(os.path.join("server", "src", "render.rs"))

# AV1 encoder for AVIF output. libheif picks one by plugin priority when several are
# installed; pin it so adding a plugin package can't silently change the output.
AVIF_ENCODER = "aom"

# Metadata to keep in saved images: only the ICC color profile. EXIF/XMP/IPTC (camera
# serials, photographer, edit history) are dropped. The profile must stay: some sources
# are Adobe RGB or Display P3, and without their profile browsers would render them as
# sRGB with shifted colors. ("keep" replaced the deprecated "strip" in libvips 8.15.)
KEEP = "icc"


def load_resizer_constants(path):
    """Read OG_WIDTH, OG_HEIGHT, IMAGE_CACHE_DIR and RESPONSIVE_WIDTHS from render.rs."""
    with open(path, encoding="utf-8") as f:
        src = f.read()

    def const(name, pattern):
        m = re.search(r"const\s+" + name + r":\s*[^=]+=\s*" + pattern + r"\s*;", src)
        if not m:
            sys.exit(f"ERROR: could not find const {name} in {path}")
        return m.group(1)

    og_width = int(const("OG_WIDTH", r"(\d+)"))
    og_height = int(const("OG_HEIGHT", r"(\d+)"))
    cache_dir = const("IMAGE_CACHE_DIR", r'"([^"]+)"')
    block = re.search(r"const\s+RESPONSIVE_WIDTHS[^=]*=\s*\[(.*?)\];", src, re.DOTALL)
    presets = {
        name: [int(w) for w in re.findall(r"\d+", widths)]
        for name, widths in re.findall(r'\("(\w+)",\s*&\[([^\]]*)\]\)', block.group(1) if block else "")
    }
    if not presets:
        sys.exit(f"ERROR: could not parse RESPONSIVE_WIDTHS in {path}")
    return og_width, og_height, cache_dir, presets


OG_WIDTH, OG_HEIGHT, IMAGE_CACHE_DIR, RESPONSIVE_WIDTHS = load_resizer_constants(RENDER_RS)


def split_name(source_path):
    """(filename-without-extension, extension) like PHP's pathinfo()."""
    base = os.path.basename(source_path)
    stem, dot, ext = base.rpartition(".")
    return (stem, ext) if dot else (base, None)


def mtime(path):
    # Whole seconds, matching PHP's filemtime() that the old script compared with.
    return int(os.stat(path).st_mtime)


def is_fresh(cache_path, source_path):
    return os.path.exists(cache_path) and mtime(cache_path) >= mtime(source_path)


def resize_og(source_path, width=OG_WIDTH, height=OG_HEIGHT):
    """Fit a raster image within width x height; save in its original format.

    Returns the /generated/ URL, or source_path if it was not resized (too small or error).
    """
    abs_source = DOC_ROOT + source_path
    if not os.path.exists(abs_source):
        print(f"ERROR: Source file not found: {source_path}")
        return source_path

    stem, ext = split_name(source_path)
    # All OG images go to /generated/og_images/ regardless of source location
    cache_name = f"{stem}_{width}x{height}.{ext or 'jpg'}"
    abs_cache_dir = DOC_ROOT + "/generated/og_images/"
    os.makedirs(abs_cache_dir, mode=0o755, exist_ok=True)
    cache_path = abs_cache_dir + cache_name
    cache_url = IMAGE_CACHE_DIR + "og_images/" + cache_name

    if is_fresh(cache_path, abs_source):
        return cache_url

    try:
        image = pyvips.Image.new_from_file(abs_source)
        scale = min(width / image.width, height / image.height)
        # Don't upscale - if image is smaller than target, use the original
        if scale > 1:
            return source_path
        resized = image.resize(scale)

        # Keep the original format (JPEG/PNG) for social media compatibility
        if (ext or "").lower() in ("png", "webp"):
            resized.write_to_file(cache_path, keep=KEEP)
        else:
            resized.write_to_file(
                cache_path,
                Q=85,  # JPEG quality for OG images
                keep=KEEP,  # strip metadata except the color profile
                optimize_coding=True,  # optimize Huffman coding tables
                interlace=True,  # progressive JPEG
            )
        return cache_url
    except pyvips.Error as e:
        print(f"ERROR resizing image: {e}")
        return source_path


def resize_by_width(source_path, width):
    """Write a width-px AVIF of source_path; return its URL, source_path if no downscale
    is needed, or None on failure."""
    abs_source = DOC_ROOT + source_path
    if not os.path.exists(abs_source):
        return None

    stem, ext = split_name(source_path)
    source_dir = os.path.dirname(source_path).lstrip("/")
    cache_subdir = source_dir + "/" if source_dir else ""
    cache_name = f"{stem}_{width}w.avif"
    abs_cache_dir = DOC_ROOT + "/generated/" + cache_subdir
    os.makedirs(abs_cache_dir, mode=0o755, exist_ok=True)
    cache_path = abs_cache_dir + cache_name
    cache_url = IMAGE_CACHE_DIR + cache_subdir + cache_name

    if is_fresh(cache_path, abs_source):
        return cache_url

    try:
        # Vector sources (SVG title cards) carry crisp text: render them at 2x and
        # downscale so antialiasing is supersampled rather than soft.
        is_vector = (ext or "").lower() == "svg"
        image = pyvips.Image.new_from_file(abs_source, **({"scale": 2} if is_vector else {}))

        scale = width / image.width
        # Don't upscale or recompress at same size - use original
        if scale >= 1:
            return source_path
        resized = image.resize(scale)

        # Higher AVIF quality for small images (text clarity in screenshots),
        # slightly lower for very large ones.
        quality = 92
        if width <= 400:
            quality = 94
        elif width >= 1600:
            quality = 90

        save_opts = {"Q": quality, "effort": 4, "keep": KEEP, "encoder": AVIF_ENCODER}
        if is_vector:
            # Push quality and disable chroma subsampling (4:4:4) so colored text
            # edges stay sharp instead of soft.
            save_opts.update(Q=95, subsample_mode="off", effort=6)
        resized.write_to_file(cache_path, **save_opts)
        return cache_url
    except pyvips.Error as e:
        print(f"ERROR resizing by width: {e}")
        return None


def pregenerate_responsive_sizes(source_path, preset):
    widths = RESPONSIVE_WIDTHS.get(preset, RESPONSIVE_WIDTHS["standard"])
    generated = {}
    for width in widths:
        url = resize_by_width(source_path, width)
        if url:
            generated[width] = url
    return generated


def add_responsive(images, path, preset, used_in):
    entry = images.setdefault(f"{path}:{preset}", {"path": path, "preset": preset, "used_in": []})
    entry["used_in"].append(used_in)


def add_og(images, path, used_in):
    images.setdefault(path, {"path": path, "used_in": []})["used_in"].append(used_in)


def unique(items):
    return list(dict.fromkeys(items))


def main():
    print("=== Image Generation Build Script ===\n")
    print(f"✓ libvips {pyvips.version(0)}.{pyvips.version(1)}.{pyvips.version(2)} (pyvips {pyvips.__version__})")
    print(f"✓ Document root: {DOC_ROOT}")
    print(f"✓ Cache directory: {IMAGE_CACHE_DIR}\n")

    responsive_images = {}
    og_images = {}

    # Images from the database (paths are already normalized by build_db.py)
    print("=== Loading images from database ===\n")
    db = sqlite3.connect(os.path.join(DOC_ROOT, "generated", "site.db"))
    db.row_factory = sqlite3.Row

    # Research and press images
    for table in ("research", "press"):
        print(f"Loading: {table} table")
        for row in db.execute(f"SELECT image FROM {table} WHERE image IS NOT NULL"):
            image_path = row["image"]
            if "in_a_flash" in image_path:
                print(f"  Skipping {image_path} (has special handling)")
                continue
            add_responsive(responsive_images, image_path, "column", table)
            print(f"  Found image: {image_path} (preset: column)")

    # Blog post OG images and blog_images
    print("Loading: blog_posts table")
    for row in db.execute("SELECT slug, og_image, blog_image FROM blog_posts"):
        add_og(og_images, row["og_image"], row["slug"])
        print(f"  Found OG image: {row['og_image']}")
        if row["blog_image"]:
            add_responsive(responsive_images, row["blog_image"], "column", row["slug"])
            print(f"  Found blog image: {row['blog_image']} (preset: column)")
    db.close()
    print()

    # Scan page templates for c.img("src", "preset", ...) and c.image("src", ...) calls (the
    # latter uses the "standard" preset), and the server for PageInfo::website og_images.
    # Every call must have literal arguments: one this can't read would ship without its
    # AVIF sizes, so it fails the build instead.
    print("=== Scanning templates for image usage ===\n")
    templates = sorted(glob("server/templates/**/*.html", recursive=True))
    print(f"Total templates to scan: {len(templates)}\n")
    img_re = re.compile(r'c\.img\(\s*"([^"]+)",\s*"(\w+)"')
    image_re = re.compile(r'c\.image\(\s*"([^"]+)"')
    unreadable = []
    for file in templates:
        with open(file, encoding="utf-8") as f:
            content = f.read()
        matches = img_re.findall(content) + [(src, "standard") for src in image_re.findall(content)]
        calls = content.count("c.img(") + content.count("c.image(")
        if calls != len(matches):
            unreadable.append(f"{file}: {calls} image calls, {len(matches)} with literal arguments")
        if matches:
            print(f"  {file}: {len(matches)} image calls")
        for image_path, preset in matches:
            add_responsive(responsive_images, "/" + image_path.lstrip("/"), preset, file)
    if unreadable:
        sys.exit("ERROR: image calls without literal arguments:\n  " + "\n  ".join(unreadable))

    # The non-post pages' og_image (PageInfo::website(title, description, og_image, ...))
    pages_rs = "server/src/pages.rs"
    with open(pages_rs, encoding="utf-8") as f:
        og_matches = re.findall(r'PageInfo::website\(\s*"[^"]*",\s*"[^"]*",\s*"([^"]+)"', f.read())
    print(f"  {pages_rs}: {len(og_matches)} og_image values")
    for image_path in og_matches:
        add_og(og_images, image_path, pages_rs)

    print(f"Found {len(responsive_images)} responsive images")
    print(f"Found {len(og_images)} OG images")

    total_generated = 0
    errors = 0

    print("\n=== Generating Responsive Image Sizes ===\n")
    for info in responsive_images.values():
        source_path, preset = info["path"], info["preset"]
        print(f"Processing: {source_path} (preset: {preset})")
        print(f"  Used in: {', '.join(unique(info['used_in']))}")

        abs_source = DOC_ROOT + source_path
        if not os.path.exists(abs_source):
            print(f"  ⚠ WARNING: Source file not found at: {abs_source}")
            errors += 1
            continue

        generated = pregenerate_responsive_sizes(source_path, preset)
        if not generated:
            print("  ⚠ No sizes generated (image may be too small)")
        for width, url in generated.items():
            if url == source_path:
                print(f"  ℹ Using original for {width}w (no recompression needed)")
            else:
                print(f"  ✓ Generated: {width}w -> {url}")
                total_generated += 1

    print(f"\n=== Generating Open Graph Images ({OG_WIDTH}x{OG_HEIGHT}) ===\n")
    for info in og_images.values():
        source_path = info["path"]
        print(f"Processing OG: {source_path}")
        print(f"  Used in: {', '.join(unique(info['used_in']))}")
        abs_source = DOC_ROOT + source_path

        # SVG sources: Inkscape renders straight to the final PNG (no libvips step)
        if source_path.lower().endswith(".svg"):
            if not os.path.exists(abs_source):
                print("  ⚠ WARNING: SVG source file not found, skipping")
                errors += 1
                continue

            stem, _ = split_name(source_path)
            final_path = f"/generated/og_images/{stem}_{OG_WIDTH}x{OG_HEIGHT}.png"
            final_abs = DOC_ROOT + final_path
            os.makedirs(os.path.dirname(final_abs), mode=0o755, exist_ok=True)

            if os.path.exists(final_abs) and mtime(abs_source) <= mtime(final_abs):
                print(f"  ℹ OG image already exists and is up-to-date: {final_path}")
                continue

            print("  → Converting SVG to PNG using Inkscape...")
            cmd = ["inkscape", abs_source, f"--export-filename={final_abs}", f"--export-width={OG_WIDTH}"]
            proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
            if proc.returncode != 0:
                print("  ✗ ERROR: Inkscape conversion failed")
                print(f"  Command: {' '.join(cmd)}")
                print(f"  Output: {proc.stdout}")
                errors += 1
                continue
            if not os.path.exists(final_abs):
                print("  ✗ ERROR: PNG was not generated")
                errors += 1
                continue
            print(f"  ✓ Generated OG image: {final_path}")
            total_generated += 1
            continue

        # Raster sources: optimized copy in /generated/og_images/
        if not os.path.exists(abs_source):
            print("  ⚠ WARNING: Source file not found, skipping")
            errors += 1
            continue

        og_url = resize_og(source_path)
        if og_url != source_path:
            print(f"  ✓ Optimized: {og_url}")
            total_generated += 1
        else:
            print(f"  ℹ Using original (image smaller than {OG_WIDTH}x{OG_HEIGHT})")

    print("\n=== Summary ===")
    print(f"✓ Total images generated: {total_generated}")
    print(f"✓ Responsive images processed: {len(responsive_images)}")
    print(f"✓ OG images processed: {len(og_images)}")
    if errors:
        print(f"⚠ Warnings/Errors: {errors}")

    cache_dir = os.path.join(DOC_ROOT, "generated")
    file_count = sum(len(files) for _, _, files in os.walk(cache_dir))
    print(f"✓ Total files in cache directory: {file_count}")

    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
