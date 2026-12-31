// Joins the page to Google Cast. What the phone says can come before the page is
// ready, so the last message waits here, with the time it came by the TV's clock.
window.phoneSays = function (text) {
  window.phoneSaid = { text: text, at: Date.now() };
  window.dispatchEvent(new Event("phone"));
};

(function () {
  // Without Google's library, as in a test, there is only `phoneSays`.
  if (!window.cast || !window.cast.framework) return;
  const NAMESPACE = "urn:x-cast:io.pokertracker";
  /** A forgotten TV doesn't show the page all night. */
  const ALONE_MS = 4 * 60 * 60 * 1000;
  const { CastReceiverContext, CastReceiverOptions, system } = window.cast.framework;
  const context = CastReceiverContext.getInstance();

  /** Which cast is shown. The last phone to cast has the TV, and tells the others
      by its own number that it isn't theirs any more. */
  let shown = null;
  /** To one phone, or to all without `to`. */
  function tellWhose(to) {
    context.sendCustomMessage(NAMESPACE, to, { cast: shown });
  }

  let closing;
  function phonesChanged() {
    clearTimeout(closing);
    if (!context.getSenders().length) closing = setTimeout(() => window.close(), ALONE_MS);
  }

  context.addCustomMessageListener(NAMESPACE, ({ senderId, data }) => {
    // From a phone that wasn't listening yet when it was told on connecting.
    if (data.ask === "cast") return tellWhose(senderId);
    window.phoneSays(JSON.stringify(data));
    if (data.cast && data.cast !== shown) {
      shown = data.cast;
      // What a phone can read without connecting, to know its own cast.
      context.setApplicationState(`Poker Tracker ${shown}`);
      tellWhose();
    }
  });
  context.addEventListener(system.EventType.SENDER_CONNECTED, ({ senderId }) => {
    phonesChanged();
    tellWhose(senderId);
  });
  // The page stays, whatever the reason, as the clock goes on while the phone is
  // locked. Stop on the phone closes it by other means.
  context.addEventListener(system.EventType.SENDER_DISCONNECTED, phonesChanged);

  const options = new CastReceiverOptions();
  options.disableIdleTimeout = true;
  // It plays no video.
  options.skipPlayersLoad = true;
  options.customNamespaces = { [NAMESPACE]: system.MessageType.JSON };
  context.start(options);
  phonesChanged();
})();
