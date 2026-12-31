use leptos::prelude::document;

mod app;
mod awards;
mod backend;
mod cast;
mod chart;
mod clock;
mod components;
mod screen_lock;
mod screens;
mod sound;
mod state;
mod text;
mod tv_screen;
mod updates;

fn main() {
    leptos::mount::mount_to_body(app::App);
    // What `index.html` says when the app doesn't get this far.
    if let Some(message) = document().get_element_by_id("not-started") {
        message.remove();
    }
}
