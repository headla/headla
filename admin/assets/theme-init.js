// Sets the theme, the size of the text and the font the person chose before the first paint, so the page never shows the wrong one while the profile loads. It is a
// file of its own (not inline in index.html) so that the Content-Security-Policy of the admin can forbid inline scripts, and it
// runs in the head, before the stylesheet. The copy it reads is the one the admin wrote to local storage
// (`headla.theme`: {choice, base, vars}); a value that is not a known word, a token name or a colour is ignored.
(function () {
  // The language of the admin (headla.language and headla.language-dir), so a language written from right to left is drawn that way
  // from the first paint. Only a plain tag and one of the two direction words are used.
  try {
    var tag = localStorage.getItem("headla.language");
    var dir = localStorage.getItem("headla.language-dir");
    if (tag && /^[a-z]{2,3}(-[A-Za-z0-9]{2,8})*$/.test(tag) && (dir === "ltr" || dir === "rtl")) {
      document.documentElement.setAttribute("lang", tag);
      document.documentElement.setAttribute("dir", dir);
    }
  } catch (e) {
    /* the page stays in English, left to right */
  }
  // The size of the text and the font (headla.reading: {text_size, font}), so the page is drawn at the size the person chose from the
  // first paint. Only the words `headla_core::users::reading` lists are used; they select rules of styles/base/reading.css.
  try {
    var reading = JSON.parse(localStorage.getItem("headla.reading") || "null");
    if (reading) {
      if (["small", "default", "large", "larger"].indexOf(reading.text_size) >= 0) {
        document.documentElement.setAttribute("data-text-size", reading.text_size);
      }
      if (["default", "atkinson"].indexOf(reading.font) >= 0) {
        document.documentElement.setAttribute("data-font", reading.font);
      }
    }
  } catch (e) {
    /* an unreadable copy is left alone: the default size and font */
  }
  try {
    var saved = JSON.parse(localStorage.getItem("headla.theme") || "null");
    if (!saved) return;
    var choices = ["system", "light", "dark", "custom"];
    var themes = ["system", "light", "dark"];
    if (choices.indexOf(saved.choice) < 0) return;
    var theme = saved.choice === "custom" ? saved.base : saved.choice;
    if (themes.indexOf(theme) < 0) return;
    var root = document.documentElement;
    root.setAttribute("data-theme", theme);
    root.setAttribute("data-theme-choice", saved.choice);
    if (saved.choice !== "custom" || !Array.isArray(saved.vars)) return;
    var name = /^--[a-z0-9-]{1,40}$/;
    var value = /^(#[0-9a-f]{6}|rgba\(\d{1,3}, \d{1,3}, \d{1,3}, [0-9.]{1,5}\))$/;
    var applied = [];
    saved.vars.forEach(function (pair) {
      if (Array.isArray(pair) && name.test(pair[0]) && value.test(pair[1])) {
        root.style.setProperty(pair[0], pair[1]);
        applied.push(pair[0]);
      }
    });
    root.setAttribute("data-theme-vars", applied.join(","));
  } catch (e) {
    /* an unreadable copy is left alone: the page follows the system */
  }
})();
