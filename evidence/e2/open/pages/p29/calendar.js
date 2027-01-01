/* Commonroom - week view. GPL-3.0-or-later */
(function () {
  'use strict';
  const START = 8, HOURS = 14;              // visible hours, 8:00 to 22:00
  const TODAY = { week: 0, day: 2 };
  const names = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
  const weeks = {
    '-1': { title: '2 – 8 February 2026', first: 2, ev: [[1, 19, 2, 'house', 'House meeting', 'Minutes: Jannik']] },
    '0': { title: '9 – 15 February 2026', first: 9, ev: [
      [0, 10, 2, 'laundry', 'Flat 3', 'Both machines'], [0, 18, 1.5, 'house', 'Boiler inspection', 'Somebody has to let them in. Key is with Oda.'],
      [1, 17, 2, 'garden', 'Seed order', 'Bring your lists, and the old packets.'], [2, 9, 2, 'laundry', 'Flat 7', 'One machine'], [2, 19, 2, 'house', 'Money group', 'Budget for the bike shed'],
      [3, 16, 3, 'laundry', 'Flat 1', 'Both machines'], [4, 20, 2, 'house', 'Film night', 'Common room. Wiebke brings the projector.'], [5, 10, 3, 'garden', 'Pruning the pear trees', 'Ladders are in the cellar. Needs four people.'], [5, 15, 2, 'laundry', 'Flat 9', 'One machine'], [6, 11, 2, 'house', 'Brunch', 'Everybody brings one thing']] },
    '1': { title: '16 – 22 February 2026', first: 16, ev: [[1, 19, 2, 'house', 'House meeting', 'Agenda: roof, bins, the cat'], [3, 14, 1, 'house', 'Chimney sweep', 'Flats 1 to 5'], [5, 10, 2, 'garden', 'Compost day', 'Old clothes']] }
  };
  let cur = 0; const off = new Set();
  const $ = (id) => document.getElementById(id);
  const hh = (n) => Math.floor(n) + ':' + (n % 1 ? '30' : '00');

  function render() {
    const w = weeks[cur]; $('range').textContent = w.title; $('pop').hidden = true;
    $('prev').disabled = cur < 0; $('next').disabled = cur > 0;
    const g = $('week'); g.innerHTML = '<div></div>';
    names.forEach((n, i) => { g.insertAdjacentHTML('beforeend', `<div class="dh${cur === TODAY.week && i === TODAY.day ? ' now' : ''}">${n} ${w.first + i}</div>`); });
    let h = '<div class="hours">'; for (let i = 1; i < HOURS; i++) h += `<span style="top:calc(${i / HOURS * 100}% - 8px)">${START + i}:00</span>`; g.insertAdjacentHTML('beforeend', h + '</div>');
    names.forEach((n, i) => {
      const c = document.createElement('div'); c.className = 'col' + (cur === TODAY.week && i === TODAY.day ? ' now' : '');
      w.ev.filter((e) => e[0] === i && !off.has(e[3])).forEach((e) => {
        const d = document.createElement('div'); d.className = 'ev ' + e[3]; d.style.top = (e[1] - START) / HOURS * 100 + '%'; d.style.height = e[2] / HOURS * 100 + '%';
        const b = document.createElement('b'); b.textContent = e[4]; d.append(b, hh(e[1]) + '–' + hh(e[1] + e[2]));
        d.onclick = (x) => { x.stopPropagation(); details(e, d); }; c.append(d);
      });
      g.append(c);
    });
  }
  function details(e, el) {
    const p = $('pop'), r = el.getBoundingClientRect(); p.hidden = false; p.innerHTML = '<h3></h3><p></p><button>Delete</button> <button>Close</button>';
    p.children[0].textContent = e[4]; p.children[1].textContent = `${names[e[0]]}, ${hh(e[1])} to ${hh(e[1] + e[2])}. ${e[5]}`;
    p.style.left = Math.min(r.left, innerWidth - 290) + 'px'; p.style.top = Math.min(r.bottom + 6, innerHeight - 170) + 'px';
    p.children[2].onclick = () => { weeks[cur].ev = weeks[cur].ev.filter((x) => x !== e); setTimeout(render, 300); }; p.children[3].onclick = () => { p.hidden = true; };
  }
  document.querySelectorAll('[data-cal]').forEach((c) => c.addEventListener('change', () => { c.checked ? off.delete(c.dataset.cal) : off.add(c.dataset.cal); render(); }));
  $('prev').onclick = () => { cur--; render(); }; $('next').onclick = () => { cur++; render(); }; $('today').onclick = () => { cur = 0; render(); };
  const f = $('evf'); for (let i = START; i < START + HOURS; i++) f.from.add(new Option(i + ':00', i));
  $('newEvent').onclick = () => { f.reset(); $('everr').textContent = ''; $('dlg').hidden = false; f.what.focus(); }; $('cancel').onclick = () => { $('dlg').hidden = true; };
  f.onsubmit = (x) => {
    x.preventDefault(); if (!f.what.value.trim()) { $('everr').textContent = 'Please say what it is.'; return; }
    const day = +f.day.value, from = +f.from.value, cal = f.cal.value;
    if (cal === 'laundry' && weeks[cur].ev.some((e) => e[3] === cal && e[0] === day && from < e[1] + e[2] && from + 1 > e[1])) { $('everr').textContent = 'The laundry room is taken at that time.'; return; }
    setTimeout(() => { weeks[cur].ev.push([day, from, 1, cal, f.what.value.trim(), 'Added by wiebke']); $('dlg').hidden = true; off.delete(cal); render(); }, 400);
  };
  render();
})();
