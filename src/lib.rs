use tao::{
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use wry::{WebView, WebViewBuilder};

#[cfg(target_os = "android")]
fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Segra"),
    );
}

#[cfg(not(target_os = "android"))]
fn init_logging() {
    env_logger::init();
}

#[cfg(target_os = "android")]
fn stop_unwind<F: FnOnce() -> T, T>(f: F) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("Rust application panicked: {error:?}");
            std::process::abort();
        }
    }
}

#[cfg(target_os = "android")]
fn _start_app() {
    stop_unwind(main);
}

#[unsafe(no_mangle)]
#[inline(never)]
#[cfg(target_os = "android")]
pub extern "C" fn start_app() {
    tao::android_binding!(
        tv_segra,
        app,
        WryActivity,
        wry::android_setup,
        _start_app
    );
    wry::android_binding!(tv_segra, app);
}

pub fn main() {
    init_logging();
    let event_loop = EventLoop::new();
    let mut webview: Option<WebView> = None;
    let mut window: Option<Window> = None;

    event_loop.run(move |event, event_loop, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                let app_window = build_window(event_loop).expect("create app window");
                webview = Some(build_webview(&app_window).expect("create Segra WebView"));
                window = Some(app_window);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                webview.take();
                window.take();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn build_window(event_loop: &EventLoopWindowTarget<()>) -> anyhow::Result<Window> {
    Ok(WindowBuilder::new()
        .with_title("Segra")
        .build(event_loop)?)
}

fn build_webview(window: &Window) -> anyhow::Result<WebView> {
    let builder = WebViewBuilder::new()
        .with_url("https://segra.tv/")
        .with_user_agent("SegraAndroid/1.0")
        .with_navigation_handler(|url| {
            // Keep Segra pages, auth callbacks, its CDN, and published community links usable.
            // The domain allowlist includes the site's full public feature set: home, games,
            // history, privacy, terms, supporter pages, and account/settings pages.
            url.starts_with("https://segra.tv/")
                || url.starts_with("https://cdn.segra.tv/")
                || url.starts_with("https://github.com/Segergren")
                || url.starts_with("https://github.com/sponsors/Segergren")
                || url.starts_with("https://discord.gg/6JbPTS9weF")
                || url.starts_with("https://status.segra.tv/")
                || url.starts_with("https://www.igdb.com/")
                || url.starts_with("https://uptimerobot.com/")
                || url.starts_with("https://signpath.io/")
                || url.starts_with("https://signpath.org/")
                || url.starts_with("https://www.gnu.org/licenses/")
        });

    #[cfg(target_os = "android")]
    let webview = builder.build(window)?;
    #[cfg(not(target_os = "android"))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("GTK window container"))?
    };

    Ok(webview)
}
