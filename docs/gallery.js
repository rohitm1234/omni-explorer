const buttons = document.querySelectorAll('[data-view]');
const preview = document.querySelector('.frame img');
buttons.forEach(button => button.onclick = () => {
 const src = './' + button.dataset.view + '.png';
 preview.src = src;
 preview.alt = button.textContent + ' in Omni Explorer with sample accounts';
 document.querySelectorAll('.gallery a').forEach(link => link.href = src);
 buttons.forEach(item => item.setAttribute('aria-pressed', String(item === button)));
});
