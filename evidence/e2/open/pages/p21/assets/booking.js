(function () {
  var $ = function (s) { return document.querySelector(s); }, price = 165, people = 1;
  var money = function (n) { return '£' + n.toFixed(2); };
  function update() {
    var d = $('[name=date]:checked'), total = people * price, list = $('#sEx');
    $('#sDate').textContent = d ? d.value : 'Not chosen yet';
    $('#n').textContent = $('#sN').textContent = people;
    list.innerHTML = '';
    document.querySelectorAll('.js-extra:checked').forEach(function (x) {
      var li = document.createElement('li'); li.textContent = x.dataset.n + ', ' + money(+x.dataset.p); list.appendChild(li); total += +x.dataset.p;
    });
    $('#sum').textContent = money(total); $('.pay').textContent = 'Pay ' + money(total);
  }
  function left() { var d = $('[name=date]:checked'); return d ? +d.dataset.left : 8; }
  $('.js-more').addEventListener('click', function () { if (people < left()) { people++; } else { $('#problem').textContent = 'There are no more places on these dates.'; } update(); });
  $('.js-less').addEventListener('click', function () { if (people > 1) people--; update(); });
  $('#book').addEventListener('change', function (e) {
    if (e.target.id === 'diet') $('#dietBox').hidden = !e.target.checked;
    if (people > left()) people = left();
    update();
  });
  $('#book').addEventListener('submit', function (e) {
    e.preventDefault();
    var p = '';
    if (!$('[name=date]:checked')) p = 'Please choose your dates.';
    else if (!$('#first').value || !$('#last').value || !/@/.test($('#mail').value)) p = 'Please tell us your name and email.';
    else if (!$('#terms').checked) p = 'Please accept the booking terms.';
    $('#problem').textContent = p;
    if (!p) $('#card').contentWindow.postMessage('validate', '*');
  });
  window.addEventListener('message', function (e) {
    if (!e.data || !e.data.card) return;
    if (e.data.card === 'invalid') { $('#problem').textContent = 'Please check your card details.'; return; }
    $('.pay').disabled = true; $('.pay').textContent = 'One moment…';
    setTimeout(function () { location.href = 'thank-you.html'; }, 1100);
  });
})();
