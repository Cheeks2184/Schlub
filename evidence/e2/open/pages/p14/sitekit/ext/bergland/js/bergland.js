/* Bergland: Akkordeon, Schriftgroesse, Terminanfrage */
var i, heads = document.querySelectorAll('.acc-head');
for (i = 0; i < heads.length; i++) heads[i].onclick = function () { this.parentNode.classList.toggle('acc-open'); };

var sizes = document.querySelectorAll('.fontsize a');
for (i = 0; i < sizes.length; i++) sizes[i].onclick = function () {
	document.body.style.fontSize = this.getAttribute('data-size') + '%';
	for (var k = 0; k < sizes.length; k++) sizes[k].classList.toggle('act', sizes[k] === this);
	return false;
};

var frei = { '16': ['8.10', '8.20', '11.50'], '17': ['14.20', '15.10', '15.30', '15.40'], '19': ['9.00', '17.40', '18.10'] };
var box = document.getElementById('zeiten'), tag = document.getElementById('tag');
document.getElementById('termin').onsubmit = function () {
	if (!tag.value) { box.innerHTML = '<p>Bitte wählen Sie zuerst einen Tag.</p>'; return false; }
	box.innerHTML = '<p>Freie Zeiten werden geladen ...</p>';
	setTimeout(function () {
		var h = '<p>Freie Zeiten am ' + tag.options[tag.selectedIndex].text + ':</p>';
		frei[tag.value].forEach(function (z) { h += '<button type="button">' + z + ' Uhr</button>'; });
		box.innerHTML = h;
	}, 800);
	return false;
};
box.onclick = function (e) {
	if (e.target.nodeName !== 'BUTTON') return;
	box.innerHTML = '<p><b>Wir haben ' + tag.options[tag.selectedIndex].text + ', ' + e.target.innerHTML + ', für 15 Minuten für Sie reserviert.</b><br>Bitte geben Sie im nächsten Schritt Ihren Namen an: <a href="termin-daten.html">weiter</a></p>';
};
document.getElementById('rate').onclick = function (e) {
	if (e.target.nodeName === 'BUTTON') this.innerHTML = e.target.getAttribute('data-r') === '1' ? 'Vielen Dank für Ihre Rückmeldung.' : 'Vielen Dank. Was fehlt Ihnen? <a href="kontakt.html">Schreiben Sie uns</a>';
};
