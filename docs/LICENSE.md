# Licence and third-party notices

Hylki is free software licensed under the **GNU Affero General Public License
v3.0 or later** ([AGPL-3.0-or-later](../LICENSE)). The full text is in
[LICENSE](../LICENSE) at the top of the repository.

Contributions ship under the same licence; there is no CLA
([CONTRIBUTING.md](CONTRIBUTING.md)).

## Trademarks

The Nextcloud, ownCloud, OpenCloud, OneDrive, Dropbox and Seafile marks shown
in Settings are trademarks of their owners, used only to identify those
services, and are not covered by that licence (see
[data/brands/README.md](../data/brands/README.md)). Hylki is not affiliated with
or endorsed by any of them. The same goes for the bundled sender logos that
can fill a sender's avatar: they come from
[gilbarbara/logos](https://github.com/gilbarbara/logos) (MIT) and
[Simple Icons](https://simpleicons.org) (CC0), remain their owners' marks, and
are listed with their sources in [data/logos/README.md](../data/logos/README.md).

## New-mail sounds

The built-in new-mail sounds (Click, Hum, String and Swing) are GNOME's alert
sounds from [GNOME Settings](https://gitlab.gnome.org/GNOME/gnome-control-center)
(GPL-2.0-or-later), unmodified; see
[data/sounds/README.md](../data/sounds/README.md).

## Appearance themes

The appearance themes (Rose, Forest, Tidal, Earth and Midnight) are the theme
library from [T3 Code](https://github.com/pingdotgg/t3code) (MIT, © 2026 T3
Tools Inc.), converted to sRGB, renamed, and mapped onto libadwaita's colour
roles by `tools/gen-themes.py`. Hylki is not affiliated with or endorsed by
T3 Tools.

## Lucide interface icons

Selected interface icons are adapted from [Lucide](https://lucide.dev/) at
[revision 2f44fd7](https://github.com/lucide-icons/lucide/tree/2f44fd7ca3943a86f73de4416ab316c8261eb232).
The strokes were set to 2.25 on a 24-unit grid and converted to filled paths
for 16px GTK symbolic rendering. The filled star indicates active status.
The bold and Markdown icons are original drawings on the same grid.
The original icons are under the ISC licence, with the MIT notice for
Feather-derived icons as stated below. The notices are also in the derived
SVG files so they accompany the icons when distributed separately.

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## SQLCipher

The mail cache's encryption (Settings → Privacy → Encrypt stored mail) is
[SQLCipher](https://www.zetetic.net/sqlcipher/), built into Hylki from the
copy the `rusqlite` crate bundles, under this licence:

```text
Copyright (c) 2008-2020 Zetetic LLC
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
    * Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above copyright
      notice, this list of conditions and the following disclaimer in the
      documentation and/or other materials provided with the distribution.
    * Neither the name of the ZETETIC LLC nor the
      names of its contributors may be used to endorse or promote products
      derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY ZETETIC LLC ''AS IS'' AND ANY
EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL ZETETIC LLC BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## Verification codes

How Hylki recognizes a verification code in new mail
(`src/mail/verification_code.rs`) is adapted from
[Vericode for Thunderbird](https://github.com/shiquda/thunderbird-vericode)
by shiquda: its keyword lists, the patterns that bind a value to a label and
those that rule an order number, a postcode or a date out. It was ported to
Rust and extended with German, French, Spanish, Italian and Dutch labels. The
original is under this licence:

```text
MIT License

Copyright (c) 2025 shiquda

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Grammar checkers

Hylki does not ship a grammar checker. When asked to in Settings, it
downloads one from its publisher: [Harper](https://github.com/Automattic/harper)
(Apache-2.0), or [LanguageTool](https://languagetool.org) (LGPL-2.1-or-later)
with the [Eclipse Temurin](https://adoptium.net) Java runtime (GPL-2.0 with
the Classpath Exception). Each runs as a program of its own, under its own
licence, and is not part of Hylki.

© 2026 Hyprlab
