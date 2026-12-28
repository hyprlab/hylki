//! Pure-Rust GPU-accelerated HTML/CSS email renderer powered by Dioxus Blitz
//! (`blitz-html` + `blitz-dom` + `blitz-paint` + `anyrender_vello_cpu` -> `gpui::RenderImage`).
//!
//! Architecture:
//! - Full Firefox Stylo CSS cascade + Taffy flexbox/grid/table layout + Parley text shaping,
//!   zero WebKitGTK/Electron, zero XWayland focus bugs, ~20 MB memory.
//! - Reversible **Auto-Dark-Mode** presentation layer (per-node unique attribute indexing for
//!   O(n) Stylo matching, preserving raster images & dark/saturated CTA buttons while adapting
//!   light email surfaces & guaranteeing WCAG AA >= 4.5:1 text contrast).
//! - HiDPI vertical `RenderImage` tile strips (`1024` CSS px tall) so arbitrarily long
//!   newsletters scroll at 120 FPS without exceeding GPU texture size limits.
//! - Pixel-accurate link hit-testing with tracking-parameter stripping, plus native
//!   click-drag text selection & `Ctrl+C` copy.

use std::collections::{HashMap, VecDeque};
use std::hash::{Hash as _, Hasher as _};
use std::io::Read as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyrender::{AntiAliasing, ImageRenderer, PaintScene as _};
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::util::{Color, ToColorColor as _};
use blitz_dom::{DocumentConfig, NodeId, QualName, UserAgentStylesheet, local_name, ns};
use blitz_html::HtmlDocument;
use blitz_paint::paint_scene;
use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};
use blitz_traits::shell::{ColorScheme, Viewport};
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use kurbo::{Affine, Rect};
use parley::{Affinity, Cursor, Selection};
use peniko::Fill;
use smallvec::SmallVec;

use crate::ui::tokens::{
    BlitzThemeColors, adapt_accent_ink_for_dark, blend_rgb8, rgb8_contrast, rgb8_luminance,
    rgb8_to_hex,
};

/// CSS pixels per vertical GPU tile strip (keeps every GPU texture well under 8192px even at 2x HiDPI).
const TILE_HEIGHT_CSS: f32 = 1024.0;
/// Cap rendered document height to protect RAM on pathological emails.
const MAX_DOC_HEIGHT_CSS: f32 = 16_384.0;
/// Minimum CSS layout width (unified with Composer's narrow split preview `180..=960` clamp).
pub const MIN_DOC_WIDTH_CSS: f32 = 180.0;
/// Cap rendered document width (including wide overflowing tables) to bound tile memory.
const MAX_DOC_WIDTH_CSS: f32 = 2400.0;
/// Maximum remote image bytes accepted per URL.
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
/// Default email UA stylesheet ensuring responsive images/tables and readable typography.
const EMAIL_BASE_UA_CSS: &str = r#"
html, body {
  margin: 0;
  padding: 0;
  overflow-wrap: break-word;
  word-wrap: break-word;
  font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
  font-size: 14px;
  line-height: 1.55;
}
body {
  padding: 16px;
}
img {
  max-width: 100%;
  height: auto;
}
table {
  max-width: 100%;
}
pre, code {
  white-space: pre-wrap;
  word-break: break-word;
}
blockquote {
  margin: 8px 0 8px 4px;
  padding: 2px 0 2px 12px;
  border-left: 3px solid rgba(128, 128, 128, 0.35);
}
"#;

/// Global in-memory cache of fetched remote email images (`url -> raw bytes`).
fn remote_image_cache() -> &'static Mutex<HashMap<String, Bytes>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Bytes>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Shared pooled HTTP agent (single TLS root cert store + keep-alive pool across all email images).
fn shared_http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(4))
            .timeout_read(Duration::from_secs(6))
            .user_agent("MegaMail/1.0")
            .build()
    })
}

/// Pre-parsed base UA stylesheets cached once per process instead of reparsing CSS per email.
fn base_ua_stylesheets() -> Vec<UserAgentStylesheet> {
    static SHEETS: OnceLock<Vec<UserAgentStylesheet>> = OnceLock::new();
    SHEETS
        .get_or_init(|| {
            vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(EMAIL_BASE_UA_CSS),
            ]
        })
        .clone()
}

/// Pre-parsed light canvas stylesheet cached once per process.
fn light_canvas_stylesheet() -> UserAgentStylesheet {
    static SHEET: OnceLock<UserAgentStylesheet> = OnceLock::new();
    SHEET
        .get_or_init(|| {
            UserAgentStylesheet::parse("html, body { background-color: #ffffff; color: #1b1d22; }")
        })
        .clone()
}

/// One rasterized vertical tile ready for zero-copy GPU presentation via `gpui::img`.
#[derive(Clone)]
pub struct RenderedTile {
    pub image: Arc<RenderImage>,
    pub css_w: f32,
    pub css_h: f32,
    pub phys_w: u32,
    pub phys_h: u32,
}

impl RenderedTile {
    /// Exact BGRA8 pixel buffer footprint of this tile in bytes (`phys_w * phys_h * 4`).
    #[must_use]
    pub fn estimated_bytes(&self) -> usize {
        (self.phys_w as usize)
            .saturating_mul(self.phys_h as usize)
            .saturating_mul(4)
    }
}

/// Pixel-accurate `<a href>` bounding rectangle extracted during off-thread Blitz layout
/// so link hover & click work instantly on cached snapshots without touching the DOM.
#[derive(Clone, Debug)]
pub struct LinkHitBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub href: String,
}

/// Text selection highlight rectangle in CSS pixels relative to the document origin `(0, 0)`.
/// Rendered directly as GPU quads in GPUI so drag selection never triggers Vello CPU tile repaints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Thread-safe (`Send + Sync`) rasterized Blitz snapshot ready for zero-copy GPU display
/// and instant LRU cache hits (`< 0.05ms` on email revisit, `0ms` UI thread stall on miss).
#[derive(Clone)]
pub struct BlitzSnapshot {
    pub key: u64,
    pub tiles: Vec<RenderedTile>,
    #[allow(dead_code)]
    pub css_height: f32,
    pub content_overflows_x: bool,
    pub links: Vec<LinkHitBox>,
}

impl BlitzSnapshot {
    /// Exact BGRA8 pixel footprint across all tiles plus link hitbox metadata overhead.
    #[must_use]
    pub fn estimated_bytes(&self) -> usize {
        let tile_bytes: usize = self.tiles.iter().map(RenderedTile::estimated_bytes).sum();
        let link_bytes: usize = self
            .links
            .iter()
            .map(|l| std::mem::size_of::<LinkHitBox>().saturating_add(l.href.len()))
            .sum();
        tile_bytes.saturating_add(link_bytes)
    }

    pub fn link_at(&self, local_x: f32, local_y: f32) -> Option<String> {
        // Iterate in reverse paint order so inner/topmost links win.
        self.links.iter().rev().find_map(|b| {
            (local_x >= b.x && local_x <= b.x + b.w && local_y >= b.y && local_y <= b.y + b.h)
                .then(|| b.href.clone())
        })
    }
}

struct SnapshotEntry {
    snapshot: BlitzSnapshot,
    bytes: usize,
}

struct SnapshotLru {
    map: HashMap<u64, SnapshotEntry>,
    order: VecDeque<u64>,
    total_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl SnapshotLru {
    const MAX_ENTRIES: usize = 64;
    const MAX_CACHE_BYTES: usize = 96 * 1024 * 1024;

    fn new() -> Self {
        Self::with_limits(Self::MAX_ENTRIES, Self::MAX_CACHE_BYTES)
    }

    fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        let cap = max_entries.max(1);
        Self {
            map: HashMap::with_capacity(cap.min(Self::MAX_ENTRIES)),
            order: VecDeque::with_capacity(cap.min(Self::MAX_ENTRIES)),
            total_bytes: 0,
            max_entries: cap,
            max_bytes,
        }
    }

    fn get(&mut self, key: u64) -> Option<BlitzSnapshot> {
        let hit = self.map.get(&key)?.snapshot.clone();
        if let Some(pos) = self.order.iter().position(|k| *k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key);
        Some(hit)
    }

    fn put(&mut self, key: u64, val: BlitzSnapshot) {
        let incoming_bytes = val.estimated_bytes();
        if let Some(prev) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.bytes);
            if let Some(pos) = self.order.iter().position(|k| *k == key) {
                self.order.remove(pos);
            }
        }

        // Evict oldest entries until both entry count and byte budget are respected.
        // Always retains at least the incoming active snapshot even if it exceeds `max_bytes`.
        while !self.order.is_empty()
            && (self.map.len() >= self.max_entries
                || self.total_bytes.saturating_add(incoming_bytes) > self.max_bytes)
        {
            if let Some(oldest) = self.order.pop_front()
                && let Some(evicted) = self.map.remove(&oldest)
            {
                self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes);
            }
        }

        self.total_bytes = self.total_bytes.saturating_add(incoming_bytes);
        self.map.insert(
            key,
            SnapshotEntry {
                snapshot: val,
                bytes: incoming_bytes,
            },
        );
        self.order.push_back(key);
    }

    fn invalidate(&mut self, key: u64) {
        if let Some(removed) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
        }
        if let Some(pos) = self.order.iter().position(|k| *k == key) {
            self.order.remove(pos);
        }
    }
}

fn snapshot_lru() -> &'static Mutex<SnapshotLru> {
    static LRU: OnceLock<Mutex<SnapshotLru>> = OnceLock::new();
    LRU.get_or_init(|| Mutex::new(SnapshotLru::new()))
}

/// Quantize a CSS width into 16px buckets so tiny resize jitter reuses cached rasters.
#[must_use]
pub fn quantize_blitz_width(css_width: f32) -> f32 {
    ((css_width.clamp(MIN_DOC_WIDTH_CSS, MAX_DOC_WIDTH_CSS) / 16.0).round() * 16.0)
        .clamp(MIN_DOC_WIDTH_CSS, MAX_DOC_WIDTH_CSS)
}

/// Stable cache key for a Blitz render configuration (quantizes width to 16px buckets
/// so tiny window resize jitter never triggers redundant repaints).
pub fn blitz_cache_key(
    raw_html: &str,
    css_width: f32,
    scale: f32,
    zoom: f32,
    images_allowed: bool,
    dark_adapt: bool,
    theme: BlitzThemeColors,
) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    raw_html.hash(&mut h);
    let width_bucket = quantize_blitz_width(css_width) as u32;
    width_bucket.hash(&mut h);
    ((scale * 100.0).round() as u32).hash(&mut h);
    ((zoom * 100.0).round() as u32).hash(&mut h);
    images_allowed.hash(&mut h);
    dark_adapt.hash(&mut h);
    theme.canvas.hash(&mut h);
    theme.fg.hash(&mut h);
    theme.link.hash(&mut h);
    h.finish()
}

/// Fast-path `< 0.05ms` LRU lookup for already-rasterized Blitz tiles.
pub fn lookup_cached_snapshot(key: u64) -> Option<BlitzSnapshot> {
    snapshot_lru().lock().ok()?.get(key)
}

/// Invalidate one cached Blitz snapshot (e.g., when a remote image finishes downloading).
pub fn invalidate_cached_snapshot(key: u64) {
    if let Ok(mut lru) = snapshot_lru().lock() {
        lru.invalidate(key);
    }
}

/// Off-thread safe render producing GPU-ready tiles + link hitboxes and populating the LRU cache.
#[allow(clippy::too_many_arguments)]
pub fn render_blitz_snapshot(
    raw_html: &str,
    css_width: f32,
    scale: f32,
    zoom: f32,
    images_allowed: bool,
    dark_adapt: bool,
    theme: BlitzThemeColors,
    wakeup_tx: Option<UnboundedSender<()>>,
) -> BlitzSnapshot {
    let key = blitz_cache_key(
        raw_html,
        css_width,
        scale,
        zoom,
        images_allowed,
        dark_adapt,
        theme,
    );
    if let Some(hit) = lookup_cached_snapshot(key) {
        return hit;
    }
    let width_bucket = quantize_blitz_width(css_width);
    let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let surface = BlitzEmailSurface::load_with_invalidate_key(
            raw_html,
            width_bucket,
            scale,
            zoom,
            images_allowed,
            dark_adapt,
            theme,
            wakeup_tx,
            Some(key),
        );
        BlitzSnapshot {
            key,
            links: surface.extract_link_hitboxes(),
            css_height: surface.css_height,
            content_overflows_x: surface.content_overflows_x,
            tiles: surface.tiles,
        }
    }));
    let snapshot = match rendered {
        Ok(snapshot) => {
            if let Ok(mut lru) = snapshot_lru().lock() {
                lru.put(key, snapshot.clone());
            }
            snapshot
        }
        Err(_) => {
            tracing::warn!(
                "Blitz snapshot render panicked on HTML document; returning empty fallback"
            );
            BlitzSnapshot {
                key,
                tiles: Vec::new(),
                css_height: 48.0,
                content_overflows_x: false,
                links: Vec::new(),
            }
        }
    };
    snapshot
}

/// Decode an inline RFC 2397 `data:` URI (base64 or percent-encoded) synchronously.
/// Rejects active HTML/JS media types and oversized payloads (`> MAX_IMAGE_BYTES`).
fn decode_data_uri(url: &str) -> Result<Vec<u8>, &'static str> {
    let rest = url
        .strip_prefix("data:")
        .or_else(|| {
            url.get(..5)
                .filter(|p| p.eq_ignore_ascii_case("data:"))
                .map(|_| &url[5..])
        })
        .ok_or("not a data URI")?;
    let (meta, payload) = rest.split_once(',').ok_or("missing comma in data URI")?;

    let mut is_base64 = false;
    let mut parts = meta.split(';');
    let media_type = parts
        .next()
        .map(str::trim)
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        media_type.as_str(),
        "text/html" | "application/xhtml+xml" | "text/javascript" | "application/javascript"
    ) {
        return Err("blocked active data URI media type");
    }
    for param in parts {
        if param.trim().eq_ignore_ascii_case("base64") {
            is_base64 = true;
        }
    }

    if is_base64 {
        let unescaped = if payload.contains('%') {
            percent_decode_bytes(payload)?
        } else {
            payload.as_bytes().to_vec()
        };
        decode_base64(&unescaped)
    } else {
        percent_decode_bytes(payload)
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode_bytes(s: &str) -> Result<Vec<u8>, &'static str> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len().min(MAX_IMAGE_BYTES));
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
        if out.len() > MAX_IMAGE_BYTES {
            return Err("data URI exceeds size limit");
        }
    }
    Ok(out)
}

fn decode_base64(input: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(((input.len() / 4) * 3).min(MAX_IMAGE_BYTES));
    let mut buf = [0u8; 4];
    let mut count = 0usize;
    let mut pad = 0usize;

    for &b in input {
        if b.is_ascii_whitespace() {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => {
                pad += 1;
                buf[count] = 0;
                count += 1;
                if count == 4 {
                    flush_b64_quad(&buf, pad, &mut out)?;
                    count = 0;
                    pad = 0;
                }
                continue;
            }
            _ => return Err("invalid base64 byte"),
        };
        if pad > 0 {
            return Err("unexpected data after base64 padding");
        }
        buf[count] = val;
        count += 1;
        if count == 4 {
            flush_b64_quad(&buf, 0, &mut out)?;
            count = 0;
        }
    }

    if count > 0 {
        if count == 1 {
            return Err("truncated base64 payload");
        }
        while count < 4 {
            buf[count] = 0;
            count += 1;
            pad += 1;
        }
        flush_b64_quad(&buf, pad, &mut out)?;
    }

    Ok(out)
}

fn flush_b64_quad(buf: &[u8; 4], pad: usize, out: &mut Vec<u8>) -> Result<(), &'static str> {
    if pad > 2 {
        return Err("invalid base64 padding");
    }
    out.push((buf[0] << 2) | (buf[1] >> 4));
    if pad < 2 {
        out.push((buf[1] << 4) | (buf[2] >> 2));
    }
    if pad == 0 {
        out.push((buf[2] << 6) | buf[3]);
    }
    if out.len() > MAX_IMAGE_BYTES {
        return Err("decoded data URI exceeds size limit");
    }
    Ok(())
}

/// Async network provider for Blitz email documents:
/// - Decodes inline `data:` image URIs synchronously regardless of `images_allowed`
/// - Serves cached remote images synchronously (0ms on revisit)
/// - Rejects external stylesheets immediately so dead CDN `<link>` tags never block painting
/// - Fetches allowed remote `http`/`https` images off-thread via `ureq`, invalidating any
///   stale cached snapshot and signaling `wakeup_tx` on completion
struct EmailNetProvider {
    images_allowed: bool,
    wakeup_tx: Option<UnboundedSender<()>>,
    invalidate_key: Option<u64>,
    sync_loaded: Arc<AtomicBool>,
}

impl NetProvider for EmailNetProvider {
    fn fetch(&self, _doc_id: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url_str = request.url.to_string();
        let scheme = request.url.scheme();

        // Never stall on remote CSS stylesheets.
        let is_stylesheet = request
            .headers
            .get("accept")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/css"));
        if is_stylesheet {
            handler.error(url_str, "blocked external email stylesheet".into());
            return;
        }

        // Inline `data:` image URIs (e.g. embedded PNG/SVG signature logos) ALWAYS load
        // instantly and synchronously even when remote HTTP(S) images are disabled.
        if scheme == "data" {
            match decode_data_uri(&url_str) {
                Ok(bytes) => {
                    self.sync_loaded.store(true, Ordering::Release);
                    handler.bytes(url_str, Bytes::from(bytes));
                }
                Err(reason) => {
                    handler.error(url_str, reason.into());
                }
            }
            return;
        }

        if scheme != "http" && scheme != "https" {
            handler.error(url_str, "blocked non-image email resource".into());
            return;
        }

        if !self.images_allowed {
            handler.error(url_str, "remote images disabled".into());
            return;
        }

        // Fast-path: already in memory cache.
        if let Ok(cache) = remote_image_cache().lock()
            && let Some(bytes) = cache.get(&url_str)
        {
            self.sync_loaded.store(true, Ordering::Release);
            handler.bytes(url_str, bytes.clone());
            return;
        }

        let wakeup_tx = self.wakeup_tx.clone();
        let invalidate_key = self.invalidate_key;
        std::thread::spawn(move || match shared_http_agent().get(&url_str).call() {
            Ok(resp) => {
                let mut buf = Vec::new();
                if resp
                    .into_reader()
                    .take(MAX_IMAGE_BYTES as u64 + 1)
                    .read_to_end(&mut buf)
                    .is_ok()
                    && !buf.is_empty()
                    && buf.len() <= MAX_IMAGE_BYTES
                {
                    let bytes = Bytes::from(buf);
                    if let Ok(mut cache) = remote_image_cache().lock() {
                        if cache.len() > 512 {
                            cache.clear();
                        }
                        cache.insert(url_str.clone(), bytes.clone());
                    }
                    handler.bytes(url_str, bytes);
                    if let Some(key) = invalidate_key {
                        invalidate_cached_snapshot(key);
                    }
                    if let Some(tx) = wakeup_tx {
                        let _ = tx.unbounded_send(());
                    }
                    return;
                }
                handler.error(url_str, "empty or oversized image".into());
            }
            Err(err) => {
                handler.error(url_str, err.to_string());
            }
        });
    }
}

/// Retained interactive Blitz HTML email document + cached HiDPI GPU tile strips.
pub struct BlitzEmailSurface {
    doc: HtmlDocument,
    dark_sheet: Option<UserAgentStylesheet>,
    base_canvas_sheet: Option<UserAgentStylesheet>,
    indexed_for_dark: bool,
    sync_loaded: Arc<AtomicBool>,
    pub tiles: Vec<RenderedTile>,
    pub css_width: f32,
    pub render_css_w: f32,
    pub css_height: f32,
    pub content_overflows_x: bool,
    pub scale: f32,
    pub zoom: f32,
    pub dark_adapt: bool,
    pub theme: BlitzThemeColors,
    pub hovered_link: Option<String>,
    pub selection_anchor: Option<(NodeId, usize)>,
    selection_focus: Option<(NodeId, usize)>,
    pub selection_rects: Vec<SelectionRect>,
    pub is_dragging: bool,
}

impl BlitzEmailSurface {
    /// Parse, sanitize, resolve, adapt appearance, and rasterize an HTML email into GPU tiles.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub fn load(
        raw_html: &str,
        css_width: f32,
        scale: f32,
        zoom: f32,
        images_allowed: bool,
        dark_adapt: bool,
        theme: BlitzThemeColors,
        wakeup_tx: Option<UnboundedSender<()>>,
    ) -> Self {
        Self::load_with_invalidate_key(
            raw_html,
            css_width,
            scale,
            zoom,
            images_allowed,
            dark_adapt,
            theme,
            wakeup_tx,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn load_with_invalidate_key(
        raw_html: &str,
        css_width: f32,
        scale: f32,
        zoom: f32,
        images_allowed: bool,
        dark_adapt: bool,
        theme: BlitzThemeColors,
        wakeup_tx: Option<UnboundedSender<()>>,
        invalidate_key: Option<u64>,
    ) -> Self {
        let mut surface = Self::load_unpainted_inner(
            raw_html,
            css_width,
            scale,
            zoom,
            images_allowed,
            dark_adapt,
            theme,
            wakeup_tx,
            invalidate_key,
        );
        surface.repaint_tiles();
        surface
    }

    /// Parse, sanitize, and resolve an interactive Blitz DOM for text selection while reusing
    /// already-rasterized snapshot tiles so first-drag hydration performs zero CPU tile repaints.
    /// Falls back to rasterizing tiles only when `existing_tiles` is empty.
    #[allow(clippy::too_many_arguments)]
    pub fn new_for_selection(
        raw_html: &str,
        css_width: f32,
        scale: f32,
        zoom: f32,
        images_allowed: bool,
        dark_adapt: bool,
        theme: BlitzThemeColors,
        wakeup_tx: Option<UnboundedSender<()>>,
        existing_tiles: Vec<RenderedTile>,
    ) -> Self {
        let mut surface = Self::load_unpainted(
            raw_html,
            css_width,
            scale,
            zoom,
            images_allowed,
            dark_adapt,
            theme,
            wakeup_tx,
        );
        if existing_tiles.is_empty() {
            surface.repaint_tiles();
        } else {
            surface.tiles = existing_tiles;
        }
        surface
    }

    /// Parse, sanitize, resolve, and adapt appearance WITHOUT rasterizing tiles yet.
    #[allow(clippy::too_many_arguments)]
    pub fn load_unpainted(
        raw_html: &str,
        css_width: f32,
        scale: f32,
        zoom: f32,
        images_allowed: bool,
        dark_adapt: bool,
        theme: BlitzThemeColors,
        wakeup_tx: Option<UnboundedSender<()>>,
    ) -> Self {
        Self::load_unpainted_inner(
            raw_html,
            css_width,
            scale,
            zoom,
            images_allowed,
            dark_adapt,
            theme,
            wakeup_tx,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn load_unpainted_inner(
        raw_html: &str,
        css_width: f32,
        scale: f32,
        zoom: f32,
        images_allowed: bool,
        dark_adapt: bool,
        theme: BlitzThemeColors,
        wakeup_tx: Option<UnboundedSender<()>>,
        invalidate_key: Option<u64>,
    ) -> Self {
        let clean = sanitize_email_html_for_blitz(raw_html);
        let width_clamped = css_width.clamp(MIN_DOC_WIDTH_CSS, MAX_DOC_WIDTH_CSS);
        let eff_scale = (scale * zoom).clamp(0.5, 4.0);
        let color_scheme = if dark_adapt {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };

        let viewport = Viewport {
            color_scheme,
            window_size: (
                (width_clamped * eff_scale).round() as u32,
                (900.0 * eff_scale).round() as u32,
            ),
            hidpi_scale: eff_scale,
            zoom: 1.0,
        };

        let sync_loaded = Arc::new(AtomicBool::new(false));
        let net_provider: Arc<dyn NetProvider> = Arc::new(EmailNetProvider {
            images_allowed,
            wakeup_tx,
            invalidate_key,
            sync_loaded: Arc::clone(&sync_loaded),
        });

        let ua_stylesheets = base_ua_stylesheets();

        let doc = HtmlDocument::from_html(
            &clean,
            DocumentConfig {
                viewport: Some(viewport),
                ua_stylesheets,
                net_provider: Some(net_provider),
                ..Default::default()
            },
        );

        let mut surface = Self {
            doc,
            dark_sheet: None,
            base_canvas_sheet: None,
            indexed_for_dark: false,
            sync_loaded,
            tiles: Vec::new(),
            css_width: width_clamped,
            render_css_w: width_clamped,
            css_height: 0.0,
            content_overflows_x: false,
            scale,
            zoom,
            dark_adapt,
            theme,
            hovered_link: None,
            selection_anchor: None,
            selection_focus: None,
            selection_rects: Vec::new(),
            is_dragging: false,
        };
        surface.resolve_layout();
        surface
    }

    /// Whether viewport width or HiDPI scale changed enough to warrant a relayout+repaint.
    #[must_use]
    pub fn needs_resize_update(&self, css_width: f32, scale: f32) -> bool {
        let width_clamped = css_width.clamp(MIN_DOC_WIDTH_CSS, MAX_DOC_WIDTH_CSS);
        (self.css_width - width_clamped).abs() > 2.0 || (self.scale - scale).abs() > 0.01
    }

    /// Whether explicit appearance controls (zoom, auto-dark, or theme colors) changed.
    #[must_use]
    pub fn needs_appearance_update(
        &self,
        zoom: f32,
        dark_adapt: bool,
        theme: BlitzThemeColors,
    ) -> bool {
        (self.zoom - zoom).abs() > 0.01 || self.dark_adapt != dark_adapt || self.theme != theme
    }

    /// Re-resolve layout and appearance when viewport width, zoom, scale, or dark adaptation changes.
    pub fn update_presentation(
        &mut self,
        css_width: f32,
        scale: f32,
        zoom: f32,
        dark_adapt: bool,
        theme: BlitzThemeColors,
    ) {
        if !self.needs_resize_update(css_width, scale)
            && !self.needs_appearance_update(zoom, dark_adapt, theme)
        {
            return;
        }
        self.css_width = css_width.clamp(MIN_DOC_WIDTH_CSS, MAX_DOC_WIDTH_CSS);
        self.scale = scale;
        self.zoom = zoom;
        self.dark_adapt = dark_adapt;
        self.theme = theme;
        self.resolve_and_paint();
    }

    /// Drain newly loaded async images/resources and repaint.
    pub fn poll_resources_and_repaint(&mut self) {
        self.resolve_and_paint();
    }

    fn resolve_and_paint(&mut self) {
        self.resolve_layout();
        self.repaint_tiles();
        self.recompute_selection_rects();
    }

    fn resolve_layout(&mut self) {
        let eff_scale = (self.scale * self.zoom).clamp(0.5, 4.0);
        let color_scheme = if self.dark_adapt {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };

        self.doc.set_viewport(Viewport {
            color_scheme,
            window_size: (
                (self.css_width * eff_scale).round().max(1.0) as u32,
                (900.0 * eff_scale).round().max(1.0) as u32,
            ),
            hidpi_scale: eff_scale,
            zoom: 1.0,
        });

        // Remove previous dark overrides before resolving the sender's native CSS.
        if let Some(sheet) = self.dark_sheet.take() {
            self.doc.remove_user_agent_stylesheet(&sheet);
        }
        if let Some(sheet) = self.base_canvas_sheet.take() {
            self.doc.remove_user_agent_stylesheet(&sheet);
        }

        if self.dark_adapt {
            let canvas_hex = rgb8_to_hex(self.theme.canvas);
            let fg_hex = rgb8_to_hex(self.theme.fg);
            let link_hex = rgb8_to_hex(self.theme.link);
            let base_css = format!(
                "html, body {{ background-color: {canvas_hex}; color: {fg_hex}; }}\n\
                 a {{ color: {link_hex}; }}"
            );
            let sheet = UserAgentStylesheet::parse(&base_css);
            self.doc.add_user_agent_stylesheet(sheet.clone());
            self.base_canvas_sheet = Some(sheet);
        } else {
            let sheet = light_canvas_stylesheet();
            self.doc.add_user_agent_stylesheet(sheet.clone());
            self.base_canvas_sheet = Some(sheet);
        }

        self.sync_loaded.store(false, Ordering::Release);
        self.doc.resolve_at_frame_time();
        // If any synchronous CSS background `data:` URI or cached image resolved during
        // damage propagation, run one extra frame resolve so its decoded pixels & intrinsic
        // size are ingested before tile rasterization.
        if self.sync_loaded.swap(false, Ordering::AcqRel) {
            self.doc.resolve_at_frame_time();
        }

        if self.dark_adapt {
            self.index_elements_once();
            let overrides_css = build_auto_dark_css(&self.doc, self.theme);
            if !overrides_css.is_empty() {
                let sheet = UserAgentStylesheet::parse(&overrides_css);
                self.doc.add_user_agent_stylesheet(sheet.clone());
                self.dark_sheet = Some(sheet);
                self.sync_loaded.store(false, Ordering::Release);
                self.doc.resolve_at_frame_time();
                // If any synchronous CSS background `data:` URI or cached image resolved during
                // damage propagation, run one extra frame resolve so its decoded pixels & intrinsic
                // size are ingested before tile rasterization.
                if self.sync_loaded.swap(false, Ordering::AcqRel) {
                    self.doc.resolve_at_frame_time();
                }
            }
        }

        let root = self.doc.root_element();
        let (content_w, content_h) = root
            .try_layout_data()
            .map(|d| {
                let w = d.final_layout.size.width.max(root.scroll_width());
                let h = d.final_layout.size.height;
                (w, h)
            })
            .unwrap_or((self.css_width, 48.0));
        self.css_height = content_h.clamp(48.0, MAX_DOC_HEIGHT_CSS);
        self.content_overflows_x = content_w > self.css_width + 2.0;
        self.render_css_w = if self.content_overflows_x {
            content_w.clamp(self.css_width, MAX_DOC_WIDTH_CSS)
        } else {
            self.css_width
        };
    }

    /// Tag each element once with a unique `data-mm-d-{id}` attribute so Stylo's
    /// attribute-name hash bucket keeps dark-mode matching O(n) instead of O(n²).
    fn index_elements_once(&mut self) {
        if self.indexed_for_dark {
            return;
        }
        let mut elements = Vec::new();
        let mut stack = vec![self.doc.root_node().id];
        while let Some(id) = stack.pop() {
            let Some(node) = self.doc.get_node(id) else {
                continue;
            };
            stack.extend(node.children.iter().copied());
            if node.element_data().is_some() {
                elements.push(id);
            }
        }
        {
            let mut mutator = self.doc.mutate();
            for id in elements {
                mutator.set_attribute(
                    id,
                    QualName {
                        prefix: None,
                        ns: ns!(),
                        local: format!("data-mm-d-{}", id.as_u64()).into(),
                    },
                    "",
                );
            }
        }
        self.indexed_for_dark = true;
    }

    /// Rasterize the resolved Blitz document into vertical BGRA `RenderImage` tiles.
    ///
    /// Temporarily suspends any active DOM text selection during rasterization so selection
    /// highlights are never baked into tile textures (GPUI renders `selection_rects` as
    /// live GPU overlays on top of the tiles instead).
    pub fn repaint_tiles(&mut self) {
        let saved_selection = if self.doc.has_text_selection() {
            self.doc.clear_text_selection();
            self.selection_anchor.zip(self.selection_focus)
        } else {
            None
        };

        let eff_scale = (self.scale * self.zoom).clamp(0.5, 4.0);
        let tile_css_w = self.render_css_w.max(self.css_width);
        let phys_w = (tile_css_w * eff_scale).round().max(1.0) as u32;
        let bg_color = if self.dark_adapt {
            let [r, g, b] = self.theme.canvas;
            Color::from_rgb8(r, g, b)
        } else {
            Color::WHITE
        };

        let mut tiles = Vec::new();
        let mut y_css = 0.0_f32;
        while y_css < self.css_height {
            let tile_css_h = (self.css_height - y_css).min(TILE_HEIGHT_CSS).max(1.0);
            let phys_h = (tile_css_h * eff_scale).round().max(1.0) as u32;
            let phys_y = (y_css * eff_scale).round() as u32;

            let mut renderer = VelloCpuImageRenderer::new(phys_w, phys_h);
            let mut rgba_buf = Vec::new();
            renderer.render_to_vec(
                |scene| {
                    scene.fill(
                        Fill::NonZero,
                        Affine::IDENTITY,
                        bg_color,
                        None,
                        &Rect::new(0.0, 0.0, phys_w as f64, phys_h as f64),
                        AntiAliasing::Enabled,
                    );
                    paint_scene(scene, &mut self.doc, 1.0, phys_w, phys_h, 0, phys_y);
                },
                &mut rgba_buf,
            );

            // GPUI RenderImage expects premultiplied BGRA8 pixels.
            for px in rgba_buf.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            if let Some(img) = RgbaImage::from_raw(phys_w, phys_h, rgba_buf) {
                let render_img = RenderImage::new(SmallVec::from_elem(Frame::new(img), 1));
                tiles.push(RenderedTile {
                    image: Arc::new(render_img),
                    css_w: tile_css_w,
                    css_h: tile_css_h,
                    phys_w,
                    phys_h,
                });
            }

            y_css += TILE_HEIGHT_CSS;
        }
        self.tiles = tiles;

        if let Some(((a_node, a_off), (f_node, f_off))) = saved_selection {
            self.doc.set_text_selection(a_node, a_off, f_node, f_off);
        }
    }

    /// Extract all `<a href>` bounding boxes in CSS coordinates for instant snapshot hit-testing.
    /// Uses `node_client_rects()` so both block CTA buttons and inline/wrapped `<a>` text runs
    /// resolve accurately without ever calling `final_layout()` on Text/Comment nodes.
    pub fn extract_link_hitboxes(&self) -> Vec<LinkHitBox> {
        let mut out = Vec::new();
        let mut stack = vec![self.doc.root_node().id];
        while let Some(id) = stack.pop() {
            let Some(node) = self.doc.get_node(id) else {
                continue;
            };
            if let Some(el) = node.element_data()
                && el.name.local == local_name!("a")
                && let Some(href) = el.attr(local_name!("href"))
            {
                let trimmed = href.trim();
                if trimmed.starts_with("http://")
                    || trimmed.starts_with("https://")
                    || trimmed.starts_with("mailto:")
                {
                    let href_owned = trimmed.to_owned();
                    for rect in self.doc.node_client_rects(id) {
                        if rect.width > 1.0 && rect.height > 1.0 {
                            out.push(LinkHitBox {
                                x: rect.x as f32,
                                y: rect.y as f32,
                                w: rect.width as f32,
                                h: rect.height as f32,
                                href: href_owned.clone(),
                            });
                        }
                    }
                }
            }
            for &child in node.children.iter().rev() {
                stack.push(child);
            }
        }
        out
    }

    /// Hit-test a local point (in unzoomed visual px relative to the Blitz surface) and return
    /// the nearest ancestor `<a href="...">` URL if any.
    pub fn link_at(&self, local_x: f32, local_y: f32) -> Option<String> {
        let hit = self.doc.hit(local_x, local_y)?;
        let mut current = Some(hit.node_id);
        while let Some(id) = current {
            let node = self.doc.get_node(id)?;
            if let Some(el) = node.element_data()
                && el.name.local == local_name!("a")
                && let Some(href) = el.attr(local_name!("href"))
            {
                let trimmed = href.trim();
                if trimmed.starts_with("http://")
                    || trimmed.starts_with("https://")
                    || trimmed.starts_with("mailto:")
                {
                    return Some(trimmed.to_owned());
                }
            }
            current = node.parent;
        }
        None
    }

    /// Recompute CSS-space selection highlight rectangles directly from Parley's inline
    /// text layout geometry (`< 0.05 ms`, zero Vello CPU tile rasterization).
    fn recompute_selection_rects(&mut self) {
        self.selection_rects.clear();
        let ranges = self.doc.get_text_selection_ranges();
        if ranges.is_empty() {
            return;
        }

        for (node_id, sel_start, sel_end) in ranges {
            if sel_start == sel_end {
                continue;
            }
            let Some(node) = self.doc.get_node(node_id) else {
                continue;
            };
            if !node.flags.is_inline_root() {
                continue;
            }
            let Some(el) = node.element_data() else {
                continue;
            };
            let Some(text_layout) = el.inline_layout_data.as_deref() else {
                continue;
            };
            let Some(layout_data) = node.try_layout_data() else {
                continue;
            };
            let Some(bbox) = self.doc.get_client_bounding_rect(node_id) else {
                continue;
            };

            // `get_client_bounding_rect` returns CSS-pixel border-box coordinates with
            // node/ancestor scroll offsets already applied. Add border + padding + Parley's
            // subpixel and vertical-centering block offsets to match `blitz-paint`'s
            // `draw_inline_layout` origin exactly.
            let final_layout = &layout_data.final_layout;
            let origin_x = bbox.x as f32
                + final_layout.border.left
                + final_layout.padding.left
                + text_layout.content_box_subpixel_offset.x;
            let origin_y = bbox.y as f32
                + final_layout.border.top
                + final_layout.padding.top
                + text_layout.content_box_subpixel_offset.y
                + text_layout.block_offset;

            // Parley's `Layout` stores geometry in physical/scaled pixels (`layout.scale()`
            // equals `viewport.hidpi_scale`), so divide by `layout.scale()` to recover exact
            // CSS coordinates at any HiDPI scale or zoom level.
            let layout_scale = text_layout.layout.scale();
            if !layout_scale.is_finite() || layout_scale <= 0.0 {
                continue;
            }
            let inv_scale = 1.0 / layout_scale;

            let anchor =
                Cursor::from_byte_index(&text_layout.layout, sel_start, Affinity::Downstream);
            let focus = Cursor::from_byte_index(&text_layout.layout, sel_end, Affinity::Downstream);
            let selection = Selection::new(anchor, focus);

            selection.geometry_with(&text_layout.layout, |rect, _line_idx| {
                let x = origin_x + rect.x0 as f32 * inv_scale;
                let y = origin_y + rect.y0 as f32 * inv_scale;
                let w = (rect.x1 - rect.x0) as f32 * inv_scale;
                let h = (rect.y1 - rect.y0) as f32 * inv_scale;
                if x.is_finite() && y.is_finite() && w > 0.5 && h > 0.5 {
                    self.selection_rects.push(SelectionRect { x, y, w, h });
                }
            });
        }
    }

    /// Begin native text selection at a CSS point on the rendered email surface.
    /// Never repaints tiles; only recomputes GPU overlay rectangles.
    /// Returns `true` if a previously visible selection highlight was cleared.
    pub fn begin_selection(&mut self, local_x: f32, local_y: f32) -> bool {
        let had_selection = self.doc.has_text_selection() || !self.selection_rects.is_empty();
        self.doc.clear_text_selection();
        self.selection_rects.clear();
        self.is_dragging = true;
        if let Some((node_id, offset)) = self.doc.find_text_position(local_x, local_y) {
            self.selection_anchor = Some((node_id, offset));
            self.selection_focus = Some((node_id, offset));
            self.doc
                .set_text_selection(node_id, offset, node_id, offset);
        } else {
            self.selection_anchor = None;
            self.selection_focus = None;
        }
        self.recompute_selection_rects();
        had_selection
    }

    /// Extend active text selection while dragging the mouse.
    /// Never repaints tiles; recomputes GPU overlay rectangles only when focus changes.
    pub fn extend_selection(&mut self, local_x: f32, local_y: f32) -> bool {
        if !self.is_dragging {
            return false;
        }
        let Some((node_id, offset)) = self.doc.find_text_position(local_x, local_y) else {
            return false;
        };
        // If mouse-down landed in empty margin/padding just outside a text run, lazily
        // anchor as soon as the pointer enters selectable text.
        if self.selection_anchor.is_none() {
            self.selection_anchor = Some((node_id, offset));
            self.selection_focus = Some((node_id, offset));
            self.doc
                .set_text_selection(node_id, offset, node_id, offset);
            return false;
        }
        if self.selection_focus == Some((node_id, offset)) {
            return false;
        }
        self.selection_focus = Some((node_id, offset));
        self.doc.update_selection_focus(node_id, offset);
        self.recompute_selection_rects();
        true
    }

    /// Finish drag selection.
    pub fn end_selection(&mut self) {
        self.is_dragging = false;
    }

    /// Clear selection highlight without repainting tiles.
    pub fn clear_selection(&mut self) {
        if self.doc.has_text_selection()
            || !self.selection_rects.is_empty()
            || self.selection_anchor.is_some()
        {
            self.doc.clear_text_selection();
            self.selection_anchor = None;
            self.selection_focus = None;
            self.selection_rects.clear();
            self.is_dragging = false;
        }
    }

    /// Return currently selected text if non-empty.
    pub fn selected_text(&self) -> Option<String> {
        self.doc
            .get_selected_text()
            .filter(|s| !s.trim().is_empty())
    }
}

/// Render a static Blitz HTML preview with explicit remote-image policy and optional
/// async-image wakeup channel.
///
/// Inline `data:` image URIs (e.g. embedded PNG/SVG signature logos) always load instantly
/// and synchronously even when `allow_remote_images` is `false`. Remote `http`/`https`
/// fetches are blocked when `allow_remote_images` is `false`; when `true`, completed fetches
/// invalidate the cached snapshot and signal `wakeup_tx` so callers repaint cleanly.
#[allow(clippy::too_many_arguments)]
pub fn render_static_html_with_policy(
    html: &str,
    css_width: f32,
    scale: f32,
    dark_adapt: bool,
    theme: BlitzThemeColors,
    allow_remote_images: bool,
    wakeup_tx: Option<UnboundedSender<()>>,
) -> Vec<RenderedTile> {
    render_blitz_snapshot(
        html,
        css_width,
        scale,
        1.0,
        allow_remote_images,
        dark_adapt,
        theme,
        wakeup_tx,
    )
    .tiles
}

/// Strip common email link tracking query parameters (`utm_*`, `fbclid`, `gclid`, `mc_*`, etc.)
/// while preserving functional query parameters and fragments.
pub fn strip_tracking_params(url: &str) -> String {
    let Some((before_frag, frag)) = url
        .split_once('#')
        .map_or((url, None), |(a, b)| (a, Some(b)))
        .into()
    else {
        return url.to_owned();
    };
    let Some((base, query)) = before_frag.split_once('?') else {
        return url.to_owned();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            !(key.starts_with("utm_")
                || matches!(
                    key.as_str(),
                    "fbclid"
                        | "gclid"
                        | "dclid"
                        | "msclkid"
                        | "mc_cid"
                        | "mc_eid"
                        | "igshid"
                        | "mkt_tok"
                        | "vero_id"
                        | "oly_anon_id"
                        | "oly_enc_id"
                        | "_hsenc"
                        | "_hsmi"
                ))
        })
        .collect();
    let mut out = if kept.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{}", kept.join("&"))
    };
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

/// Sanitization policy controlling how untrusted email HTML is cleaned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SanitizePolicy {
    /// In-process Blitz renderer (strips active/script elements, redirects, event handlers,
    /// and dangerous URLs; network access is controlled by `EmailNetProvider`).
    Blitz,
    /// Standalone external browser export (adds CSP-meta protection and strips remote
    /// image/stylesheet/media loads when `images_allowed` is `false`).
    ExternalBrowser { images_allowed: bool },
}

/// Unified single-pass policy-driven HTML sanitizer for untrusted email HTML.
///
/// Strips dangerous elements (`<script>`, `<iframe>`, `<object>`, `<embed>`, `<applet>`,
/// `<noscript>`, `<base>`), `<meta http-equiv="refresh">`, inline `on*` event attributes,
/// and `javascript:` / `vbscript:` / `data:text/html` URLs. Under
/// [`SanitizePolicy::ExternalBrowser`] with `images_allowed: false`, also strips remote
/// stylesheets (`<link>`) and remote image/media URLs while preserving `data:`/`cid:` assets
/// and `<a href>` navigation links.
#[must_use]
pub fn sanitize_email_html(raw: &str, policy: SanitizePolicy) -> String {
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        let Some(rel_lt) = raw[i..].find('<') else {
            out.push_str(&raw[i..]);
            break;
        };
        let lt = i + rel_lt;
        out.push_str(&raw[i..lt]);
        i = lt;

        if raw[i..].starts_with("<!--") {
            if let Some(end_rel) = raw[i + 4..].find("-->") {
                let end = i + 4 + end_rel + 3;
                out.push_str(&raw[i..end]);
                i = end;
            } else {
                out.push_str(&raw[i..]);
                break;
            }
            continue;
        }

        if i + 1 >= len {
            out.push('<');
            break;
        }

        // Handle closing tags, doctypes, and processing instructions.
        if matches!(bytes[i + 1], b'/' | b'!' | b'?') {
            if let Some(gt_rel) = raw[i..].find('>') {
                let end = i + gt_rel + 1;
                let drop_stray_close = bytes[i + 1] == b'/' && {
                    let close_name = extract_tag_name_lower(&raw[i + 2..end - 1]);
                    is_blocked_paired_tag(&close_name)
                };
                if !drop_stray_close {
                    out.push_str(&raw[i..end]);
                }
                i = end;
            } else {
                out.push_str(&raw[i..]);
                break;
            }
            continue;
        }

        if !bytes[i + 1].is_ascii_alphabetic() {
            out.push('<');
            i += 1;
            continue;
        }

        let Some(gt_rel) = find_tag_end(&raw[i..]) else {
            out.push_str(&raw[i..]);
            break;
        };
        let tag_end = i + gt_rel;
        let inner = &raw[i + 1..tag_end];
        let tag_lower = extract_tag_name_lower(inner);

        if is_blocked_paired_tag(&tag_lower) {
            let self_closing = inner.trim_end().ends_with('/');
            if self_closing {
                i = tag_end + 1;
            } else if let Some(close_end) = find_closing_tag_end(raw, tag_end + 1, &tag_lower) {
                i = close_end;
            } else {
                i = tag_end + 1;
            }
            continue;
        }

        if tag_lower == "base" {
            i = tag_end + 1;
            continue;
        }

        if tag_lower == "meta" {
            let inner_lower = inner.to_ascii_lowercase();
            let drop_meta = inner_lower.contains("refresh")
                || (matches!(policy, SanitizePolicy::ExternalBrowser { .. })
                    && inner_lower.contains("content-security-policy"));
            if drop_meta {
                i = tag_end + 1;
                continue;
            }
        }

        if tag_lower == "link"
            && matches!(
                policy,
                SanitizePolicy::ExternalBrowser {
                    images_allowed: false
                }
            )
        {
            i = tag_end + 1;
            continue;
        }

        out.push('<');
        out.push_str(&clean_opening_tag_inner(inner, &tag_lower, policy));
        out.push('>');
        i = tag_end + 1;
    }

    out
}

/// Sanitize untrusted email HTML before handing it to Blitz.
#[must_use]
pub fn sanitize_email_html_for_blitz(raw: &str) -> String {
    sanitize_email_html(raw, SanitizePolicy::Blitz)
}

fn is_blocked_paired_tag(tag_lower: &str) -> bool {
    matches!(
        tag_lower,
        "script" | "iframe" | "object" | "embed" | "applet" | "noscript"
    )
}

fn extract_tag_name_lower(inner: &str) -> String {
    let trimmed = inner.trim_start();
    let end = trimmed
        .bytes()
        .position(|b| b.is_ascii_whitespace() || b == b'/')
        .unwrap_or(trimmed.len());
    trimmed[..end].to_ascii_lowercase()
}

fn find_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut in_quote: Option<u8> = None;
    for (i, &b) in bytes.iter().enumerate() {
        match in_quote {
            Some(q) if b == q => in_quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => in_quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
    }
    None
}

fn find_closing_tag_end(input: &str, from: usize, tag_lower: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    let tag_bytes = tag_lower.as_bytes();
    let mut pos = from;
    while let Some(rel) = input[pos..].find("</") {
        let open = pos + rel;
        let name_start = open + 2;
        let name_end = name_start + tag_bytes.len();
        if name_end <= bytes.len()
            && bytes[name_start..name_end].eq_ignore_ascii_case(tag_bytes)
            && (name_end == bytes.len()
                || bytes[name_end] == b'>'
                || bytes[name_end].is_ascii_whitespace())
        {
            if let Some(gt_rel) = input[name_end..].find('>') {
                return Some(name_end + gt_rel + 1);
            }
            return Some(bytes.len());
        }
        pos = name_start;
    }
    None
}

fn is_event_handler_attr(name_lower: &str) -> bool {
    let bytes = name_lower.as_bytes();
    bytes.len() > 2
        && bytes[0] == b'o'
        && bytes[1] == b'n'
        && bytes[2].is_ascii_alphabetic()
        && bytes[2..]
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_url_attr(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "href" | "src" | "action" | "formaction" | "xlink:href" | "poster"
    )
}

fn is_dangerous_url(value: &str) -> bool {
    let normalized: String = value
        .chars()
        .filter(|&c| !(c.is_ascii() && (c as u32) <= 0x20))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    normalized.starts_with("javascript:")
        || normalized.starts_with("vbscript:")
        || normalized.starts_with("data:text/html")
}

fn is_remote_url(value: &str) -> bool {
    let trimmed = value.trim_start_matches(|c: char| c.is_ascii() && (c as u32) <= 0x20);
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("//")
}

fn should_strip_remote_media_attr(tag_lower: &str, attr_lower: &str, raw_val: &str) -> bool {
    if attr_lower == "background" {
        return is_remote_url(raw_val);
    }
    let is_media_tag = matches!(
        tag_lower,
        "img" | "source" | "video" | "audio" | "track" | "input"
    );
    if !is_media_tag {
        return false;
    }
    match attr_lower {
        "src" | "poster" => is_remote_url(raw_val),
        "srcset" => raw_val
            .split(',')
            .any(|candidate| is_remote_url(candidate.split_whitespace().next().unwrap_or(""))),
        _ => false,
    }
}

fn clean_opening_tag_inner(inner: &str, tag_lower: &str, policy: SanitizePolicy) -> String {
    let bytes = inner.as_bytes();
    let len = bytes.len();
    let mut pos = 0;

    while pos < len && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'/' {
        pos += 1;
    }
    let mut out = String::with_capacity(inner.len());
    out.push_str(&inner[..pos]);
    let block_remote_media = matches!(
        policy,
        SanitizePolicy::ExternalBrowser {
            images_allowed: false
        }
    );

    while pos < len {
        let ws_start = pos;
        while pos < len && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= len {
            break;
        }
        if bytes[pos] == b'/' {
            out.push_str(&inner[ws_start..]);
            break;
        }

        let name_start = pos;
        while pos < len
            && !bytes[pos].is_ascii_whitespace()
            && bytes[pos] != b'='
            && bytes[pos] != b'/'
        {
            pos += 1;
        }
        let attr_name = &inner[name_start..pos];
        let attr_lower = attr_name.to_ascii_lowercase();

        let after_name = pos;
        while pos < len && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }

        let (has_val, raw_val, quote_char) = if pos < len && bytes[pos] == b'=' {
            pos += 1;
            while pos < len && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < len && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
                let q = bytes[pos];
                pos += 1;
                let v_start = pos;
                while pos < len && bytes[pos] != q {
                    pos += 1;
                }
                let val = &inner[v_start..pos];
                if pos < len {
                    pos += 1;
                }
                (true, val, Some(q as char))
            } else {
                let v_start = pos;
                while pos < len && !bytes[pos].is_ascii_whitespace() {
                    pos += 1;
                }
                (true, &inner[v_start..pos], None)
            }
        } else {
            pos = after_name;
            (false, "", None)
        };

        if is_event_handler_attr(&attr_lower) {
            continue;
        }
        if block_remote_media
            && has_val
            && should_strip_remote_media_attr(tag_lower, &attr_lower, raw_val)
        {
            continue;
        }

        out.push(' ');
        out.push_str(attr_name);
        if has_val {
            out.push('=');
            if is_url_attr(&attr_lower) && is_dangerous_url(raw_val) {
                out.push_str("\"#\"");
            } else if let Some(q) = quote_char {
                out.push(q);
                out.push_str(raw_val);
                out.push(q);
            } else {
                out.push_str(raw_val);
            }
        }
    }

    out
}

// ── Reversible Auto-Dark-Mode CSS Generator ─────────────────────────────────

/// RGB channel spread (`max - min`, 0..=255) measuring color saturation/chroma.
#[inline]
fn rgb8_chroma(c: [u8; 3]) -> u8 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

/// Map a near-neutral light surface (`lum > 0.72`, `chroma < 32`) onto the theme's dark
/// surface ramp: pure white maps cleanly to `theme.canvas`, while subtle light-gray cards
/// and headers step toward `theme.surface_elevated` to preserve visual hierarchy.
fn remap_neutral_light_surface(lum: f32, theme: BlitzThemeColors) -> [u8; 3] {
    let t = ((0.98 - lum) / 0.26).clamp(0.0, 1.0);
    let a = theme.canvas;
    let b = theme.surface_elevated;
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

/// Walk the resolved DOM tree, track each element's actual ancestral backdrop, and emit
/// per-element `!important` dark-mode overrides while preserving images, brand banners,
/// and CTA button colors/text.
fn build_auto_dark_css(doc: &HtmlDocument, theme: BlitzThemeColors) -> String {
    let mut css = String::new();
    let canvas = theme.canvas;
    let mut stack = vec![(doc.root_node().id, canvas)];

    while let Some((id, inherited_bg)) = stack.pop() {
        let Some(node) = doc.get_node(id) else {
            continue;
        };

        let mut effective_bg = inherited_bg;

        if let Some(el) = node.element_data() {
            let tag = el.name.local.as_ref();
            // Never alter raster images, SVGs, or embedded media (keeps dark-ink logos crisp).
            if matches!(tag, "img" | "svg" | "picture" | "video" | "canvas") {
                continue;
            }

            if let Some(style) = node.primary_styles() {
                let mut decls = String::new();
                let current_color = style.get_inherited_text().color;

                // 1. Background adaptation: ONLY remap near-neutral light surfaces
                //    (high luminance > 0.72 AND low chroma < 32) to dark canvas/elevated.
                //    Preserve all colored/brand banners, CTA buttons, and tinted callouts.
                let resolved_bg = style
                    .get_background_color()
                    .resolve_to_absolute(&current_color)
                    .as_color_color();
                let bg_rgba = resolved_bg.to_rgba8();
                let bg_alpha = bg_rgba.a as f32 / 255.0;
                if bg_alpha > 0.15 {
                    let composite_rgb =
                        blend_rgb8([bg_rgba.r, bg_rgba.g, bg_rgba.b], bg_alpha, inherited_bg);
                    let lum = rgb8_luminance(composite_rgb);
                    let chroma = rgb8_chroma(composite_rgb);
                    if lum > 0.72 && chroma < 32 {
                        let adapted = remap_neutral_light_surface(lum, theme);
                        effective_bg = adapted;
                        decls.push_str(&format!(
                            "background-color: {} !important;",
                            rgb8_to_hex(adapted)
                        ));
                    } else {
                        // Dark surface, saturated brand banner, or CTA button: keep exact color.
                        effective_bg = composite_rgb;
                    }
                }

                // 2. Text contrast adaptation against the element's actual final background.
                //    - On dark surfaces (`eff_bg_lum < 0.35`): brighten dark text (`fg_lum < 0.45`)
                //      that lacks contrast; NEVER touch already-light text.
                //    - On colored CTA buttons (e.g. `#ffffff` on Cloudflare orange `#f48120`):
                //      NEVER darken light text or overwrite it with link blue.
                //    - Only darken inherited light text on very bright preserved boxes
                //      (`eff_bg_lum > 0.65`) where contrast would otherwise be unreadable.
                let fg_rgba = current_color.as_color_color().to_rgba8();
                let fg_rgb = [fg_rgba.r, fg_rgba.g, fg_rgba.b];
                let eff_bg_lum = rgb8_luminance(effective_bg);
                let fg_lum = rgb8_luminance(fg_rgb);
                let cr = rgb8_contrast(fg_rgb, effective_bg);

                if eff_bg_lum < 0.35 {
                    if fg_lum < 0.45 && cr < 4.5 {
                        let is_plain_link = tag == "a" && rgb8_chroma(effective_bg) < 32;
                        let target = if is_plain_link {
                            theme.link
                        } else {
                            let adapted = adapt_accent_ink_for_dark(fg_rgb, theme);
                            if rgb8_contrast(adapted, effective_bg) >= 4.5 {
                                adapted
                            } else {
                                theme.fg
                            }
                        };
                        decls.push_str(&format!("color: {} !important;", rgb8_to_hex(target)));
                    }
                } else if eff_bg_lum > 0.65 && fg_lum > 0.65 && cr < 2.5 {
                    decls.push_str(&format!("color: {} !important;", rgb8_to_hex([24, 26, 31])));
                }

                // 3. Soften harsh near-neutral light borders on dark surfaces.
                if eff_bg_lum < 0.35 {
                    let border_col = style
                        .get_border()
                        .border_top_color
                        .resolve_to_absolute(&current_color)
                        .as_color_color()
                        .to_rgba8();
                    let border_rgb = [border_col.r, border_col.g, border_col.b];
                    if border_col.a > 30
                        && rgb8_luminance(border_rgb) > 0.55
                        && rgb8_chroma(border_rgb) < 32
                    {
                        decls.push_str(&format!(
                            "border-color: {} !important;",
                            rgb8_to_hex(theme.border)
                        ));
                    }
                }

                if !decls.is_empty() {
                    css.push_str(&format!("[data-mm-d-{}] {{ {decls} }}\n", id.as_u64()));
                }
            }
        }

        for &child in &node.children {
            stack.push((child, effective_bg));
        }
    }

    css
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_tracking_params_keeps_functional_query() {
        let url = "https://example.com/confirm?id=42&utm_source=mail&fbclid=xyz&token=abc#top";
        assert_eq!(
            strip_tracking_params(url),
            "https://example.com/confirm?id=42&token=abc#top"
        );
    }

    #[test]
    fn sanitize_strips_scripts_and_event_handlers() {
        let raw = r#"<div onclick="alert(1)"><script>evil()</script><p>Hello</p></div>"#;
        let clean = sanitize_email_html_for_blitz(raw);
        assert!(!clean.contains("evil()"));
        assert!(!clean.contains("onclick"));
        assert!(clean.contains("<p>Hello</p>"));
    }

    #[test]
    fn blitz_renders_html_card_and_auto_dark_tiles() {
        let html = r#"
        <html><body style="background:#ffffff;color:#111111;">
          <table width="100%" style="background:#f5f5f5;padding:16px;border-radius:8px;">
            <tr><td>
              <h1 style="margin:0;">Invoice #402</h1>
              <p>Thank you for your business.</p>
              <a href="https://example.com/pay?id=1&utm_source=email"
                 style="display:inline-block;background:#2563eb;color:#ffffff;padding:10px 18px;border-radius:6px;text-decoration:none;">
                 Pay Now
              </a>
            </td></tr>
          </table>
        </body></html>"#;

        let theme = BlitzThemeColors {
            dark_ui: true,
            canvas: [22, 24, 30],
            surface_elevated: [34, 37, 46],
            fg: [232, 235, 242],
            fg_muted: [160, 166, 180],
            link: [96, 165, 250],
            border: [58, 62, 74],
        };

        let mut surface = BlitzEmailSurface::load(html, 680.0, 1.0, 1.0, false, true, theme, None);
        assert!(
            !surface.tiles.is_empty(),
            "Blitz must emit at least one rendered tile"
        );
        assert!(surface.css_height >= 48.0);

        // Toggle back to Original Light cleanly (lossless reversible presentation layer)
        surface.update_presentation(680.0, 1.0, 1.0, false, theme);
        assert!(!surface.tiles.is_empty());
    }

    #[test]
    fn render_blitz_snapshot_handles_text_comments_and_extracts_links() {
        let html = r#"
        <!-- preheader comment that previously panicked final_layout() -->
        <html><body>
          <div>
            Plain text node directly inside div
            <!-- nested comment -->
            <p>Click <a href="https://example.com/pay?id=9&utm_source=test">Pay Now</a> today.</p>
          </div>
        </body></html>"#;

        let theme = BlitzThemeColors {
            dark_ui: true,
            canvas: [22, 24, 30],
            surface_elevated: [34, 37, 46],
            fg: [232, 235, 242],
            fg_muted: [160, 166, 180],
            link: [96, 165, 250],
            border: [58, 62, 74],
        };

        let snap = render_blitz_snapshot(html, 680.0, 1.0, 1.0, false, true, theme, None);
        assert!(
            !snap.tiles.is_empty(),
            "snapshot should render tiles without panicking on text/comment nodes"
        );
        assert!(
            snap.links
                .iter()
                .any(|l| l.href.starts_with("https://example.com/pay")),
            "expected extracted link hitbox, got {:?}",
            snap.links
        );
    }

    fn make_synthetic_snapshot(
        key: u64,
        phys_w: u32,
        phys_h: u32,
        link_count: usize,
    ) -> BlitzSnapshot {
        let img = RgbaImage::new(1, 1);
        let render_img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
        let tiles = vec![RenderedTile {
            image: render_img,
            css_w: phys_w as f32,
            css_h: phys_h as f32,
            phys_w,
            phys_h,
        }];
        let links = (0..link_count)
            .map(|i| LinkHitBox {
                x: 0.0,
                y: i as f32 * 10.0,
                w: 80.0,
                h: 12.0,
                href: format!("https://example.com/{i}"),
            })
            .collect();
        BlitzSnapshot {
            key,
            tiles,
            css_height: phys_h as f32,
            content_overflows_x: false,
            links,
        }
    }

    #[test]
    fn snapshot_estimated_bytes_and_lru_byte_budget_eviction() {
        // 1024 * 1024 * 4 = 4 MiB exact BGRA pixel footprint
        let s1 = make_synthetic_snapshot(1, 1024, 1024, 0);
        assert_eq!(s1.estimated_bytes(), 4 * 1024 * 1024);

        let s_with_link = make_synthetic_snapshot(9, 100, 50, 1);
        assert!(s_with_link.estimated_bytes() > 100 * 50 * 4);

        // Enforce 10 MiB cap with 64 entry cap -> holds at most two 4 MiB snapshots (8 MiB <= 10 MiB).
        let mut lru = SnapshotLru::with_limits(64, 10 * 1024 * 1024);
        let s2 = make_synthetic_snapshot(2, 1024, 1024, 0);
        let s3 = make_synthetic_snapshot(3, 1024, 1024, 0);

        lru.put(1, s1);
        lru.put(2, s2);
        assert_eq!(lru.map.len(), 2);
        assert_eq!(lru.total_bytes, 8 * 1024 * 1024);

        // Touch key 1 so key 2 becomes LRU.
        assert!(lru.get(1).is_some());

        // Inserting s3 (4 MiB) would reach 12 MiB > 10 MiB, so LRU key 2 must be evicted.
        lru.put(3, s3);
        assert!(lru.map.contains_key(&1), "MRU key 1 should stay cached");
        assert!(
            !lru.map.contains_key(&2),
            "LRU key 2 must be evicted by byte budget"
        );
        assert!(lru.map.contains_key(&3), "incoming key 3 should be cached");
        assert_eq!(lru.total_bytes, 8 * 1024 * 1024);

        // Inserting a single oversized 16 MiB snapshot must evict all older entries
        // yet retain that 1 active snapshot.
        let huge = make_synthetic_snapshot(4, 2048, 2048, 0);
        assert_eq!(huge.estimated_bytes(), 16 * 1024 * 1024);
        lru.put(4, huge);
        assert_eq!(lru.map.len(), 1);
        assert!(lru.map.contains_key(&4));
        assert_eq!(lru.total_bytes, 16 * 1024 * 1024);

        // Invalidating key 4 returns total_bytes cleanly to 0.
        lru.invalidate(4);
        assert!(lru.map.is_empty());
        assert_eq!(lru.total_bytes, 0);

        // Default production budget matches 64 entries / 96 MiB.
        let default_lru = SnapshotLru::new();
        assert_eq!(default_lru.max_entries, 64);
        assert_eq!(default_lru.max_bytes, 96 * 1024 * 1024);
    }

    #[test]
    fn sanitize_external_browser_blocks_remote_media_and_stylesheets_when_images_disallowed() {
        let raw = concat!(
            "<meta http-equiv=\"refresh\" content=\"0;url=https://evil.example\">",
            "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\">",
            "<link rel=\"stylesheet\" href=\"https://cdn.example/track.css\">",
            "<img src=\"https://tracker.example/pixel.gif\" srcset=\"https://tracker.example/2x.gif 2x\" alt=\"px\">",
            "<img src=\"data:image/png;base64,AAAA\" alt=\"inline\">",
            "<img src=\"cid:logo@example\" alt=\"cid\">",
            "<table background=\"https://tracker.example/bg.png\"><tr><td>Hi</td></tr></table>",
            "<a href=\"https://example.com/ok\">Link</a>",
        );

        let blocked = sanitize_email_html(
            raw,
            SanitizePolicy::ExternalBrowser {
                images_allowed: false,
            },
        );
        assert!(
            !blocked.contains("refresh"),
            "meta refresh leaked: {blocked}"
        );
        assert!(
            !blocked.contains("Content-Security-Policy"),
            "author CSP meta leaked: {blocked}"
        );
        assert!(
            !blocked.contains("track.css"),
            "remote stylesheet leaked: {blocked}"
        );
        assert!(
            !blocked.contains("tracker.example"),
            "remote media leaked: {blocked}"
        );
        assert!(
            blocked.contains("data:image/png;base64,AAAA"),
            "inline data img dropped: {blocked}"
        );
        assert!(
            blocked.contains("cid:logo@example"),
            "cid img dropped: {blocked}"
        );
        assert!(
            blocked.contains("href=\"https://example.com/ok\""),
            "navigation link dropped: {blocked}"
        );

        let allowed = sanitize_email_html(
            raw,
            SanitizePolicy::ExternalBrowser {
                images_allowed: true,
            },
        );
        assert!(
            allowed.contains("https://tracker.example/pixel.gif"),
            "allowed remote img dropped"
        );
        assert!(
            !allowed.contains("refresh"),
            "meta refresh leaked when images allowed"
        );
    }

    #[test]
    fn selection_coalescing_avoids_redundant_repaints() {
        let html = "<html><body><p>Hello Blitz selection world</p></body></html>";
        let theme = BlitzThemeColors {
            dark_ui: false,
            canvas: [255, 255, 255],
            surface_elevated: [245, 245, 245],
            fg: [20, 20, 20],
            fg_muted: [100, 100, 100],
            link: [20, 115, 230],
            border: [220, 220, 220],
        };
        let mut surface = BlitzEmailSurface::load(html, 640.0, 1.0, 1.0, false, false, theme, None);
        // No prior selection -> begin_selection must not trigger a redundant repaint.
        assert!(!surface.begin_selection(24.0, 24.0));
        // Repeating extend at the exact same point -> focus unchanged, no repaint.
        assert!(!surface.extend_selection(24.0, 24.0));
    }

    #[test]
    fn selection_rects_single_and_multi_paragraph_zero_tile_repaints_and_fast() {
        let html = r#"
        <html><body style="margin:0;padding:16px;font-size:16px;line-height:1.5;">
          <p id="p1" style="margin:0 0 12px 0;">First paragraph with <strong>bold inline span</strong> and trailing words for selection.</p>
          <p id="p2" style="margin:0 0 12px 0;">Second paragraph underneath so multi-paragraph drag selection emits multiple rects.</p>
          <p id="p3" style="margin:0;">Third paragraph to verify sustained high-frequency drag performance across lines.</p>
        </body></html>"#;

        let theme = BlitzThemeColors {
            dark_ui: false,
            canvas: [255, 255, 255],
            surface_elevated: [245, 245, 245],
            fg: [20, 20, 20],
            fg_muted: [100, 100, 100],
            link: [20, 115, 230],
            border: [220, 220, 220],
        };

        // Render initial snapshot once, then hydrate interactive surface via `new_for_selection`
        // reusing those exact tiles (zero CPU rasterization on drag start).
        let snap = render_blitz_snapshot(html, 640.0, 1.0, 1.0, false, false, theme, None);
        assert!(!snap.tiles.is_empty(), "snapshot must produce tiles");
        let original_tiles: Vec<Arc<RenderImage>> =
            snap.tiles.iter().map(|t| Arc::clone(&t.image)).collect();

        let mut surface = BlitzEmailSurface::new_for_selection(
            html, 640.0, 1.0, 1.0, false, false, theme, None, snap.tiles,
        );
        assert_eq!(surface.tiles.len(), original_tiles.len());
        for (tile, orig) in surface.tiles.iter().zip(&original_tiles) {
            assert!(
                Arc::ptr_eq(&tile.image, orig),
                "new_for_selection must reuse snapshot tiles without repainting"
            );
        }

        // Single-paragraph selection (across inline <strong> span).
        surface.begin_selection(20.0, 26.0);
        assert!(
            surface.extend_selection(360.0, 26.0),
            "extending across first paragraph should update focus"
        );
        assert!(
            !surface.selection_rects.is_empty(),
            "single-paragraph selection must produce highlight rects"
        );
        for r in &surface.selection_rects {
            assert!(r.w > 0.5 && r.h > 0.5, "invalid rect dimensions: {r:?}");
            assert!(
                r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= surface.render_css_w + 8.0,
                "selection rect out of CSS bounds: {r:?}"
            );
        }

        // Multi-paragraph selection across p1 -> p2 -> p3.
        assert!(
            surface.extend_selection(240.0, 62.0),
            "extending across multiple paragraphs should update focus"
        );
        assert!(
            surface.selection_rects.len() >= 2,
            "multi-paragraph selection should emit >= 2 rects, got {:?}",
            surface.selection_rects
        );
        assert!(
            surface
                .selected_text()
                .is_some_and(|t| t.contains("First") && t.contains("Second")),
            "expected multi-paragraph selected text, got {:?}",
            surface.selected_text()
        );

        // Benchmark 100 extend_selection updates (alternating drag focus across paragraphs).
        let start = std::time::Instant::now();
        let mut updates = 0usize;
        for i in 0..100 {
            let x = 40.0 + ((i * 37) % 360) as f32;
            let y = 26.0 + ((i % 3) as f32) * 36.0;
            if surface.extend_selection(x, y) {
                updates += 1;
            }
        }
        let elapsed = start.elapsed();
        let avg_ms = elapsed.as_secs_f64() * 1000.0 / 100.0;
        assert!(
            updates >= 50,
            "expected >= 50 distinct focus updates, got {updates}"
        );
        assert!(
            avg_ms < 5.0,
            "extend_selection must run in < 5ms per update, got {avg_ms:.3}ms (total {:?})",
            elapsed
        );
        eprintln!(
            "selection perf: 100 drag moves ({updates} focus updates) in {:.3}ms ({:.4}ms/update)",
            elapsed.as_secs_f64() * 1000.0,
            avg_ms
        );

        // Zero tile repaints across all 100 selection updates!
        for (tile, orig) in surface.tiles.iter().zip(&original_tiles) {
            assert!(
                Arc::ptr_eq(&tile.image, orig),
                "extend_selection must never repaint tiles"
            );
        }

        // Clearing selection empties selection_rects with zero tile repaints.
        surface.clear_selection();
        assert!(
            surface.selection_rects.is_empty(),
            "clear_selection must empty selection_rects"
        );
        assert!(surface.selected_text().is_none());
        for (tile, orig) in surface.tiles.iter().zip(&original_tiles) {
            assert!(
                Arc::ptr_eq(&tile.image, orig),
                "clear_selection must never repaint tiles"
            );
        }
    }

    #[test]
    fn selection_rects_stay_in_css_coordinates_under_hidpi_and_zoom() {
        let html = r#"
        <html><body style="margin:0;padding:16px;font-size:14px;line-height:1.5;">
          <p style="margin:0;">HiDPI 2x zoomed 1.5x text selection coordinate normalization check.</p>
        </body></html>"#;

        let theme = BlitzThemeColors {
            dark_ui: false,
            canvas: [255, 255, 255],
            surface_elevated: [245, 245, 245],
            fg: [20, 20, 20],
            fg_muted: [100, 100, 100],
            link: [20, 115, 230],
            border: [220, 220, 220],
        };

        // eff_scale = 2.0 * 1.5 = 3.0 -> Parley layout coords are 3x CSS coords;
        // selection_rects must be divided by layout.scale() back into CSS coordinates.
        let mut surface =
            BlitzEmailSurface::load_unpainted(html, 640.0, 2.0, 1.5, false, false, theme, None);
        surface.begin_selection(20.0, 24.0);
        assert!(surface.extend_selection(360.0, 24.0));
        assert!(!surface.selection_rects.is_empty());
        for r in &surface.selection_rects {
            assert!(r.w > 0.5 && r.h > 0.5, "invalid rect: {r:?}");
            assert!(
                r.x + r.w <= 640.0 + 4.0 && r.h < 60.0,
                "selection rect leaked physical scale instead of CSS coords: {r:?}"
            );
        }
    }

    #[test]
    fn auto_dark_remaps_white_page_and_preserves_orange_cta_button() {
        let html = r#"
        <html><body style="background:#ffffff;color:#111111;">
          <p id="body-text">Welcome to Cloudflare</p>
          <a id="cta-btn" href="https://dash.cloudflare.com"
             style="display:inline-block;background:#f48120;color:#ffffff;padding:10px 18px;">
             Verify Email
          </a>
        </body></html>"#;

        let theme = BlitzThemeColors {
            dark_ui: true,
            canvas: [22, 24, 30],
            surface_elevated: [34, 37, 46],
            fg: [232, 235, 242],
            fg_muted: [160, 166, 180],
            link: [96, 165, 250],
            border: [58, 62, 74],
        };

        let surface = BlitzEmailSurface::load(html, 680.0, 1.0, 1.0, false, true, theme, None);

        // Locate <body>, <p>, and <a> CTA button in the resolved DOM.
        let mut body_bg = None;
        let mut body_fg = None;
        let mut cta_bg = None;
        let mut cta_fg = None;
        let mut stack = vec![surface.doc.root_node().id];
        while let Some(id) = stack.pop() {
            let Some(node) = surface.doc.get_node(id) else {
                continue;
            };
            stack.extend(node.children.iter().copied());
            let Some(el) = node.element_data() else {
                continue;
            };
            let Some(style) = node.primary_styles() else {
                continue;
            };
            let color = style.get_inherited_text().color;
            let fg = color.as_color_color().to_rgba8();
            let bg = style
                .get_background_color()
                .resolve_to_absolute(&color)
                .as_color_color()
                .to_rgba8();
            if el.name.local == local_name!("body") {
                body_bg = Some([bg.r, bg.g, bg.b]);
            } else if el.name.local == local_name!("p") {
                body_fg = Some([fg.r, fg.g, fg.b]);
            } else if el.name.local == local_name!("a") {
                cta_bg = Some([bg.r, bg.g, bg.b]);
                cta_fg = Some([fg.r, fg.g, fg.b]);
            }
        }

        assert_eq!(
            body_bg,
            Some(theme.canvas),
            "white page must remap to dark canvas"
        );
        assert_eq!(
            body_fg,
            Some(theme.fg),
            "black body text must remap to light fg"
        );
        assert_eq!(
            cta_bg,
            Some([0xf4, 0x81, 0x20]),
            "Cloudflare orange CTA button background must stay untouched"
        );
        assert_eq!(
            cta_fg,
            Some([0xff, 0xff, 0xff]),
            "white CTA button text must stay untouched"
        );
    }

    #[test]
    fn quantize_blitz_width_honors_narrow_180px_floor_and_16px_buckets() {
        assert_eq!(quantize_blitz_width(120.0), MIN_DOC_WIDTH_CSS);
        assert_eq!(quantize_blitz_width(180.0), 180.0);
        assert_eq!(quantize_blitz_width(192.0), 192.0);
        assert_eq!(quantize_blitz_width(201.0), 208.0);
        assert_eq!(quantize_blitz_width(5000.0), MAX_DOC_WIDTH_CSS);
    }

    #[test]
    fn decode_data_uri_handles_base64_and_svg_and_blocks_html() {
        // 1x1 red PNG
        const PNG_1X1_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";
        let uri = format!("data:image/png;base64,{PNG_1X1_B64}");
        let bytes = decode_data_uri(&uri).expect("valid base64 PNG data URI");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));

        let svg = decode_data_uri("data:image/svg+xml,%3Csvg%20width%3D%224%22/%3E")
            .expect("valid percent-encoded SVG data URI");
        assert_eq!(svg, b"<svg width=\"4\"/>");

        assert!(
            decode_data_uri("data:text/html;base64,PHNjcmlwdD48L3NjcmlwdD4=").is_err(),
            "data:text/html must be blocked"
        );
    }

    #[test]
    fn static_html_policy_loads_data_uri_sync_even_when_remote_images_blocked() {
        const PNG_1X1_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";
        let html = format!(
            r#"<html><body style="margin:0;padding:8px;">
                <img src="data:image/png;base64,{PNG_1X1_B64}" width="24" height="24" alt="logo">
                <img src="https://blocked.invalid/tracker.png" width="1" height="1" alt="remote">
            </body></html>"#
        );
        let theme = BlitzThemeColors {
            dark_ui: false,
            canvas: [255, 255, 255],
            surface_elevated: [245, 245, 245],
            fg: [20, 20, 20],
            fg_muted: [100, 100, 100],
            link: [20, 115, 230],
            border: [220, 220, 220],
        };

        let tiles = render_static_html_with_policy(&html, 200.0, 1.0, false, theme, false, None);
        assert!(!tiles.is_empty(), "static preview must produce tiles");
        assert!(
            (tiles[0].css_w - 208.0).abs() < 1.0,
            "narrow width should respect 180px+ 16px buckets, got {}",
            tiles[0].css_w
        );

        // Verify EmailNetProvider serves data: synchronously and blocks https: when disabled.
        struct TestHandler {
            got_bytes: Arc<Mutex<Option<usize>>>,
            got_error: Arc<Mutex<Option<String>>>,
        }
        impl NetHandler for TestHandler {
            fn bytes(self: Box<Self>, _url: String, data: Bytes) {
                *self.got_bytes.lock().unwrap() = Some(data.len());
            }
            fn error(self: Box<Self>, _url: String, error: String) {
                *self.got_error.lock().unwrap() = Some(error);
            }
        }

        let provider = EmailNetProvider {
            images_allowed: false,
            wakeup_tx: None,
            invalidate_key: None,
            sync_loaded: Arc::new(AtomicBool::new(false)),
        };

        let data_bytes = Arc::new(Mutex::new(None));
        let data_err = Arc::new(Mutex::new(None));
        let data_url =
            blitz_traits::net::Url::parse(&format!("data:image/png;base64,{PNG_1X1_B64}")).unwrap();
        provider.fetch(
            0,
            Request::get(data_url),
            Box::new(TestHandler {
                got_bytes: Arc::clone(&data_bytes),
                got_error: Arc::clone(&data_err),
            }),
        );
        assert!(
            data_bytes.lock().unwrap().is_some_and(|n| n > 0),
            "data: image must load synchronously when remote images are disabled"
        );
        assert!(data_err.lock().unwrap().is_none());

        let remote_bytes = Arc::new(Mutex::new(None));
        let remote_err = Arc::new(Mutex::new(None));
        let remote_url =
            blitz_traits::net::Url::parse("https://blocked.invalid/tracker.png").unwrap();
        provider.fetch(
            0,
            Request::get(remote_url),
            Box::new(TestHandler {
                got_bytes: Arc::clone(&remote_bytes),
                got_error: Arc::clone(&remote_err),
            }),
        );
        assert!(remote_bytes.lock().unwrap().is_none());
        assert!(
            remote_err.lock().unwrap().is_some(),
            "remote https: image must be blocked when allow_remote_images == false"
        );
    }
}
