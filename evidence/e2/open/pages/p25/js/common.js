var kind = '', day = '';
var times = { '痛み・治療': ['9:30', '11:00', '15:00'], '定期検診': ['10:00', '14:30', '16:30'], 'お子さまの診療': ['9:00', '15:30'] };
var slots = document.getElementById('slots'), msg = document.getElementById('rmsg');

function check() {
  slots.style.display = 'none';
  if (!kind || !day) { msg.textContent = kind ? 'ご希望の日をお選びください。' : 'ご希望の診療をお選びください。'; return; }
  msg.textContent = '空き状況を確認しています…';
  setTimeout(function () {
    msg.textContent = '';
    slots.style.display = '';
    slots.querySelector('.slots').innerHTML = times[kind].map(function (t) { return '<a>' + t + '</a>'; }).join('');
  }, 700);
}
document.querySelectorAll('input[name=kind]').forEach(function (r) { r.addEventListener('change', function () { kind = r.value; check(); }); });
document.querySelectorAll('.days li[data-d]').forEach(function (li) {
  li.addEventListener('click', function () {
    document.querySelectorAll('.days li').forEach(function (x) { x.classList.remove('sel'); });
    li.classList.add('sel');
    day = li.getAttribute('data-d');
    check();
  });
});
slots.addEventListener('click', function (e) {
  if (e.target.tagName !== 'A') return;
  msg.innerHTML = day + ' ' + e.target.textContent + '、' + kind + 'で仮予約しました。<a href="reserve-form.html">お名前の入力へ進む</a>';
  slots.style.display = 'none';
});
