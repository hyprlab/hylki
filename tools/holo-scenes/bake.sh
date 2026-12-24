#!/bin/bash
# Renders the plates of Holo Mode's Bliss and Vacation themes into data/holo.
# Needs Blender (the Flatpak, or $BLENDER) and ImageMagick; with a graphics
# card Cycles knows it takes a few minutes. QUALITY=draft is quick and rough;
# with names after it only those plates are made anew.
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=${OUT:-$here/../../data/holo}
work=${WORK:-$(mktemp -d)}
mkdir -p "$out" "$work"
blender=${BLENDER:-flatpak run org.blender.Blender}
if [ "$QUALITY" = draft ]; then
    land=1440x810 sky=1024x576 few=40 many=48
else
    land=2880x1620 sky=2048x1152 few=220 many=320
fi

scene() { # script, file, settings
    local script=$1 file=$2
    shift 2
    $blender -b --factory-startup -P "$here/$script.py" -- OUT="$work/$file.png" "$@" >"$work/$file.log" 2>&1
    [ -s "$work/$file.png" ] || { cat "$work/$file.log"; exit 1; }
}

wanted() { [ -z "$names" ] || [[ " $names " == *" $1 "* ]]; }
names="$*"

# The colors run on past the edges of what is there, or the edges come out
# dark; what is there and what is not goes into the maps.
spread() {
    magick "$work/$1.png" \( -clone 0 -channel RGBA -blur 0x3 \) \( -clone 0 -blur 0x24 \) \
        -reverse -background none -layers merge +repage -alpha off "$work/$1-spread.png"
}
matte() { magick "$work/$1.png" -alpha extract -depth 8 "$work/$1-matte.png"; }
picture() { magick "$work/$1.png" -strip -sampling-factor "${4:-2x2}" -interlace none -quality "$3" "$out/$2.jpg"; }

if wanted bliss-sky; then
    scene clouds noon KIND=noon SEED=0 SIZE=$sky SAMPLES=$many
    picture noon bliss-sky 88
fi
if wanted bliss-land; then
    scene meadow meadow SIZE=$land SAMPLES=$few
    scene meadow far PART=far
    spread meadow
    matte meadow
    picture meadow-spread bliss-land 80
    picture meadow-matte bliss-matte 84
    # What is near reaches a little past its edge, so that the grass on a
    # crest belongs to it and not to the hill behind.
    magick "$work/far.png" -colorspace Gray -morphology Erode Disk:1 -depth 8 -strip "$out/bliss-far.png"
fi
if wanted vacation-sky; then
    scene clouds sunset KIND=sunset SEED=3 COVER=0.76 SIZE=$sky SAMPLES=$many
    picture sunset vacation-sky 90 1x1
fi
if wanted vacation-land; then
    scene beach land PART=land SIZE=$land SAMPLES=$few
    scene beach sway PART=sway SIZE=${sky} SAMPLES=8
    scene beach height PART=height
    spread land
    matte land
    picture land-spread vacation-land 82
    magick "$work/height.png" -colorspace Gray -depth 8 -strip "$out/vacation-height.png"
    magick "$work/land-matte.png" \( "$work/land-matte.png" -fill black -colorize 100 \) \
        \( "$work/sway.png" -background black -alpha remove -alpha off -blur 0x4 -resize "$land!" \) \
        -combine "$work/vacation-maps.png"
    picture vacation-maps vacation-maps 88 1x1
fi
if wanted vacation-reef; then
    scene beach bottom PART=bottom SIZE=${sky} SAMPLES=$few
    magick "$work/bottom.png" -background '#b9b8a6' -alpha remove -alpha off "$work/reef.png"
    picture reef vacation-reef 84
fi
if wanted water; then
    scene water water
    picture water water 92 1x1
fi
