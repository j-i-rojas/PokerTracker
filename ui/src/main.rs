mod app;
mod backend;
mod clock;
mod components;
mod screens;
mod state;
mod text;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
