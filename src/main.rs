mod app;
mod components;
mod i18n;
mod ipc;
mod nav;
mod pages;
mod shortcuts;
mod util;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(components::lock::Gate);
}
