//! MegaMail desktop entrypoint: CLI dispatch (`mcp`, `--demo`, `--help`) and pure GPU-native
//! GPUI Kit 1.1 + GPUI Fast application boot (native Wayland with X11 fallback).

mod store;
mod ui;
mod views;

use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use gpui_kit::http_client::{self, AsyncBody, HttpClient};
use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};

use crate::store::{MailStore, run_mcp_stdio};
use crate::views::workspace::WorkspaceView;

const USAGE: &str = "\
MegaMail — Linux-first native email client (GPUI Fast + Adobe Spectrum 2)

Usage:
  megamail              Launch MegaMail desktop UI
  megamail --demo       Launch with built-in demo mailbox
  megamail organize [--apply]
                        Run server-side Auto-Rules (dry-run by default; --apply mutates IMAP)
  megamail mcp          Run MCP stdio server
  megamail mcp --read-only
                        Run MCP stdio server in read-only mode
  megamail --help       Show this help text
";

fn run_organize_cli(apply: bool) -> i32 {
    let rules = crate::store::RuleStore::load_or_seed();
    let server_rules = rules.to_server_rules();
    let accounts = match megamail_core::config::load_profiles_existing() {
        Ok(a) if !a.is_empty() => a,
        Ok(_) => {
            eprintln!("No configured MegaMail accounts found.");
            return 1;
        }
        Err(e) => {
            eprintln!("Failed to load accounts: {e}");
            return 1;
        }
    };
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        eprintln!("Failed to initialize async runtime.");
        return 1;
    };
    println!(
        "MegaMail Auto-Organize ({}) — {} account(s), {} enabled server rule(s)",
        if apply { "LIVE APPLY" } else { "DRY-RUN" },
        accounts.len(),
        server_rules.len()
    );
    let mut failed = 0usize;
    rt.block_on(async {
        for (acc_id, acct) in accounts {
            match megamail_core::worker::organize_account_imap(acc_id, &acct, &server_rules, apply)
                .await
            {
                Ok(rep) => {
                    println!(
                        "\n[{}] gmail={} trashed={} de_importanted={} labeled={}",
                        rep.account_email,
                        rep.is_gmail,
                        rep.total_trashed,
                        rep.total_de_importanted,
                        rep.total_labeled
                    );
                    for st in rep.stats {
                        if st.matched > 0 || st.applied > 0 {
                            println!(
                                "  - {}: matched={} applied={}",
                                st.rule_name, st.matched, st.applied
                            );
                        }
                    }
                    for w in rep.warnings {
                        eprintln!("  [WARN] {w}");
                    }
                }
                Err(e) => {
                    failed += 1;
                    eprintln!("[{}] ERROR: {e}", acct.email);
                }
            }
        }
    });
    if failed == 0 { 0 } else { 1 }
}

/// Lightweight async `HttpClient` backed by `ureq` so GPUI Kit's native GPU `TextView::html`
/// fetches remote `https://` email images off the UI thread without needing WebKitGTK.
struct UreqHttpClient {
    agent: ureq::Agent,
    user_agent: http_client::http::HeaderValue,
}

impl UreqHttpClient {
    fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(6))
            .timeout_read(Duration::from_secs(12))
            .redirects(5)
            .user_agent("MegaMail/0.1")
            .build();
        Self {
            agent,
            user_agent: http_client::http::HeaderValue::from_static("MegaMail/0.1"),
        }
    }
}

impl HttpClient for UreqHttpClient {
    fn user_agent(&self) -> Option<&http_client::http::HeaderValue> {
        Some(&self.user_agent)
    }

    fn proxy(&self) -> Option<&http_client::Url> {
        None
    }

    fn send(
        &self,
        req: http_client::Request<AsyncBody>,
    ) -> BoxFuture<'static, anyhow::Result<http_client::Response<AsyncBody>>> {
        let uri = req.uri().to_string();
        let method = req.method().as_str().to_owned();
        let agent = self.agent.clone();

        Box::pin(async move {
            if !uri.starts_with("https://") && !uri.starts_with("http://") {
                anyhow::bail!("refused non-HTTP URL: {uri}");
            }
            let (tx, rx) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                use std::io::Read as _;
                let res = (|| -> anyhow::Result<http_client::Response<AsyncBody>> {
                    let resp = agent.request(&method, &uri).call()?;
                    let status = resp.status();
                    let content_type = resp.header("content-type").map(str::to_owned);
                    let mut buf = Vec::new();
                    resp.into_reader()
                        .take(12 * 1024 * 1024)
                        .read_to_end(&mut buf)?;
                    let mut builder = http_client::Response::builder().status(status);
                    if let Some(ct) = content_type {
                        builder = builder.header("content-type", ct);
                    }
                    Ok(builder.body(AsyncBody::from(buf))?)
                })();
                let _ = tx.send(res);
            });
            rx.await
                .map_err(|_| anyhow::anyhow!("image fetch worker cancelled"))?
        })
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        return;
    }

    if args.first().map(String::as_str) == Some("organize") {
        let apply = args.iter().any(|a| a == "--apply");
        std::process::exit(run_organize_cli(apply));
    }

    if args.first().map(String::as_str) == Some("mcp") {
        let read_only = args.iter().any(|a| a == "--read-only");
        std::process::exit(run_mcp_stdio(read_only));
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let demo = args.iter().any(|a| a == "--demo");

    // Run natively on Wayland (Hyprland/GNOME/KDE) with automatic X11 fallback.
    // Pure GPU-native GPUI Fast — no XWayland bridge, no GTK3/WebKitGTK focus grabs.
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .with_http_client(Arc::new(UreqHttpClient::new()))
        .run(move |cx| {
            gpui_kit::init(cx);
            let initial_prefs = crate::store::preferences::load();
            crate::views::bind_shortcuts(cx, &initial_prefs);

            let window_options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(1280.0), px(820.0)),
                    cx,
                )),
                ..Default::default()
            };

            // `gpui_kit::open_window` wraps the returned view inside `gpui_kit::component::Root`.
            gpui_kit::open_window(window_options, cx, move |window, cx| {
                let store = cx.new(|_| MailStore::new(demo));
                cx.new(|cx| WorkspaceView::new(store, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
