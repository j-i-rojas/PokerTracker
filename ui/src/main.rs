mod app;
mod backend;
mod clock;
mod components;
mod screen_lock;
mod screens;
mod sound;
mod state;
mod text;

fn main() {
    leptos::mount::mount_to_body(app::App);
}
