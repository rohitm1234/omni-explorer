const buttons = document.querySelectorAll('[data-view]');
const slides = document.querySelectorAll('.frame img.slide');
const links = document.querySelectorAll('.gallery a');
const gallery = document.querySelector('.gallery');
const prefix = location.hostname.endsWith('github.io') ? './' : '/';
const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
const views = Array.from(buttons).map(b => b.dataset.view);
let index = 0;
let paused = false;

function show(view) {
  index = Math.max(0, views.indexOf(view));
  const src = prefix + view + '.png';
  slides.forEach(img => img.classList.toggle('is-active', img.dataset.slide === view));
  links.forEach(link => link.href = src);
  buttons.forEach(item => item.setAttribute('aria-pressed', String(item.dataset.view === view)));
}

buttons.forEach(button => button.onclick = () => {
  paused = true;
  show(button.dataset.view);
});

if (gallery) {
  gallery.addEventListener('mouseenter', () => paused = true);
  gallery.addEventListener('mouseleave', () => paused = false);
}

if (!reduced && views.length > 1) {
  setInterval(() => {
    if (!paused && !document.hidden) {
      show(views[(index + 1) % views.length]);
    }
  }, 4500);
}
