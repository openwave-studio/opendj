// Filters on the Questions (/faq/) and open-source apps (/apps/) pages.
// Without JS every question and app is simply listed.
(function () {
  function norm(s) { return s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, ""); }

  // Questions: typing hides the questions that don't match and opens those that do.
  var q = document.querySelector("[data-faq-search]");
  if (q) {
    var items = Array.prototype.slice.call(document.querySelectorAll(".faq-group details"));
    var count = document.querySelector("[data-faq-count]");
    var total = items.length;
    q.addEventListener("input", function () {
      var words = norm(q.value).split(/\s+/).filter(Boolean);
      var shown = 0;
      items.forEach(function (d) {
        var text = norm(d.textContent);
        var hit = words.every(function (w) { return text.indexOf(w) !== -1; });
        d.hidden = !hit;
        d.open = words.length > 0 && hit;
        if (hit) shown++;
      });
      document.querySelectorAll(".faq-group").forEach(function (g) {
        g.hidden = !g.querySelector("details:not([hidden])");
      });
      count.textContent = words.length ? shown + " of " + total + " questions" : total + " questions";
    });
  }

  // Apps: a category chip and the search box together.
  var list = document.querySelector("[data-apps]");
  if (list) {
    var cards = Array.prototype.slice.call(list.querySelectorAll(".app-card"));
    var search = document.querySelector("[data-app-search]");
    var chips = Array.prototype.slice.call(document.querySelectorAll(".app-chip[data-cat]"));
    var counter = document.querySelector("[data-app-count]");
    var cat = "";
    function apply() {
      var words = norm(search.value).split(/\s+/).filter(Boolean);
      var shown = 0;
      cards.forEach(function (c) {
        var text = norm(c.textContent);
        var hit = (!cat || c.dataset.cat === cat) && words.every(function (w) { return text.indexOf(w) !== -1; });
        c.hidden = !hit;
        if (hit) shown++;
      });
      counter.textContent = shown + (shown === 1 ? " app" : " apps");
    }
    chips.forEach(function (chip) {
      chip.addEventListener("click", function () {
        cat = chip.dataset.cat;
        chips.forEach(function (c) { c.setAttribute("aria-pressed", String(c === chip)); });
        apply();
      });
    });
    search.addEventListener("input", apply);
  }
})();
