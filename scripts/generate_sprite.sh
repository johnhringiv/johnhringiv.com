#!/bin/sh
# Build www/generated/sprite.svg from the icons the site uses. Same everywhere (local
# dev and the Docker build): the SVGs are committed in icons/ (sources and licenses in
# icons/README.md), and generate-used-icons.py lists the ones referenced, failing on a
# name with no SVG. Run from the project root (icon names come from `site --manifest`).
set -e

python3 scripts/generate-used-icons.py
npx svg-sprite --symbol --dest=.build $(cat .build/used-icons.txt)
rm .build/used-icons.txt

mkdir -p www/generated
cp .build/symbol/svg/sprite.css.svg www/generated/sprite.svg

# Firefox's CSP blocks inline styles: strip every style attribute (icon colours must
# come from fill/stroke attributes).
sed -i 's/ style="[^"]*"//g' www/generated/sprite.svg
