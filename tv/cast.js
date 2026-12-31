// What the phone says, for the page. It can come before the page is ready, so the
// last message waits here, with the time it came by the TV's clock.
window.phoneSays = function (text) {
  window.phoneSaid = { text: text, at: Date.now() };
  window.dispatchEvent(new Event("phone"));
};
