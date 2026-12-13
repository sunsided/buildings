//! Opens the window, or the page's canvas in the browser.

use game_toolkit::prelude::Result;

fn main() -> Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    env_logger::init();

    buildings::app::start()
}
