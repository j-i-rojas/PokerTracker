// Shows the message of `index.html` at once when the app fails to start. If this
// fails too, `styles.css` shows it after a while. It must run in any browser
// Android 7 may have, so only old JavaScript here.
(function () {
  function show() {
    // Once the app has started, the message is gone.
    var message = document.getElementById("not-started");
    if (message) message.className = "shown";
  }
  // From Trunk, when the WebAssembly can't be loaded or its `main` fails.
  window.addEventListener("TrunkApplicationStartupFailed", show);
  // An error while running, or a script that couldn't be loaded.
  window.addEventListener(
    "error",
    function (event) {
      if (event.target === window || event.target.tagName === "SCRIPT") show();
    },
    true
  );
  // A browser without modules ignores the app's script without an error.
  if (!("noModule" in document.createElement("script"))) {
    document.addEventListener("DOMContentLoaded", show);
  }
})();
