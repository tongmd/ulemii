const video = document.querySelector("video");
const portrait = window.matchMedia("(max-width: 600px)");
const play = document.querySelector("#play");

function chooseCut() {
  // Let a playing film continue through a rotation or window resize.
  if (video.played.length || !video.paused) return;
  video.poster = portrait.matches ? "portrait.jpg" : "poster.jpg";
  video.style.removeProperty("aspect-ratio");
}

video.controls = false;
play.hidden = false;
chooseCut();
portrait.addEventListener("change", () => {
  if (!play.hidden) {
    chooseCut();
    video.load();
  }
});
function showControls() {
  play.hidden = true;
  video.controls = true;
}
play.addEventListener("click", () => {
  showControls();
  video.focus();
  video.play().catch(showControls);
});
video.addEventListener("play", showControls);
video.addEventListener("loadedmetadata", () => {
  video.style.aspectRatio = video.videoWidth + " / " + video.videoHeight;
});

const checker = document.querySelector("#checker");
const basic = document.querySelector("#basic");
const standard = document.querySelector("#standard");
const fee = document.querySelector("#fee");
const bag = document.querySelector("#checked");
const saving = document.querySelector("#saving");
const totals = document.querySelector("#totals");

function cents(field) {
  return Math.round(field.valueAsNumber * 100);
}

function dollars(amount) {
  return "$" + (amount / 100).toFixed(amount % 100 ? 2 : 0);
}

function compare() {
  fee.disabled = !bag.checked;
  if (![basic, standard, fee].every(field => field.validity.valid)) {
    saving.textContent = "Check the prices";
    totals.textContent = "Enter $0 to $99,999 with up to two decimal places.";
    return;
  }
  const basicTotal = cents(basic) + (bag.checked ? cents(fee) : 0);
  const standardTotal = cents(standard);
  const delta = basicTotal - standardTotal;
  const cheaper = delta > 0 ? "Standard" : "Basic";
  saving.textContent = delta === 0 ? "Both fares cost the same" :
    cheaper + " saves " + dollars(Math.abs(delta));
  totals.textContent = "Basic " + dollars(basicTotal) + " · Standard " + dollars(standardTotal);
}

checker.addEventListener("input", compare);
checker.addEventListener("reset", () => requestAnimationFrame(compare));
checker.addEventListener("submit", event => event.preventDefault());
compare();
