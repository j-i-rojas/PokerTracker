mod text;

use leptos::prelude::*;

fn main() {
    leptos::mount::mount_to_body(|| view! { <h1>{text::APP_NAME}</h1> });
}
