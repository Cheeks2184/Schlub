/* Formkiln form runtime 3.3.59 */
var FormKiln = (function () {
  var opts = {}, form;
  function line(el) { return el.closest('.form-line'); }
  function clear(l) { l.classList.remove('form-line-error'); var m = l.querySelector('.form-error-message'); if (m) m.parentNode.removeChild(m); }
  function fail(l, t) { if (l.classList.contains('form-line-error')) return; l.classList.add('form-line-error'); var d = document.createElement('div'); d.className = 'form-error-message'; d.textContent = t; l.querySelector('.form-input').appendChild(d); }
  return {
    setConditions: function (c) {
      c.forEach(function (x) { document.getElementById('id_' + x.field).addEventListener('change', function (e) { document.getElementById('id_' + x.show).classList.toggle('form-field-hidden', e.target.value !== x.equals); }); });
    },
    init: function (o) { opts = o; form = document.querySelector('.formkiln-form'); form.addEventListener('change', function (e) { var l = line(e.target); if (l) clear(l); }); },
    submit: function () {
      var bad = 0, groups = {}, note = document.getElementById('note_99'), btn = document.getElementById('input_99');
      form.querySelectorAll('.form-line').forEach(clear); note.textContent = '';
      form.querySelectorAll('[class*="validate[required]"]').forEach(function (f) {
        if (f.type === 'radio') { if (groups[f.name]) return; groups[f.name] = 1; if (!form.querySelector('[name="' + f.name + '"]:checked')) { bad++; fail(line(f), 'This field is required.'); } }
        else if (!f.value.trim()) { bad++; fail(line(f), 'This field is required.'); }
        else if (f.type === 'email' && !/^\S+@\S+\.\S+$/.test(f.value)) { bad++; fail(line(f), 'Enter a valid e-mail address'); }
      });
      if (bad) { note.textContent = 'There are errors on the form. Please fix them before continuing.'; form.querySelector('.form-line-error').scrollIntoView({ block: 'center' }); return false; }
      btn.disabled = true; btn.textContent = 'Please wait...';
      setTimeout(function () {
        var box = document.createElement('div'), h = opts.thankYou;
        Object.keys(opts.map).forEach(function (k) { h = h.replace('{' + k + '}', document.getElementById(opts.map[k]).value.replace(/[<&]/g, '')); });
        box.className = 'thankyou'; box.innerHTML = h; var all = form.querySelector('.form-all'); all.innerHTML = ''; all.appendChild(box); window.scrollTo(0, 0);
      }, 1200);
      return false;
    }
  };
})();
